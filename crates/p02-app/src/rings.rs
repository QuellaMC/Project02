//! Her phone's rings as her actor keeps them: the messages in her chats she
//! has not read, which ring at once, read at her boot, after every turn of
//! hers and whenever her chats change; the rings that may wake her, read
//! whenever she is built, since her settings say whether she runs a phone,
//! and again after every turn of hers and whenever the person changes her
//! phone, since those alone set, clear or quiet one; and the rings a moment
//! told that did not leave her phone, which wait for a turn of hers that
//! completes. Beside them, when a plugin of her world next wakes her, which
//! she waits for by the wall clock as for a ring, and when her last moment
//! for such a wake began: her world wakes her once for all that came due by
//! then.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::Duration;

use p02_contracts::{FileStoreBackend, Rang};
use p02_core::{Calendar, ConversationId, MessageId, Timestamp};
use p02_phone::{Now, Phone, SetRing};
use p02_runtime::Taken;
use p02_shared::{error_chain, sentence};
use p02_wire::PhoneRing;

use crate::daemon::blocking;
use crate::phone::lease;

/// A ring is due by the wall clock, and a sleep counts the machine's own
/// clock, which stands still while the machine sleeps and goes on when the
/// wall clock is set: so her actor sleeps toward a ring half a minute at a
/// stretch at most and then reads the wall clock again, and a ring comes
/// late rather than never, and never early.
const LOOK_AGAIN: Duration = Duration::from_secs(30);

/// The messages in her chats she has not read, as her actor last read
/// them, each as she takes it.
#[derive(Debug, Default)]
pub(crate) struct ChatRings {
    /// In each of her chats, oldest first, the chats in the order they were
    /// made.
    unread: Vec<Taken>,
    took: HashMap<ConversationId, Took>,
}

/// A message a turn of hers took, and the newest message unread in its chat
/// as she took it. Until she has read it, nothing in its chat rings, since
/// her read of a later one would cover it; once a message newer than that
/// newest comes, her chat rings again from its oldest, so a read that fails
/// for good is tried again once for each new message, never in a loop.
#[derive(Debug)]
struct Took {
    message: NonZeroU64,
    newest: NonZeroU64,
}

/// Her phone's rings, as her actor last read them.
#[derive(Debug, Default)]
pub(crate) struct Rings {
    /// Every ring set on her phone, soonest first.
    set: Vec<SetRing>,
    /// The rings a moment told that did not leave her phone, since the
    /// moment did not complete or her phone could not let them go: none
    /// of them rings again until a turn of hers completes.
    held: Vec<SetRing>,
}

/// Her world's wakes, as her actor keeps them while it runs.
#[derive(Debug, Default)]
pub(crate) struct WorldWake {
    /// When a plugin of her world next wakes her, as she last read it: none
    /// while she lives in no world, or no plugin of hers is to wake her.
    next: Option<Timestamp>,
    /// When her last moment for a wake began, which was for all that came
    /// due by then: a wake at or before it is none of hers to hold again,
    /// and its ring rings at the next read of her world, by anyone. A run
    /// of her actor begins with none, so a wake that came due while she did
    /// not run still gives her its one moment.
    woke: Option<Timestamp>,
}

/// What her phone said, read under one lease of its store.
struct Looked {
    /// The rings set on it; none when they could not be read.
    set: Vec<SetRing>,
    /// Whether the rings told left it, but those their apps set anew.
    let_go: bool,
    /// What failed, a sentence each.
    failures: Vec<String>,
}

impl ChatRings {
    /// The message that rings her first: the oldest she has not read.
    pub(crate) fn next(&self) -> Option<&Taken> {
        self.unread.first()
    }

    pub(crate) fn read(&mut self, unread: Vec<Taken>) {
        self.took.retain(|chat, took| {
            let numbers = || {
                unread
                    .iter()
                    .map(|message| &message.message.id)
                    .filter(|id| id.conversation_id() == chat)
                    .map(MessageId::number)
            };

            numbers().any(|n| n == took.message) && numbers().all(|n| n <= took.newest)
        });
        self.unread = unread;
        self.unread
            .retain(|message| !self.took.contains_key(message.message.id.conversation_id()));
    }

    pub(crate) fn took(&mut self, message: &Taken) {
        let id = &message.message.id;
        let newest = self
            .unread
            .iter()
            .map(|unread| &unread.message.id)
            .filter(|unread| unread.conversation_id() == id.conversation_id())
            .map(MessageId::number)
            .fold(id.number(), Ord::max);

        self.took.insert(
            id.conversation_id().clone(),
            Took {
                message: id.number(),
                newest,
            },
        );
        self.unread
            .retain(|unread| unread.message.id.conversation_id() != id.conversation_id());
    }
}

