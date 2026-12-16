//! The home's chats while the daemon runs: every chat loaded at its start,
//! its log under its writer behind one lock, which a post holds from its
//! first step to its last, so posts to one chat never interleave and its
//! lines keep the order they came in, and a read mark or a change of
//! notifications while it appends; a chat that cannot be used is left out,
//! and said to the characters it may be theirs. Every message, the
//! person's and hers, goes through one post.
//! The person reads her messages from their client, and she reads theirs
//! as her turn takes one; a history page, her phone's Messages and her
//! rings read each chat as its last append left it, never waiting on a
//! post in flight.

use std::num::NonZeroU64;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use p02_characters::discover;
use p02_core::{
    ClientStamp, Conversation, ConversationId, MESSAGES, Member, MessageId, SpeakerName, Timestamp,
    VisibleMessageRole, VisibleText, app_of,
};
use p02_runtime::Taken;
use p02_shared::{Identifier, error_chain, error_sentence, sentence};
use p02_store::{ChatState, ChatView, ChatWriter, Home, NewMessage, StorageError, StoredMessage};
use p02_wire::{
    ChatSummary, Event, HistoryOutcome, HistoryRefusal, NotificationsOutcome, NotificationsRefusal,
    OpenOutcome, OpenRefusal, ReadOutcome, ReadRefusal, SubmitOutcome, TurnRefusal,
};

use crate::daemon::{Daemon, World, blocking};
use crate::history::{self, HistoryPage};
use crate::outcome::storage_failure;
use crate::reconcile::settings_now;
use crate::translator::{HerTranslator, Said, Translation};

/// How many of a chat's newest messages a translator is handed before the
/// one it translates.
const BEFORE_TRANSLATED: usize = 6;

/// A line a client posts into a chat.
#[derive(Clone, Debug)]
pub struct Message {
    pub conversation_id: String,
    pub text: VisibleText,
    /// The surface the line came from.
    pub source: ClientStamp,
    /// The id the client posted the line under, which a repeat reuses.
    pub client_message_id: ClientStamp,
}

/// The home's chats, in the order they were made.
#[derive(Debug)]
pub(crate) struct Chats {
    all: Mutex<Vec<Chat>>,
    left_out: Vec<LeftOut>,
    /// Held on the blocking pool while a chat is found or made, so that two
    /// asks for one make one.
    making: Mutex<()>,
}

#[derive(Clone, Debug)]
struct Chat {
    conversation: Conversation,
    log: Arc<tokio::sync::Mutex<ChatWriter>>,
    view: ChatView,
}

#[derive(Debug)]
struct LeftOut {
    directory: String,
    chat: Option<Conversation>,
    why: String,
}

/// A message as its sender posts it: who sends it, in which app, its text
/// as they wrote it, and from the person's client the stamps it put on it.
struct Post {
    from: Member,
    app: String,
    text: VisibleText,
    stamps: Option<Stamps>,
}

/// The stamps the person's client puts on a line.
struct Stamps {
    source: ClientStamp,
    client_message_id: ClientStamp,
}

/// What came of a post.
enum PostOutcome {
    /// Appended, as its chat holds it.
    Posted(StoredMessage),
    /// The person's client posted it before, as this message.
    AlreadyPosted(StoredMessage),
    Refused {
        reason: TurnRefusal,
        message: String,
    },
    Failed(StorageError),
}

/// Her chat with the person as her package and her settings have it now:
/// the name each goes by in it, and her translator while one stands
/// between them.
struct Speakers {
    hers: SpeakerName,
    theirs: SpeakerName,
    translator: Option<HerTranslator>,
}

impl Chats {
    /// Every chat of `home`, each under its writer, but those whose record
    /// or log cannot be used, which are left out.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the home is refused, or its chats cannot be
    /// listed.
    pub(crate) fn load(home: &Home) -> Result<Self, StorageError> {
        let catalog = home.chats()?;
        let mut all = Vec::new();
        let mut left_out: Vec<LeftOut> = catalog
            .left_out
            .into_iter()
            .map(|left| LeftOut {
                directory: left.directory,
                chat: None,
                why: error_chain(&left.error),
            })
            .collect();

        for conversation in catalog.chats {
            match home.chat_writer(&conversation) {
                Ok(writer) => all.push(Chat::new(conversation, writer)),
                Err(error) => left_out.push(LeftOut {
                    directory: conversation.id().to_string(),
                    chat: Some(conversation),
                    why: error_chain(&error),
                }),
            }
        }

        Ok(Self {
            all: Mutex::new(all),
            left_out,
            making: Mutex::new(()),
        })
    }

