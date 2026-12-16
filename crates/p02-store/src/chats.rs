//! A home's chats, `chats/<id>/`: `chat.json`, who is in the chat and since
//! when, written once under the catalog's lock as the chat is made; and
//! `log.jsonl`, what happened in it, a line each in the order it happened,
//! which only the writer holding its lease appends to. The directories are
//! the catalog: one whose `chat.json` was never written is a make a crash
//! interrupted, and no chat; a file there, or a directory whose record
//! names another chat, a copy of that chat's directory, is none either; and
//! a chat whose record cannot be used is left out, never followed. Reading
//! a log folds its committed lines in order, skipping a line that is no
//! line of a chat's, a message that is not numbered one past the one before
//! it, and a read that does not advance its reader's or points past the
//! last message.

use std::io;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use p02_core::{
    ClientStamp, Conversation, ConversationId, Member, MessageId, SpeakerName, Timestamp,
    VisibleMessage, VisibleText,
};
use p02_shared::{
    PathEntry, append_line, create_directories, describe_entry, list_directory, read_file,
    remove_directory, write_file_atomically,
};
use serde::{Deserialize, Serialize};

use crate::error::StorageError;
use crate::home::Home;
use crate::jsonl::{SkippedLines, committed_lines, read_lines};
use crate::layout::{CHAT_FILE, CHAT_LOG_FILE, EntryKind};
use crate::lock::{Lease, Resource, acquire, with_lock};

/// A message as it is posted, which its chat numbers and times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMessage {
    pub from: Member,
    /// The name its sender goes by as they send it.
    pub name: SpeakerName,
    /// The id of the app it went in.
    pub app: String,
    /// The message in the character's language: what she reads, or what
    /// she wrote.
    pub text: VisibleText,
    /// The person's own words, when the translator changed them.
    pub written: Option<VisibleText>,
    /// Her message in the person's language, when it has one.
    pub translation: Option<VisibleText>,
    /// The surface the person's message came from; none on hers.
    pub source: Option<ClientStamp>,
    /// The id the person's client posted it under, which a repeat reuses;
    /// none on hers.
    pub client_message_id: Option<ClientStamp>,
}

/// A message as its chat holds it: its number, from 1, and when it was
/// posted, beside what was posted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    pub n: NonZeroU64,
    pub from: Member,
    pub name: SpeakerName,
    pub at: Timestamp,
    pub app: String,
    pub text: VisibleText,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<VisibleText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<VisibleText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ClientStamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_message_id: Option<ClientStamp>,
}

/// A member's read: they have read every message up to `n`, at `at`.
#[derive(Debug, Serialize, Deserialize)]
struct ChatRead {
    by: Member,
    n: NonZeroU64,
    at: Timestamp,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatNotifications {
    member: Member,
    on: bool,
    at: Timestamp,
}

/// A line of a chat's log.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Line {
    Message(StoredMessage),
    Read(ChatRead),
    Notifications(ChatNotifications),
}

/// A chat as its log has it: its messages, oldest first, numbered from 1
/// without a gap; its reads, in the order they came, each member's past
/// the one before it; its members' notifications turned on and off, in the
/// order they came; and the lines the read skipped.
#[derive(Debug, Default, Serialize)]
pub struct ChatState {
    messages: Vec<StoredMessage>,
    reads: Vec<ChatRead>,
    notifications: Vec<ChatNotifications>,
    #[serde(skip)]
    skipped: SkippedLines,
}

/// A chat's log as its writer last left it, which its readers share: each
/// reads it under a short lock of its own, so that none waits on the
/// writer's disk, nor on a post in flight.
#[derive(Clone, Debug)]
pub struct ChatView(Arc<RwLock<ChatState>>);

#[derive(Debug)]
#[must_use = "a writer holds its chat's lease until it is released"]
pub struct ChatWriter {
    path: PathBuf,
    lease: Lease,
    view: ChatView,
}

#[derive(Debug, Default)]
pub struct ChatCatalog {
    pub chats: Vec<Conversation>,
    pub left_out: Vec<LeftOutChat>,
}

#[derive(Debug)]
pub struct LeftOutChat {
    pub directory: String,
    pub error: StorageError,
}