impl Rings {
    /// How long until her next ring is due by the wall clock, which reads
    /// `now`, as [`until`] waits for it.
    pub(crate) fn wait(&self, now: &Timestamp) -> Option<Duration> {
        Some(until(self.ringing().next()?.ring.at(), now))
    }

    /// Every ring due by `now`, soonest first, but those held.
    pub(crate) fn due(&self, now: &Timestamp) -> Vec<SetRing> {
        self.ringing()
            .take_while(|ring| ring.ring.at() <= now)
            .cloned()
            .collect()
    }

    /// Holds `told`, which a moment that never began would have told.
    pub(crate) fn hold(&mut self, told: Vec<SetRing>) {
        self.held.extend(told);
    }

    /// Reads the rings set on her phone from `phone`, its store with the
    /// calendar it tells its dates in, none while she runs no phone. What
    /// failed, a sentence each.
    pub(crate) async fn read(
        &mut self,
        phone: Option<(Arc<dyn FileStoreBackend>, Calendar)>,
    ) -> Vec<String> {
        self.look(phone, Vec::new()).await.1
    }

    /// After a turn of hers that told `told`, and `completed` or not: when
    /// it completed, the rings held ring again and those it told are handed
    /// to their apps, and the ones that did not leave her phone are held,
    /// as are all it told when it did not complete. Then the rings set are
    /// read anew. What failed, a sentence each.
    pub(crate) async fn after_turn(
        &mut self,
        phone: Option<(Arc<dyn FileStoreBackend>, Calendar)>,
        told: Vec<SetRing>,
        completed: bool,
    ) -> Vec<String> {
        if !completed {
            self.held.extend(told);
            return self.read(phone).await;
        }

        self.held.clear();

        let (let_go, failures) = self.look(phone, told.clone()).await;

        if !let_go {
            self.held.extend(told);
        }

        failures
    }

    /// Hands `told` to their apps on her phone, when there are any, then
    /// reads the rings set on it, all under one lease of `phone`, its store,
    /// on the blocking pool, in the calendar it comes with: whether the
    /// rings told left it, and what failed, a sentence each. She who runs no
    /// phone has no rings.
    async fn look(
        &mut self,
        phone: Option<(Arc<dyn FileStoreBackend>, Calendar)>,
        told: Vec<SetRing>,
    ) -> (bool, Vec<String>) {
        let Some((store, calendar)) = phone else {
            self.set.clear();
            return (told.is_empty(), Vec::new());
        };
        let looked = blocking(move || look(store.as_ref(), calendar, &told)).await;

        self.set = looked.set;
        (looked.let_go, looked.failures)
    }

    /// The rings set, soonest first, but those held.
    fn ringing(&self) -> impl Iterator<Item = &SetRing> {
        self.set.iter().filter(|ring| !self.held.contains(ring))
    }
}

impl WorldWake {
    /// How long until the next wake she holds is due by the wall clock,
    /// which reads `now`, as [`until`] waits for it.
    pub(crate) fn wait(&self, now: &Timestamp) -> Option<Duration> {
        self.next.as_ref().map(|next| until(next, now))
    }

    /// Whether the next wake she holds is due by `now`.
    pub(crate) fn due(&self, now: &Timestamp) -> bool {
        self.next.as_ref().is_some_and(|next| next <= now)
    }

    /// Holds `next`, what her world says as she is built or after a turn of
    /// hers, as [`Self::hers`] keeps it.
    pub(crate) fn read(&mut self, next: Option<Timestamp>) {
        self.next = self.hers(next);
    }

    /// Holds `next`, what her world says once it changed, read at `now`, as
    /// [`Self::hers`] keeps it; but one she holds that is due stays until
    /// she takes her moment, since a look of the person's, or a turn of a
    /// character she lives with, may have rung it already.
    pub(crate) fn changed(&mut self, next: Option<Timestamp>, now: &Timestamp) {
        if !self.due(now) {
            self.next = self.hers(next);
        }
    }

    /// Her moment for the wake she holds begins at `now`: her world has
    /// woken her for all that came due by then.
    pub(crate) fn begins(&mut self, now: Timestamp) {
        self.woke = Some(now);
    }

    /// Lets go of one she holds that is due by `now`, whose moment never
    /// began, so that it begins no other at once: its ring stays set in her
    /// world, for her next turn to find.
    pub(crate) fn missed(&mut self, now: &Timestamp) {
        if self.due(now) {
            self.next = None;
        }
    }

