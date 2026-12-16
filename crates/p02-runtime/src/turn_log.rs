//! Her turn log as her turns run on it: the current session under its
//! writer, and the turns it takes one at a time, a message she reads or a
//! moment of hers.

use std::num::{NonZeroU32, NonZeroU64};

use async_trait::async_trait;
use p02_characters::Persona;
use p02_contracts::{ConversationTurn, Rang, RoleModelAdapter};
use p02_core::{
    AppNames, Calendar, CharacterProfile, ClientStamp, EventId, EventIdentity, MessageId,
    SessionId, SpeakerName, Timestamp, VisibleMessage, VisibleText,
};
use p02_plugins::PluginHost;
use p02_shared::error_chain;
use p02_store::{
    CharacterData, ContinuedFrom, Home, LogRecord, RecordBody, SessionContinuation,
    SessionContinued, SessionWriter, SkippedLines, StorageError, Summarizer,
};

use crate::turn::{self, CompletedTurn, Occasion, Progress, RejectedTurn, RunTurnError};

/// A character as her turns run her: who she is, and the persona her model
/// is given.
#[derive(Clone, Debug)]
pub struct Character {
    /// Her id, and the name her replies carry.
    pub profile: CharacterProfile,
    pub persona: Persona,
}

/// A message she takes in a turn: as she reads it, with the person's words
/// beside it when the translator changed them, and the stamps their client
/// put on it.
#[derive(Clone, Debug)]
pub struct Taken {
    pub message: VisibleMessage,
    pub written: Option<VisibleText>,
    /// The surface the message came from.
    pub source: ClientStamp,
    /// The id the client posted the message under.
    pub client_message_id: ClientStamp,
}

/// A message of hers as its chat took it, with the same words in the
/// person's language when they read another.
#[derive(Clone, Debug)]
pub struct Posted {
    pub message: VisibleMessage,
    pub translation: Option<VisibleText>,
}

/// Her turn log on one home: the writer of its current session. It takes
/// one turn at a time, so `&mut self` is its queue.
#[derive(Debug)]
#[must_use = "a turn log holds its writer until it is closed"]
pub struct TurnLog {
    character: Character,
    /// None once a panic on the blocking pool, or a turn dropped before it
    /// ended, lost it.
    disk: Option<Disk>,
    skipped: Option<String>,
}

/// What became of a turn.
#[derive(Debug)]
pub enum Delivery {
    /// The turn completed, and the session continued after it when it was
    /// due to.
    Completed(CompletedTurn),
    /// The turn ended refused, what it committed kept.
    Rejected(RejectedTurn),
    /// The runtime itself failed, so the turn is fatal: its caller restarts
    /// the character.
    Failed(RunTurnError),
}

/// What a turn is answered with: the name the person goes by, the names of
/// the apps they write in, the apps her messages go in now, the
/// character's model, her plugins, the size of her model's window in
/// tokens, as her settings say, the calendar of her world, and her chats,
/// in which she reads a message and posts hers. Its keeper brings it up to
/// date before her turn, and the turn before each request to the model
/// after its first.
#[async_trait]
pub trait Mind: Send + Sync {
    fn person(&self) -> &SpeakerName;

    fn apps(&self) -> &AppNames;

    /// The apps her messages go in now, read as it is asked.
    fn apps_now(&self) -> AppNames;

    fn adapter(&self) -> &dyn RoleModelAdapter;

    fn host(&self) -> &PluginHost;

    fn context_window(&self) -> NonZeroU64;

    /// The calendar her dates are told in: her world's, or the person's
    /// when she lives in none.
    fn calendar(&self) -> Calendar;

    /// Marks `message` read by her in its chat: when she read it.
    ///
    /// # Errors
    ///
    /// Why it could not be marked, in a sentence.
    async fn read(&self, message: &MessageId) -> Result<Timestamp, String>;

    /// Posts `text`, a message of hers, in the app of id `app`: into the
    /// chat of the message her turn took, or in a moment of hers into her
    /// chat with the person.
    ///
    /// # Errors
    ///
    /// Why it could not be posted, in a sentence.
    async fn post(&self, text: &VisibleText, app: &str) -> Result<Posted, String>;

    /// Built again from her settings when they changed since it was
    /// built: true when it was.
    ///
    /// # Errors
    ///
    /// The sentence that says why her settings no longer build her.
    async fn refresh(&mut self) -> Result<bool, String>;
}