    /// Lets go of every chat's writer that no post holds any more.
    pub(crate) fn release(&self) {
        for chat in std::mem::take(&mut *self.all()) {
            if let Ok(log) = Arc::try_unwrap(chat.log) {
                log.into_inner().release();
            }
        }
    }

    fn all(&self) -> MutexGuard<'_, Vec<Chat>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Chat `id`, while the home holds it.
    fn get(&self, id: &ConversationId) -> Option<Chat> {
        self.all()
            .iter()
            .find(|chat| chat.conversation.id() == id)
            .cloned()
    }

    /// The person's chat with `her`, once it was made.
    fn direct(&self, her: &Identifier) -> Option<Chat> {
        self.all()
            .iter()
            .find(|chat| chat.conversation.character() == Some(her))
            .cloned()
    }

    /// Every chat `member` is in, in the order they were made.
    fn of(&self, member: &Member) -> Vec<Chat> {
        self.all()
            .iter()
            .filter(|chat| chat.conversation.members().contains(member))
            .cloned()
            .collect()
    }
}

impl Chat {
    fn new(conversation: Conversation, writer: ChatWriter) -> Self {
        Self {
            conversation,
            view: writer.view(),
            log: Arc::new(tokio::sync::Mutex::new(writer)),
        }
    }

    fn summary(&self) -> ChatSummary {
        let person = Member::local_user();

        self.view.read(|state| ChatSummary {
            conversation_id: self.conversation.id().clone(),
            members: self.conversation.members().to_vec(),
            unread: u32::try_from(state.unread_by(&person).count()).unwrap_or(u32::MAX),
            notifications: state.notifications_on(&person),
            newest: state
                .messages()
                .last()
                .map(|message| history::shown(&self.conversation, state, message)),
        })
    }

    fn message_event(&self, message: &StoredMessage) -> Event {
        self.view.read(|state| Event::ChatMessage {
            conversation_id: self.conversation.id().clone(),
            message: history::shown(&self.conversation, state, message),
            notify: notifies(state, message),
        })
    }
}

impl Daemon {
    /// The person's chat with `character`, made the first time it is asked
    /// for, which her actor is told; every later open answers the same,
    /// whether she runs or not. A character the home does not hold is
    /// refused, saying why.
    pub async fn open_conversation(&self, character: &str) -> OpenOutcome {
        let daemon = self.clone();
        let wanted = character.to_owned();
        // Found or made, and her actor told, in one piece of work, which a
        // client that hangs up meanwhile does not cut in two.
        let opened = blocking(move || {
            let world = daemon.world();
            let her = discover(world.home.root())
                .find(&wanted)
                .ok()?
                .profile
                .id
                .clone();

            Some(daemon.direct_now(&her).map(|chat| (chat.conversation, her)))
        })
        .await;

        match opened {
            Some(Ok((chat, character_id))) => OpenOutcome::Opened {
                conversation_id: chat.id().clone(),
                character_id,
            },
            Some(Err(error)) => OpenOutcome::Failed(storage_failure(&error)),
            None => OpenOutcome::Refused {
                reason: OpenRefusal::CharacterUnavailable,
                message: self.unavailable(character),
            },
        }
    }