    /// `next`, unless it is at or before the moment her world last woke
    /// her: a wake that has had its moment is none of hers to hold again.
    fn hers(&self, next: Option<Timestamp>) -> Option<Timestamp> {
        next.filter(|next| self.woke.as_ref().is_none_or(|woke| next > woke))
    }
}

/// How long until `at` by the wall clock, which reads `now`: half a minute
/// at most, after which it is read again, and nothing once `at` is past.
fn until(at: &Timestamp, now: &Timestamp) -> Duration {
    let left = u64::try_from(at.unix_millis() - now.unix_millis()).unwrap_or(0);

    Duration::from_millis(left).min(LOOK_AGAIN)
}

/// What `rings` tell her, as a moment of hers carries it.
pub(crate) fn rang(rings: &[SetRing]) -> Vec<Rang> {
    rings
        .iter()
        .map(|set| Rang {
            app: set.app_name.clone(),
            title: set.ring.title().to_owned(),
            body: set.ring.body().map(str::to_owned),
            at: set.ring.at().clone(),
        })
        .collect()
}

/// What rings on her phone while the moment that tells `rings` runs, as a
/// client reads it.
pub(crate) fn ringing(rings: &[SetRing]) -> Vec<PhoneRing> {
    rings
        .iter()
        .map(|set| PhoneRing {
            app_name: set.app_name.clone(),
            title: set.ring.title().to_owned(),
            body: set.ring.body().map(str::to_owned),
            at: set.ring.at().clone(),
        })
        .collect()
}

/// Her phone under one lease of `store`, in her `calendar`: `told` handed
/// to their apps, when there are any, then the rings set on it.
fn look(store: &dyn FileStoreBackend, calendar: Calendar, told: &[SetRing]) -> Looked {
    let unread = |why: String| Looked {
        set: Vec::new(),
        let_go: told.is_empty(),
        failures: vec![sentence(&format!(
            "her phone could not be read, and nothing on it rings until her next turn ends: {why}"
        ))],
    };
    let phone = match Phone::bundled() {
        Ok(phone) => phone,
        Err(error) => return unread(error_chain(error)),
    };
    let mut files = match lease(store) {
        Ok(files) => files,
        Err(error) => return unread(error_chain(&error)),
    };
    let mut failures = Vec::new();
    let let_go = told.is_empty()
        || match phone.told(files.as_mut(), told, &Now::system(calendar)) {
            Ok(rang) => {
                failures.extend(
                    rang.iter()
                        .map(|failure| sentence(&format!("after it rang, {failure}"))),
                );
                true
            }
            Err(error) => {
                failures.push(sentence(&format!(
                    "what rang on her phone could not be put away, and rings again after her \
                     next turn: {}",
                    error_chain(&error)
                )));
                false
            }
        };
    let set = phone.rings(files.as_ref()).unwrap_or_else(|error| {
        failures.push(sentence(&format!(
            "her phone could not be read, and nothing on it rings until her next turn ends: {}",
            error_chain(&error)
        )));
        Vec::new()
    });

    Looked {
        set,
        let_go,
        failures,
    }
}

#[cfg(test)]
mod tests {
    use p02_core::{
        ClientStamp, Member, SpeakerName, VisibleMessage, VisibleMessageRole, VisibleText,
    };
    use p02_shared::Identifier;
    use serde_json::json;

    use super::*;

    fn message(chat: &str, number: u64) -> Taken {
        Taken {
            message: VisibleMessage {
                id: MessageId::new(
                    ConversationId::new(chat).unwrap(),
                    NonZeroU64::new(number).unwrap(),
                ),
                role: VisibleMessageRole::User,
                speaker_id: Member::local_user_id().clone(),
                speaker_name: SpeakerName::new("Sam").unwrap(),
                text: VisibleText::normalize("Tea?").unwrap(),
                sent_at: Timestamp::new("2026-12-15T09:14:03.120Z").unwrap(),
            },
            written: None,
            source: ClientStamp::new("web").unwrap(),
            client_message_id: ClientStamp::new(&format!("line-{number}")).unwrap(),
        }
    }

    fn ringing(rings: &ChatRings) -> Option<String> {
        rings.next().map(|ring| ring.message.id.to_string())
    }