/// What a turn log keeps on the disk, which only a blocking thread touches.
#[derive(Debug)]
pub(crate) struct Disk {
    data: CharacterData,
    pub(crate) writer: SessionWriter,
}

/// Runs `work` over the turn log's disk state on tokio's blocking pool,
/// where the store may wait on a lock, and puts the state back. A panic in
/// `work` loses the state, and every later step is refused: the fatal path,
/// on which the character restarts.
pub(crate) async fn on_disk<T: Send + 'static>(
    slot: &mut Option<Disk>,
    work: impl FnOnce(&mut Disk) -> Result<T, RunTurnError> + Send + 'static,
) -> Result<T, RunTurnError> {
    let mut disk = slot.take().ok_or(RunTurnError::StateLost)?;
    let (disk, done) = blocking(move || {
        let done = work(&mut disk);

        (disk, done)
    })
    .await?;

    *slot = Some(disk);
    done
}

/// Runs `work` on tokio's blocking pool: the one way the runtime reaches
/// the disk.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, RunTurnError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(RunTurnError::Interrupted)
}

impl TurnLog {
    /// Opens her turn log on `home`: her data directory is made the first
    /// time, and the latest session resumed under its writer lease, or her
    /// first made. The store's work is synchronous and may wait on a lock,
    /// so the caller runs this on the blocking pool.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the home or her data is refused, the session's
    /// lease is held elsewhere, or a session cannot be read; the lease, once
    /// taken, is released first.
    pub fn open(home: &Home, character: Character) -> Result<Self, StorageError> {
        let data = CharacterData::ensure(home, &character.profile.id)?;
        let (writer, skipped) = current_session(&data)?;

        Ok(Self {
            disk: Some(Disk { data, writer }),
            character,
            skipped,
        })
    }

    /// What the open read past because it could not be read, rows of her
    /// sessions catalog and lines of the session it resumed, in a
    /// sentence; none when it read everything.
    #[must_use]
    pub fn skipped(&self) -> Option<&str> {
        self.skipped.as_deref()
    }

    /// Takes `taken`, a message she reads now, through its turn, as `mind`
    /// answers it: marked read in its chat first, which a turn that cannot
    /// do fails before anything of it is recorded. `listener` hears the
    /// turn's progress on the turn's own task, in order, and is never
    /// awaited.
    ///
    /// A turn dropped before it ends loses the turn log, as a panic on the
    /// blocking pool does: every later step fails. The turn log opens again
    /// once the disk work in flight lets its lease go, and its next turn
    /// closes the one the dropped turn left open.
    pub async fn take(
        &mut self,
        taken: Taken,
        mind: &mut dyn Mind,
        listener: &(dyn Fn(Progress) + Send + Sync),
    ) -> Delivery {
        let read_at = match mind.read(&taken.message.id).await {
            Ok(read_at) => read_at,
            Err(reason) => return Delivery::Failed(RunTurnError::Chat(reason)),
        };

        turn::run(
            &mut self.disk,
            Occasion::Message {
                taken: Box::new(taken),
                read_at,
            },
            &self.character,
            mind,
            listener,
        )
        .await
    }

    /// Takes a moment of hers through the turn, as `mind` answers it: a turn
    /// nobody began, which takes no message and may end without a word, and
    /// tells her `rang`, what rang on her phone, when its ringing began it.
    /// `listener` hears it as it hears a message's turn, and a moment
    /// dropped before it ends loses the turn log as a message's turn does.
    pub async fn moment(
        &mut self,
        rang: Vec<Rang>,
        mind: &mut dyn Mind,
        listener: &(dyn Fn(Progress) + Send + Sync),
    ) -> Delivery {
        turn::run(
            &mut self.disk,
            Occasion::Moment(rang),
            &self.character,
            mind,
            listener,
        )
        .await
    }

    /// Ends the turn log: its session's lease is released. What failed, in
    /// a sentence, when anything did.
    pub async fn close(mut self) -> Option<String> {
        let Some(disk) = self.disk.take() else {
            return Some(error_chain(&RunTurnError::StateLost));
        };

        blocking(move || disk.writer.release())
            .await
            .err()
            .map(|error| error_chain(&error))
    }
}