    /// Posts `message`, the person's line, into its chat, as every message
    /// is posted, and answers once it is there, as the message it became,
    /// or why it is not: she takes it in its turn, and the stream tells how
    /// that ended.
    pub async fn deliver(&self, message: Message) -> SubmitOutcome {
        let Message {
            conversation_id,
            text,
            source,
            client_message_id,
        } = message;
        let Some(chat) = ConversationId::new(&conversation_id)
            .ok()
            .and_then(|id| self.chats().get(&id))
        else {
            return SubmitOutcome::Refused {
                reason: TurnRefusal::UnknownConversation,
                message: no_conversation(&conversation_id),
            };
        };
        let post = Post {
            from: Member::local_user(),
            app: app_of(Some(&source)).to_owned(),
            text,
            stamps: Some(Stamps {
                source,
                client_message_id,
            }),
        };
        let id = chat.conversation.id().clone();

        match self.post(&chat, post).await {
            PostOutcome::Posted(message) => SubmitOutcome::Posted {
                message_id: MessageId::new(id, message.n),
            },
            PostOutcome::AlreadyPosted(message) => SubmitOutcome::AlreadyPosted {
                message_id: MessageId::new(id, message.n),
            },
            PostOutcome::Refused { reason, message } => SubmitOutcome::Refused { reason, message },
            PostOutcome::Failed(error) => SubmitOutcome::Failed(storage_failure(&error)),
        }
    }

    /// A page of the person's chat `conversation`, as its last append left
    /// it, so that a stopped character's chat reads as a running one's.
    #[must_use]
    pub fn history(&self, conversation: &str, page: &HistoryPage) -> HistoryOutcome {
        let Some((chat, character)) = self.person_chat(conversation) else {
            return HistoryOutcome::Refused {
                reason: HistoryRefusal::UnknownConversation,
                message: no_conversation(conversation),
            };
        };

        chat.view
            .read(|state| history::page(&chat.conversation, character, state, page))
    }

    pub async fn read_hers(&self, conversation: &str, message: &str) -> ReadOutcome {
        let Some((chat, character)) = self.person_chat(conversation) else {
            return ReadOutcome::Refused {
                reason: ReadRefusal::UnknownConversation,
                message: no_conversation(conversation),
            };
        };
        let person = Member::local_user();
        let Some(n) = MessageId::parse(message)
            .ok()
            .filter(|id| id.conversation_id() == chat.conversation.id())
            .map(|id| id.number())
            .filter(|n| {
                chat.view
                    .read(|state| state.message(*n).is_some_and(|hers| hers.from != person))
            })
        else {
            return ReadOutcome::Refused {
                reason: ReadRefusal::UnknownMessage,
                message: format!(
                    "There is no message \"{message}\" of hers in conversation \
                     \"{conversation}\"."
                ),
            };
        };
        let mut log = Arc::clone(&chat.log).lock_owned().await;
        let daemon = self.clone();

        blocking(
            move || match daemon.mark_read(&mut log, &chat, &person, n) {
                Ok(advanced) => {
                    if advanced {
                        daemon.phone_changed(&character);
                    }

                    ReadOutcome::Ok
                }
                Err(error) => ReadOutcome::Failed {
                    message: error_sentence(&error),
                },
            },
        )
        .await
    }

    pub async fn set_notifications(&self, conversation: &str, on: bool) -> NotificationsOutcome {
        let Some((chat, _)) = self.person_chat(conversation) else {
            return NotificationsOutcome::Refused {
                reason: NotificationsRefusal::UnknownConversation,
                message: no_conversation(conversation),
            };
        };
        let mut log = Arc::clone(&chat.log).lock_owned().await;
        let daemon = self.clone();

        blocking(
            move || match log.set_notifications(&Member::local_user(), on, Timestamp::now()) {
                Ok(changed) => {
                    if changed {
                        daemon.appended(&chat, None);
                    }

                    NotificationsOutcome::Ok {
                        chat: Box::new(chat.summary()),
                    }
                }
                Err(error) => NotificationsOutcome::Failed {
                    message: error_sentence(&error),
                },
            },
        )
        .await
    }

    /// Posts `text`, a message of `her` own, in the app of id `app`, into
    /// chat `chat`, as every message is posted: the message as its chat
    /// holds it, or why it is not there, in a few words.
    pub(crate) async fn post_hers(
        &self,
        her: &Identifier,
        chat: &ConversationId,
        text: &VisibleText,
        app: &str,
    ) -> Result<StoredMessage, String> {
        let chat = self
            .chats()
            .get(chat)
            .ok_or_else(|| format!("there is no chat \"{chat}\""))?;
        let post = Post {
            from: Member::character(her.clone()),
            app: app.to_owned(),
            text: text.clone(),
            stamps: None,
        };

        match self.post(&chat, post).await {
            PostOutcome::Posted(message) | PostOutcome::AlreadyPosted(message) => Ok(message),
            PostOutcome::Refused { message, .. } => Err(message),
            PostOutcome::Failed(error) => Err(error_chain(&error)),
        }
    }