    /// No client can fail her read without failing the turn that reads.
    #[test]
    fn a_ring_she_took_does_not_ring_again() {
        let unread = || {
            vec![
                message("conv_1", 1),
                message("conv_1", 2),
                message("conv_2", 1),
            ]
        };
        let mut rings = ChatRings::default();

        rings.read(unread());
        rings.took(&message("conv_1", 1));
        rings.read(unread());

        assert_eq!(ringing(&rings).as_deref(), Some("conv_2:message-1"));

        rings.took(&message("conv_2", 1));
        rings.read(unread());

        assert_eq!(ringing(&rings), None);

        rings.read(vec![message("conv_1", 2), message("conv_2", 1)]);

        assert_eq!(ringing(&rings).as_deref(), Some("conv_1:message-2"));
    }

    #[test]
    fn a_newer_message_rings_the_one_she_took_again() {
        let mut rings = ChatRings::default();

        rings.read(vec![message("conv_1", 1), message("conv_1", 2)]);
        rings.took(&message("conv_1", 1));
        rings.read(vec![
            message("conv_1", 1),
            message("conv_1", 2),
            message("conv_1", 3),
        ]);

        assert_eq!(ringing(&rings).as_deref(), Some("conv_1:message-1"));

        rings.took(&message("conv_1", 1));
        rings.read(vec![
            message("conv_1", 1),
            message("conv_1", 2),
            message("conv_1", 3),
        ]);

        assert_eq!(ringing(&rings), None);
    }

    /// No client can make a machine sleep through a ring: her actor sleeps
    /// toward one half a minute at most before it reads the wall clock
    /// again, and a ring past due is due at once.
    #[test]
    fn her_actor_reads_the_wall_clock_again_within_half_a_minute() {
        let rings = Rings {
            set: vec![SetRing {
                app: Identifier::new("clock").unwrap(),
                app_name: "Clock".to_owned(),
                ring: serde_json::from_value(json!({
                    "id": "a1",
                    "at": "2026-11-12T07:00:00.000Z",
                    "title": "Alarm",
                }))
                .unwrap(),
            }],
            held: Vec::new(),
        };
        let waited = |now: &str| rings.wait(&Timestamp::new(now).unwrap());

        assert_eq!(waited("2026-11-11T23:00:00.000Z"), Some(LOOK_AGAIN));
        assert_eq!(
            waited("2026-11-12T06:59:55.500Z"),
            Some(Duration::from_millis(4_500))
        );
        assert_eq!(waited("2026-11-12T07:00:01.000Z"), Some(Duration::ZERO));
    }

    /// No client can see the wake her actor holds: while it is not due, it
    /// is what her world says each time it changed; once it is due, it
    /// stays when her world changed, which a look of the person's may have
    /// rung, until a turn of hers reads her world again.
    #[test]
    fn a_wake_she_holds_that_is_due_stays_when_her_world_changes_until_her_turn() {
        let at = |moment: &str| Timestamp::new(moment).unwrap();
        let mut wake = WorldWake::default();

        wake.read(Some(at("2026-12-01T09:00:00.000Z")));
        wake.changed(
            Some(at("2026-12-01T10:00:00.000Z")),
            &at("2026-12-01T08:59:59.000Z"),
        );

        assert_eq!(
            wake.wait(&at("2026-12-01T09:59:59.000Z")),
            Some(Duration::from_secs(1))
        );

        wake.changed(None, &at("2026-12-01T10:00:00.000Z"));

        assert!(wake.due(&at("2026-12-01T10:00:00.000Z")));

        wake.read(Some(at("2026-12-01T11:00:00.000Z")));

        assert!(!wake.due(&at("2026-12-01T10:00:00.000Z")));
    }

    /// No client can bring about a read of her world that leaves a wake
    /// due behind her moment for it: once that moment began, her world has
    /// woken her for all that came due by then, so the same wake read again
    /// after a turn of hers, or an earlier one once her world changed, is
    /// not held, and a later one is, either way.
    #[test]
    fn once_her_moment_for_a_wake_began_only_a_later_wake_wakes_her_again() {
        let at = |moment: &str| Timestamp::new(moment).unwrap();
        let now = at("2026-12-01T10:00:01.000Z");
        let mut wake = WorldWake::default();

        wake.read(Some(at("2026-12-01T10:00:00.000Z")));
        wake.begins(now.clone());
        wake.read(Some(at("2026-12-01T10:00:00.000Z")));

        assert_eq!(wake.wait(&now), None);

        wake.changed(Some(at("2026-12-01T09:00:00.000Z")), &now);

        assert_eq!(wake.wait(&now), None);

        wake.changed(Some(at("2026-12-01T10:00:02.000Z")), &now);

        assert_eq!(wake.wait(&now), Some(Duration::from_secs(1)));

        wake.read(Some(at("2026-12-01T10:00:03.000Z")));

        assert_eq!(wake.wait(&now), Some(Duration::from_secs(2)));
    }
}