/// The current session of her turn log under its writer, and what reading
/// it skipped, in a sentence; the writer is released again on a failure
/// after it was taken.
fn current_session(data: &CharacterData) -> Result<(SessionWriter, Option<String>), StorageError> {
    let mut writer = resume(data)?;

    match skipped_reading(data, &mut writer) {
        Ok(skipped) => Ok((writer, skipped)),
        Err(error) => {
            writer.release();
            Err(error)
        }
    }
}

/// What reading her sessions catalog and the session `writer` resumed
/// skipped, in a sentence, when either skipped anything.
fn skipped_reading(
    data: &CharacterData,
    writer: &mut SessionWriter,
) -> Result<Option<String>, StorageError> {
    let session = writer.session_id().clone();
    let rows = data.sessions()?.skipped_lines;

    Ok(skipped(&rows, &session, writer.replay()?.skipped_lines()))
}

/// What reading `rows` of her sessions catalog and `lines` of `session`
/// skipped, in a sentence, when either skipped anything.
fn skipped(rows: &SkippedLines, session: &SessionId, lines: &SkippedLines) -> Option<String> {
    let mut parts = Vec::new();

    if !rows.is_empty() {
        parts.push(format!("{rows} of her sessions catalog"));
    }

    if !lines.is_empty() {
        parts.push(format!("{lines} of session {session}"));
    }

    (!parts.is_empty()).then(|| {
        format!(
            "Skipped what could not be read, {}; the rest was read.",
            parts.join(" and ")
        )
    })
}

/// The latest whole session of her turn log under its writer, or her
/// first, made now. A latest session past the first that holds no record
/// is what a rotation interrupted before its continuation record left: it
/// is discarded, and the one before it tried.
fn resume(data: &CharacterData) -> Result<SessionWriter, StorageError> {
    loop {
        let Some(latest) = data.latest_segment()? else {
            return data.create_session();
        };
        let mut writer = data.session_log(latest.session_id()).writer()?;
        let left_by_a_rotation = match writer.replay() {
            Ok(replay) => {
                latest.session_id().segment() > NonZeroU64::MIN && replay.records().is_empty()
            }
            Err(error) => {
                writer.release();
                return Err(error);
            }
        };

        if !left_by_a_rotation {
            return Ok(writer);
        }

        writer.discard()?;
    }
}

/// What a rotation whose first record never landed says of the session it
/// made, when discarding that session failed too.
const LEFT_EMPTY: &str = "the session it made stays empty, for the next open to discard";

/// What a continuation records, but the sessions it continues and opens.
#[derive(Debug)]
pub(crate) struct Next {
    /// The event of the turn the session it continues ended on.
    pub(crate) last_event_id: EventId,
    pub(crate) summary: String,
    pub(crate) summarized_turn_count: NonZeroU32,
    pub(crate) carried_turns: Vec<ConversationTurn>,
    pub(crate) summarizer: Summarizer,
}

impl Disk {
    /// Appends a record of `body`, about the event `identity`, to the
    /// current session.
    pub(crate) fn append(
        &mut self,
        identity: &EventIdentity,
        body: RecordBody,
    ) -> Result<(), RunTurnError> {
        self.writer.append(LogRecord::new(identity.clone(), body))?;
        Ok(())
    }

    /// Continues the current session in the next, `next` its first record
    /// and the commit point: a session whose record never landed is
    /// discarded again through its writer, and the turn log stays where it
    /// was. After it, the old session's lease is released. What failed, in
    /// a sentence.
    pub(crate) fn continue_in(&mut self, next: Next) -> Option<String> {
        let from = self.writer.session_id().clone();
        let mut writer = match self.data.continue_session(&from) {
            Ok(writer) => writer,
            Err(error) => return Some(error_chain(&error)),
        };
        let continuation = SessionContinuation::new(
            writer.session_id().clone(),
            ContinuedFrom {
                session_id: from,
                last_event_id: next.last_event_id,
            },
            next.summary,
            next.summarized_turn_count,
            next.carried_turns,
            next.summarizer,
        );

        if let Err(error) = writer.append(LogRecord::new(
            EventIdentity::mint(),
            RecordBody::SessionContinued(SessionContinued {
                session_continuation: continuation,
            }),
        )) {
            let failure = error_chain(&error);

            return Some(match writer.discard() {
                Ok(()) => failure,
                Err(discard) => format!("{failure}; {LEFT_EMPTY}: {}", error_chain(&discard)),
            });
        }

        std::mem::replace(&mut self.writer, writer).release();
        None
    }
}