    pub(crate) async fn read_by_her(
        &self,
        her: &Identifier,
        message: &MessageId,
    ) -> Result<(), String> {
        let chat = self
            .chats()
            .get(message.conversation_id())
            .ok_or_else(|| format!("there is no chat \"{}\"", message.conversation_id()))?;
        let mut log = Arc::clone(&chat.log).lock_owned().await;
        let (daemon, reader, n) = (
            self.clone(),
            Member::character(her.clone()),
            message.number(),
        );

        blocking(move || daemon.mark_read(&mut log, &chat, &reader, n))
            .await
            .map(|_| ())
            .map_err(|error| error_chain(&error))
    }

    pub(crate) fn unread_for(&self, her: &Identifier) -> Vec<Taken> {
        let reader = Member::character(her.clone());

        self.chats()
            .of(&reader)
            .iter()
            .flat_map(|chat| {
                chat.view.read(|state| {
                    state
                        .unread_by(&reader)
                        .filter_map(|message| {
                            Some(Taken {
                                message: message.visible(chat.conversation.id()),
                                written: message.written.clone(),
                                source: message.source.clone()?,
                                client_message_id: message.client_message_id.clone()?,
                            })
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect()
    }

    /// The person's chat with `her`, made the first time it is asked for, as
    /// [`Daemon::open_conversation`] makes it.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when it cannot be made or given its writer.
    pub(crate) async fn direct_chat(
        &self,
        her: &Identifier,
    ) -> Result<ConversationId, StorageError> {
        let (daemon, her) = (self.clone(), her.clone());

        blocking(move || daemon.direct_now(&her))
            .await
            .map(|chat| chat.conversation.id().clone())
    }

    /// Whether `her` is in a chat.
    pub(crate) fn in_a_chat(&self, her: &Identifier) -> bool {
        !self.chats().of(&Member::character(her.clone())).is_empty()
    }

    /// What the daemon's start could not read of `her` chats, in a
    /// sentence, when there is any: the lines of hers it skipped, and the
    /// chats it left out that are hers, or may be, their records unread.
    pub(crate) fn skipped_in_chats(&self, her: &Identifier) -> Option<String> {
        let member = Member::character(her.clone());
        let chats = self.chats();
        let lines: Vec<String> = chats
            .of(&member)
            .iter()
            .filter_map(|chat| {
                chat.view.read(|state| {
                    let lines = state.skipped_lines();

                    (!lines.is_empty())
                        .then(|| format!("{lines} of chat {}", chat.conversation.id()))
                })
            })
            .collect();
        let skipped = (!lines.is_empty())
            .then(|| format!("skipped what could not be read, {}", lines.join(" and ")));
        let left_out = chats
            .left_out
            .iter()
            .filter(|left| {
                left.chat
                    .as_ref()
                    .is_none_or(|chat| chat.members().contains(&member))
            })
            .map(|left| {
                format!(
                    "left out chat {}, which cannot be used: {}",
                    left.directory, left.why
                )
            });
        let parts: Vec<String> = skipped.into_iter().chain(left_out).collect();

        (!parts.is_empty()).then(|| sentence(&format!("{}; the rest was read", parts.join("; "))))
    }

    /// The person's newest message to `her` as they wrote it, in their chat;
    /// none while they never wrote.
    pub(crate) fn person_wrote(&self, her: &Identifier) -> Option<VisibleText> {
        self.chats()
            .direct(her)?
            .view
            .read(|state| person_wrote(state).cloned())
    }

    /// What `read` makes of `her` chat with the person as its last append
    /// left it; none while they have no chat.
    pub(crate) fn in_direct_chat<T>(
        &self,
        her: &Identifier,
        read: impl FnOnce(&Conversation, &ChatState) -> T,
    ) -> Option<T> {
        let chat = self.chats().direct(her)?;

        Some(chat.view.read(|state| read(&chat.conversation, state)))
    }

    #[must_use]
    pub fn chat_summaries(&self) -> Vec<ChatSummary> {
        self.chats()
            .of(&Member::local_user())
            .iter()
            .map(Chat::summary)
            .collect()
    }

    /// The person's chat with `her`, found or made on the calling thread,
    /// which waits on the disk: one made is given its writer, and every
    /// character in it told.
    fn direct_now(&self, her: &Identifier) -> Result<Chat, StorageError> {
        let chats = self.chats();
        let _making = chats.making.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(chat) = chats.direct(her) {
            return Ok(chat);
        }

        let home = &self.world().home;
        let conversation =
            home.ensure_chat(vec![Member::character(her.clone()), Member::local_user()])?;
        let chat = Chat::new(conversation.clone(), home.chat_writer(&conversation)?);

        chats.all().push(chat.clone());
        self.told(&conversation, None);
        Ok(chat)
    }

    /// The person's chat `conversation` with a character, and hers; none
    /// while the home holds no such chat.
    fn person_chat(&self, conversation: &str) -> Option<(Chat, Identifier)> {
        let chat = self.chats().get(&ConversationId::new(conversation).ok()?)?;
        let character = chat.conversation.character()?.clone();

        Some((chat, character))
    }

    async fn post(&self, chat: &Chat, post: Post) -> PostOutcome {
        let mut log = Arc::clone(&chat.log).lock_owned().await;
        let Post {
            from,
            app,
            text,
            stamps,
        } = post;

        if let Some(message) = stamps.as_ref().and_then(|stamps| {
            chat.view
                .read(|state| state.posted(&stamps.client_message_id).cloned())
        }) {
            return PostOutcome::AlreadyPosted(message);
        }

        if let Some(away) = self.away(&chat.conversation, &from) {
            return PostOutcome::Refused {
                reason: TurnRefusal::CharacterUnavailable,
                message: self.unavailable(away.as_str()),
            };
        }

        let Some(her) = chat.conversation.character().cloned() else {
            return PostOutcome::Refused {
                reason: TurnRefusal::UnknownConversation,
                message: no_conversation(chat.conversation.id().as_str()),
            };
        };
        let Some(speakers) = self.speakers(&her).await else {
            return PostOutcome::Refused {
                reason: TurnRefusal::CharacterUnavailable,
                message: self.unavailable(her.as_str()),
            };
        };
        let theirs = from.is_local_user();
        let (text, written, translation) = match &speakers.translator {
            None => (text, None, None),
            Some(translator) => {
                let (recent, newest) = chat
                    .view
                    .read(|state| (recent(state), person_wrote(state).cloned()));
                let before = said(&recent);

                if theirs {
                    match translator.for_her(self, &text, &before).await {
                        Translation::Translated(hers) => (hers, Some(text), None),
                        Translation::Already => (text, None, None),
                        Translation::Failed(reason) => {
                            return PostOutcome::Refused {
                                reason: TurnRefusal::LineNotTranslated,
                                message: sentence(&format!(
                                    "Your message did not reach {}, because it could not be put \
                                     into her language: {reason}",
                                    speakers.hers
                                )),
                            };
                        }
                    }
                } else {
                    match translator
                        .for_person(self, &text, &before, newest.as_ref())
                        .await
                    {
                        Translation::Translated(theirs) => (text, None, Some(theirs)),
                        Translation::Already => (text, None, None),
                        Translation::Failed(reason) => {
                            self.note_maintenance(&her, translator.between.untranslated(&reason));
                            (text, None, None)
                        }
                    }
                }
            }
        };
        let new = NewMessage {
            name: if theirs {
                speakers.theirs
            } else {
                speakers.hers
            },
            from: from.clone(),
            app,
            text,
            written,
            translation,
            source: stamps.as_ref().map(|stamps| stamps.source.clone()),
            client_message_id: stamps.map(|stamps| stamps.client_message_id),
        };
        let (daemon, chat) = (self.clone(), chat.clone());

        // A caller who stops waiting cannot part the append from its telling.
        blocking(move || match log.append_message(new) {
            Ok(message) => {
                daemon.appended(&chat, Some(chat.message_event(&message)));
                daemon.told(&chat.conversation, Some(&from));
                PostOutcome::Posted(message)
            }
            Err(error) => PostOutcome::Failed(error),
        })
        .await
    }

    fn mark_read(
        &self,
        log: &mut ChatWriter,
        chat: &Chat,
        reader: &Member,
        n: NonZeroU64,
    ) -> Result<bool, StorageError> {
        let read_at = Timestamp::now();
        let advanced = log.append_read(reader, n, read_at.clone())?;

        if advanced {
            self.appended(
                chat,
                Some(Event::ChatRead {
                    conversation_id: chat.conversation.id().clone(),
                    reader: reader.clone(),
                    message_id: MessageId::new(chat.conversation.id().clone(), n),
                    read_at,
                }),
            );
        }

        Ok(advanced)
    }

    fn appended(&self, chat: &Chat, line: Option<Event>) {
        if chat.conversation.members().contains(&Member::local_user()) {
            let events = &self.world().events;

            if let Some(line) = line {
                events.emit(line);
            }

            events.emit(Event::ChatChanged {
                chat: chat.summary(),
            });
        }
    }

    /// A character in `chat` other than `from` who takes nothing now: she
    /// failed, or she does not run.
    fn away<'c>(&self, chat: &'c Conversation, from: &Member) -> Option<&'c Identifier> {
        chat.members()
            .iter()
            .filter(|member| member.kind == VisibleMessageRole::Character && *member != from)
            .map(|member| &member.id)
            .find(|id| !self.live(id).is_some_and(|handle| handle.takes_lines()))
    }

    /// Tells each character in `chat` but `from` that her chats changed: a
    /// message there rings her, and a chat new to her is one she is in.
    fn told(&self, chat: &Conversation, from: Option<&Member>) {
        for member in chat.members() {
            if member.kind == VisibleMessageRole::Character
                && Some(member) != from
                && let Some(handle) = self.live(&member.id)
            {
                handle.chats_changed();
            }
        }
    }

    /// Her chat with the person as her package and her settings have it
    /// now, read on the blocking pool; none once the home holds her no
    /// more, or her settings cannot be read.
    async fn speakers(&self, her: &Identifier) -> Option<Speakers> {
        let (world, her) = (Arc::clone(self.world()), her.clone());

        blocking(move || Speakers::of(&world, &her)).await
    }
}

impl Speakers {
    fn of(world: &World, her: &Identifier) -> Option<Self> {
        let discovery = discover(world.home.root());
        let definition = discovery.find(her.as_str()).ok()?;
        let settings = settings_now(world, definition)?;
        let host = settings.host();
        let hers = definition.profile.display_name.clone();

        Some(Self {
            theirs: host.user_display_name.clone(),
            translator: HerTranslator::of(host, hers.clone()),
            hers,
        })
    }
}

/// What came in Telegram is Telegram's to announce.
fn notifies(state: &ChatState, message: &StoredMessage) -> bool {
    !message.from.is_local_user()
        && message.app == MESSAGES
        && state.notifications_on(&Member::local_user())
}

/// What a chat the home does not hold is said to be.
pub(crate) fn no_conversation(conversation: &str) -> String {
    format!("Conversation \"{conversation}\" does not exist.")
}

fn recent(state: &ChatState) -> Vec<StoredMessage> {
    let messages = state.messages();

    messages[messages.len().saturating_sub(BEFORE_TRANSLATED)..].to_vec()
}

/// `messages`, each as its author wrote it: the person's in their own
/// words, and hers as she wrote it.
fn said(messages: &[StoredMessage]) -> Vec<Said<'_>> {
    messages
        .iter()
        .map(|message| Said {
            role: message.from.kind,
            text: message.written.as_ref().unwrap_or(&message.text),
        })
        .collect()
}

/// The person's newest message in a chat as they wrote it.
fn person_wrote(state: &ChatState) -> Option<&VisibleText> {
    state
        .messages()
        .iter()
        .rev()
        .find(|message| message.from.is_local_user())
        .map(|message| message.written.as_ref().unwrap_or(&message.text))
}