impl StoredMessage {
    /// The message as a member of chat `chat` is shown it, in the
    /// character's language.
    #[must_use]
    pub fn visible(&self, chat: &ConversationId) -> VisibleMessage {
        VisibleMessage {
            id: MessageId::new(chat.clone(), self.n),
            role: self.from.kind,
            speaker_id: self.from.id.clone(),
            speaker_name: self.name.clone(),
            text: self.text.clone(),
            sent_at: self.at.clone(),
        }
    }
}

impl ChatState {
    /// Every message, oldest first.
    #[must_use]
    pub fn messages(&self) -> &[StoredMessage] {
        &self.messages
    }

    /// Message `n`, while the chat holds it.
    #[must_use]
    pub fn message(&self, n: NonZeroU64) -> Option<&StoredMessage> {
        usize::try_from(n.get() - 1)
            .ok()
            .and_then(|index| self.messages.get(index))
    }

    /// The newest message `member` has read: none before they read one.
    #[must_use]
    pub fn read_mark(&self, member: &Member) -> Option<NonZeroU64> {
        self.reads
            .iter()
            .rev()
            .find(|read| read.by == *member)
            .map(|read| read.n)
    }

    pub fn unread_by<'s>(&'s self, reader: &'s Member) -> impl Iterator<Item = &'s StoredMessage> {
        let mark = self.read_mark(reader);

        self.messages.iter().filter(move |message| {
            message.from != *reader && mark.is_none_or(|mark| message.n > mark)
        })
    }

    /// When `member` read message `n`: the moment of their first read that
    /// reached it, none while none has.
    #[must_use]
    pub fn read_at(&self, member: &Member, n: NonZeroU64) -> Option<&Timestamp> {
        self.reads
            .iter()
            .find(|read| read.by == *member && read.n >= n)
            .map(|read| &read.at)
    }

    #[must_use]
    pub fn notifications_on(&self, member: &Member) -> bool {
        self.notifications
            .iter()
            .rev()
            .find(|notifications| notifications.member == *member)
            .is_none_or(|notifications| notifications.on)
    }

    /// The message the person's client posted under `client_message_id`,
    /// when the chat holds one.
    #[must_use]
    pub fn posted(&self, client_message_id: &ClientStamp) -> Option<&StoredMessage> {
        self.messages
            .iter()
            .find(|message| message.client_message_id.as_ref() == Some(client_message_id))
    }

    /// The committed lines of the log the read skipped.
    #[must_use]
    pub fn skipped_lines(&self) -> &SkippedLines {
        &self.skipped
    }

    /// The number the next message takes.
    fn next(&self) -> NonZeroU64 {
        self.messages
            .last()
            .map_or(NonZeroU64::MIN, |last| last.n.saturating_add(1))
    }

    /// Whether a read of `by` up to `n` advances their read: it reaches a
    /// message the chat holds, past the one they read last.
    fn advances(&self, by: &Member, n: NonZeroU64) -> bool {
        self.message(n).is_some() && self.read_mark(by).is_none_or(|mark| n > mark)
    }

    /// Takes `line` in after the lines before it, or refuses it and changes
    /// nothing: whether it was taken.
    fn take(&mut self, line: Line) -> bool {
        match line {
            Line::Message(message) if message.n == self.next() => self.messages.push(message),
            Line::Read(read) if self.advances(&read.by, read.n) => self.reads.push(read),
            Line::Notifications(notifications) => self.notifications.push(notifications),
            Line::Message(_) | Line::Read(_) => return false,
        }

        true
    }

    /// The chat as the committed lines of `content` fold.
    fn fold(content: &[u8]) -> Self {
        let mut state = Self::default();

        for (number, bytes) in committed_lines(content) {
            let taken = serde_json::from_slice(bytes).is_ok_and(|line| state.take(line));

            if !taken {
                state.skipped.push(number);
            }
        }

        state
    }
}

impl ChatView {
    pub fn read<T>(&self, read: impl FnOnce(&ChatState) -> T) -> T {
        read(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl ChatWriter {
    #[must_use]
    pub fn view(&self) -> ChatView {
        self.view.clone()
    }

    /// Appends `message`, numbered one past the last and posted now, after
    /// the log's last whole line: what a crash left after it is cut first.
    /// The line is not flushed; it counts once its newline is there.
    ///
    /// # Errors
    ///
    /// [`StorageError::Write`] when the append failed, which may have left
    /// part of the line for the next append to cut.
    pub fn append_message(&mut self, message: NewMessage) -> Result<StoredMessage, StorageError> {
        let NewMessage {
            from,
            name,
            app,
            text,
            written,
            translation,
            source,
            client_message_id,
        } = message;
        let stored = StoredMessage {
            n: self.view.read(ChatState::next),
            from,
            name,
            at: Timestamp::now(),
            app,
            text,
            written,
            translation,
            source,
            client_message_id,
        };

        self.append(Line::Message(stored.clone()))?;
        Ok(stored)
    }

    /// Appends that `by` read every message up to `n` at `at`, when that
    /// advances their read: whether it did.
    ///
    /// # Errors
    ///
    /// As [`ChatWriter::append_message`].
    pub fn append_read(
        &mut self,
        by: &Member,
        n: NonZeroU64,
        at: Timestamp,
    ) -> Result<bool, StorageError> {
        if !self.view.read(|state| state.advances(by, n)) {
            return Ok(false);
        }

        self.append(Line::Read(ChatRead {
            by: by.clone(),
            n,
            at,
        }))?;
        Ok(true)
    }

    /// # Errors
    ///
    /// As [`ChatWriter::append_message`].
    pub fn set_notifications(
        &mut self,
        member: &Member,
        on: bool,
        at: Timestamp,
    ) -> Result<bool, StorageError> {
        if self.view.read(|state| state.notifications_on(member)) == on {
            return Ok(false);
        }

        self.append(Line::Notifications(ChatNotifications {
            member: member.clone(),
            on,
            at,
        }))?;
        Ok(true)
    }

    /// Releases the chat's lease.
    pub fn release(self) {
        self.lease.release();
    }

    /// On disk first, so the view never holds a line the disk lacks.
    fn append(&mut self, line: Line) -> Result<(), StorageError> {
        let encoded = serde_json::to_vec(&line).expect("a line of plain fields always serializes");

        append_line(&self.path, &encoded).map_err(StorageError::write(&self.path))?;
        self.view
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take(line);
        Ok(())
    }
}

impl Home {
    /// The one chat between exactly `members`, made the first time it is
    /// asked for, with a new id, `conv_` and a random UUID.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the home is refused, the catalog's lock stays
    /// busy, its chats cannot be listed, the members make no chat, or a
    /// write fails.
    pub fn ensure_chat(&self, members: Vec<Member>) -> Result<Conversation, StorageError> {
        self.check()?;

        with_lock(&self.locks_root(), &Resource::ChatsCatalog, || {
            if let Some(existing) = self
                .chats()?
                .chats
                .into_iter()
                .find(|chat| chat.is_between(&members))
            {
                return Ok(existing);
            }

            let chat = Conversation::new(ConversationId::mint(), members, Timestamp::now())
                .map_err(StorageError::InvalidMembers)?;

            self.ensure()?;
            self.write_chat(&chat, &write_file_atomically)?;
            Ok(chat)
        })
    }

    /// Writes the record of `chat`, new, in a directory made for it, with
    /// `write`; when the write fails the directory is taken back, so a make
    /// that fails leaves nothing.
    pub(crate) fn write_chat(
        &self,
        chat: &Conversation,
        write: &dyn Fn(&Path, &[u8]) -> io::Result<()>,
    ) -> Result<(), StorageError> {
        let directory = self.chats_root().join(chat.id().as_str());
        let path = directory.join(CHAT_FILE);
        let mut content =
            serde_json::to_vec(chat).expect("a chat of plain fields always serializes");

        content.push(b'\n');
        create_directories(&directory).map_err(StorageError::write(&directory))?;

        if let Err(source) = write(&path, &content) {
            remove_directory(&directory).map_err(StorageError::write(&directory))?;
            return Err(StorageError::Write { path, source });
        }

        Ok(())
    }

    /// The chat `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotFound`] when the home holds no such
    /// chat, or an error when the home is refused or the chat's record
    /// cannot be read or is malformed.
    pub fn chat(&self, id: &ConversationId) -> Result<Conversation, StorageError> {
        self.check()?;

        read_chat(&self.chats_root().join(id.as_str()))?
            .ok_or_else(|| StorageError::ConversationNotFound(id.clone()))
    }

    /// Every chat of the home whose record reads, oldest first: by when
    /// each was made, then by id, both in code-point order; and those left
    /// out, by the names of their directories.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the home is refused, or its chats cannot be
    /// listed.
    pub fn chats(&self) -> Result<ChatCatalog, StorageError> {
        self.check()?;

        let root = self.chats_root();
        let entries = match list_directory(&root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(ChatCatalog::default());
            }
            Err(source) => return Err(StorageError::Read { path: root, source }),
        };
        let mut catalog = ChatCatalog::default();

        for (name, entry) in entries {
            // Another program left it, as Finder leaves its metadata.
            if matches!(entry, PathEntry::File | PathEntry::Other) {
                continue;
            }

            match read_chat(&root.join(&name)) {
                Ok(Some(chat)) if name.to_str() == Some(chat.id().as_str()) => {
                    catalog.chats.push(chat);
                }
                Ok(_) => {}
                Err(error) => catalog.left_out.push(LeftOutChat {
                    directory: name.to_string_lossy().into_owned(),
                    error,
                }),
            }
        }

        catalog.chats.sort_by(|left, right| {
            (left.created_at(), left.id()).cmp(&(right.created_at(), right.id()))
        });
        catalog
            .left_out
            .sort_by(|left, right| left.directory.cmp(&right.directory));
        Ok(catalog)
    }

    /// The writer of `chat`'s log: its lease, refused at once while another
    /// writer holds it, and its log, read.
    ///
    /// # Errors
    ///
    /// [`StorageError::Busy`] while another writer holds the chat, or an
    /// error of [`Home::chat_log`].
    pub fn chat_writer(&self, chat: &Conversation) -> Result<ChatWriter, StorageError> {
        let lease = acquire(&[(&self.locks_root(), &Resource::ChatWriter(chat.id()))])?;

        match self.chat_log(chat.id()) {
            Ok(state) => Ok(ChatWriter {
                path: self.chat_log_path(chat.id()),
                lease,
                view: ChatView(Arc::new(RwLock::new(state))),
            }),
            Err(error) => {
                lease.release();
                Err(error)
            }
        }
    }

    /// The log of chat `id` as it reads now, taking no lease: none of it
    /// before its first line.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the log is not a real file or cannot be read.
    pub fn chat_log(&self, id: &ConversationId) -> Result<ChatState, StorageError> {
        let path = self.chat_log_path(id);

        match describe_entry(&path) {
            PathEntry::File | PathEntry::Absent => {}
            PathEntry::Unreadable(source) => return Err(StorageError::Read { path, source }),
            PathEntry::Directory | PathEntry::Link | PathEntry::Other => {
                return Err(StorageError::NotReal {
                    path,
                    expected: EntryKind::File,
                });
            }
        }

        Ok(ChatState::fold(&read_lines(&path)?))
    }

    fn chat_log_path(&self, id: &ConversationId) -> PathBuf {
        self.chats_root().join(id.as_str()).join(CHAT_LOG_FILE)
    }
}

/// The chat in `directory`, `None` when there is none or its record was
/// never written.
fn read_chat(directory: &Path) -> Result<Option<Conversation>, StorageError> {
    match describe_entry(directory) {
        PathEntry::Absent => return Ok(None),
        PathEntry::Directory => {}
        PathEntry::Unreadable(source) => {
            return Err(StorageError::Read {
                path: directory.to_path_buf(),
                source,
            });
        }
        PathEntry::File | PathEntry::Link | PathEntry::Other => {
            return Err(StorageError::NotReal {
                path: directory.to_path_buf(),
                expected: EntryKind::Directory,
            });
        }
    }

    let path = directory.join(CHAT_FILE);

    match describe_entry(&path) {
        PathEntry::Absent => return Ok(None),
        PathEntry::File => {}
        PathEntry::Unreadable(source) => return Err(StorageError::Read { path, source }),
        PathEntry::Directory | PathEntry::Link | PathEntry::Other => {
            return Err(StorageError::NotReal {
                path,
                expected: EntryKind::File,
            });
        }
    }

    let content = match read_file(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(StorageError::Read { path, source }),
    };
    serde_json::from_slice(&content)
        .map(Some)
        .map_err(|source| StorageError::MalformedChat { path, source })
}
