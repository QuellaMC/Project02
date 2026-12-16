//! Her phone as a client reads it, from her data whether she runs or not:
//! her apps, the apps that carry her messages now, those it comes with and
//! those installed on it, what she has in front with its screen, what she
//! last did on it, the newest message of hers the person read and what
//! rings; and one view's screen, which a person looking around her phone
//! reads, and which changes nothing of hers. Her chat with the person, as
//! her phone's own apps show it, is the daemon's to say.

use std::sync::Arc;
use std::time::{Duration, Instant};

use p02_characters::discover;
use p02_contracts::{CharacterStorage, FileStoreBackend, LeasedFiles, StoreError};
use p02_core::{AppNames, Calendar, Conversation, Member, MessageId, Timestamp};
use p02_phone::{
    Account, AccountKind, Chats, Listed, Now, OnPhone, Phone, PhoneError, Source, it_may,
};
use p02_plugins::PHONE_PLUGIN;
use p02_shared::{Identifier, error_chain, error_sentence, sentence};
use p02_store::{CharacterData, ChatState};
use p02_wire::{
    AppAccount, AppSignIn, AppSource, AppView, HistoryMessage, PersonAccount, PhoneApp, PhoneDid,
    PhoneFront, PhoneOutcome, PhoneRead, PhoneRefusal, PhoneRing, Screen, ScreenOutcome,
    ScreenRefusal,
};

use crate::connections::Linked;
use crate::daemon::{Daemon, WeakDaemon, World, blocking};
use crate::history;
use crate::reconcile::{runs, settings_now};
use crate::world::calendar_of;

/// How long a store of hers is waited for, her phone's or her world's
/// files, which a call of her tools holds a moment at most.
const LEASE: Duration = Duration::from_secs(10);

/// Why her phone was not reached, in a sentence: the daemon knows no such
/// character, her settings give her none, or it could not be read.
pub(crate) enum Unread {
    UnknownCharacter(String),
    NoPhone(String),
    Failed(String),
}

/// Her phone as the daemon reaches it, whether she runs or not: whose it
/// is, the phone every character has, its store in her data, her chat with
/// the person as her phone's own apps show it, and the calendar of her
/// world, which it tells its dates in.
#[derive(Clone, Debug)]
pub(crate) struct HerPhone {
    /// Her id, as the daemon knows her.
    pub(crate) id: Identifier,
    pub(crate) phone: &'static Phone,
    store: Arc<dyn FileStoreBackend>,
    pub(crate) chats: HerChats,
    calendar: Calendar,
}

/// Her chat with the person as her phone's own apps show it, as the
/// daemon says while it lasts: the apps that carry her messages now, the
/// newest messages that went through one, and the newest of hers the
/// person read.
#[derive(Clone, Debug)]
pub(crate) struct HerChats {
    daemon: WeakDaemon,
    id: Identifier,
}

impl Daemon {
    /// Her phone as it stands: her apps, what she has in front with its
    /// screen, what she last did on it and the newest message of hers the
    /// person read, read from her data on the blocking pool under a lease
    /// of its store, and what rings on it as her actor last published.
    pub async fn phone(&self, character: &str) -> PhoneOutcome {
        let world = Arc::clone(self.world());
        let daemon = self.downgrade();
        let ringing = self.ringing(character);
        let character = character.to_owned();

        blocking(move || {
            HerPhone::of(&world, daemon, &character).and_then(|her| {
                let linked = Linked::now(&world);

                her.with(|phone, files| {
                    let now = Now::system(her.calendar);

                    shown(phone, files, &her.chats, &now, ringing, &linked)
                })
            })
        })
        .await
        .unwrap_or_else(PhoneOutcome::from)
    }

    /// The screen of `app`'s `view` on her phone, as someone looking around
    /// it sees it: read as her phone is, and changing nothing of hers.
    pub async fn phone_screen(&self, character: &str, app: &str, view: &str) -> ScreenOutcome {
        let world = Arc::clone(self.world());
        let daemon = self.downgrade();
        let (character, app, view) = (character.to_owned(), app.to_owned(), view.to_owned());

        blocking(move || {
            HerPhone::of(&world, daemon, &character).and_then(|her| {
                her.with(|phone, files| {
                    let now = Now::system(her.calendar);

                    looked(phone.look(files, &her.chats, &app, &view, &now))
                })
            })
        })
        .await
        .unwrap_or_else(ScreenOutcome::from)
    }

    /// The phone of `character`, read on the blocking pool as
    /// [`HerPhone::of`] reads it.
    pub(crate) async fn her_phone(&self, character: &str) -> Result<HerPhone, Unread> {
        let world = Arc::clone(self.world());
        let daemon = self.downgrade();
        let character = character.to_owned();

        blocking(move || HerPhone::of(&world, daemon, &character)).await
    }

    /// What rings on the phone of `character` as her actor last published
    /// it: nothing while she has none.
    fn ringing(&self, character: &str) -> Vec<PhoneRing> {
        Identifier::new(character)
            .ok()
            .and_then(|id| self.handle(&id))
            .map(|handle| handle.health().ringing)
            .unwrap_or_default()
    }
}

impl HerPhone {
    /// The phone of `character` in `world`, her data made if she has none
    /// yet, whose apps that carry her messages `daemon` says, in the
    /// calendar of the world her settings say she lives in. The daemon must
    /// know her, and her settings switch her phone on; settings that cannot
    /// be read do not take it from her, since her start says what is wrong
    /// with them, and give it the person's calendar.
    pub(crate) fn of(world: &World, daemon: WeakDaemon, character: &str) -> Result<Self, Unread> {
        let discovery = discover(world.home.root());
        let definition = discovery
            .find(character)
            .map_err(|error| Unread::UnknownCharacter(error_sentence(&error)))?;
        let settings = settings_now(world, definition);
        let plugin = world
            .plugins
            .iter()
            .map(|plugin| plugin.manifest().id())
            .find(|id| id.as_str() == PHONE_PLUGIN)
            .filter(|_| runs(settings.as_ref(), PHONE_PLUGIN))
            .ok_or_else(|| {
                Unread::NoPhone(format!(
                    "{} has no phone: her settings switch it off.",
                    definition.profile.display_name
                ))
            })?;
        let phone = Phone::bundled().map_err(|error| Unread::Failed(unread(error)))?;
        let data = CharacterData::ensure(&world.home, &definition.profile.id)
            .map_err(|error| Unread::Failed(unread(&error)))?;
        let calendar = calendar_of(world, settings.as_ref()).map_err(Unread::Failed)?;

        Ok(Self {
            id: definition.profile.id.clone(),
            phone,
            store: data.file_store(plugin),
            chats: HerChats::new(daemon, definition.profile.id.clone()),
            calendar,
        })
    }

    /// What `work` makes of her phone under a lease of its store, on the
    /// calling thread, which waits on the disk.
    pub(crate) fn with<T>(
        &self,
        work: impl FnOnce(&Phone, &mut dyn LeasedFiles) -> Result<T, Unread>,
    ) -> Result<T, Unread> {
        let mut files =
            lease(self.store.as_ref()).map_err(|error| Unread::Failed(unread(&error)))?;

        work(self.phone, files.as_mut())
    }

    /// What is on her phone, read under a lease of its store, on the
    /// calling thread.
    pub(crate) fn apps(&self) -> Result<OnPhone, StoreError> {
        self.phone
            .apps(lease(self.store.as_ref())?.as_ref(), &self.chats)
    }
}

impl HerChats {
    /// The chat between the character `id` and the person, as `daemon`
    /// says it.
    pub(crate) fn new(daemon: WeakDaemon, id: Identifier) -> Self {
        Self { daemon, id }
    }

    fn read_chat<T>(&self, read: impl FnOnce(&Conversation, &ChatState) -> T) -> Option<T> {
        self.daemon.upgrade()?.in_direct_chat(&self.id, read)
    }
}

impl Chats for HerChats {
    fn apps(&self) -> AppNames {
        self.daemon.apps_of(&self.id)
    }

    fn newest(&self, app: &str, count: usize) -> Vec<HistoryMessage> {
        self.read_chat(|chat, state| {
            history::newest(chat, state, |message| message.app == app, count)
        })
        .unwrap_or_default()
    }

    fn read(&self) -> Option<(MessageId, Timestamp)> {
        self.read_chat(newest_read).flatten()
    }
}

/// A store of hers under its lease, her phone's or her world's files,
/// waited for as long as a call of her tools holds one at most.
pub(crate) fn lease(store: &dyn FileStoreBackend) -> Result<Box<dyn LeasedFiles + '_>, StoreError> {
    store.lease(Instant::now() + LEASE)
}

/// Her phone as `files` keep it at `now`, with the apps `chats` says carry
/// her messages, `ringing` what rings on it and `linked` what of the
/// person's it is linked to.
fn shown(
    phone: &Phone,
    files: &dyn LeasedFiles,
    chats: &dyn Chats,
    now: &Now,
    ringing: Vec<PhoneRing>,
    linked: &Linked,
) -> Result<PhoneOutcome, Unread> {
    let on_phone = phone
        .apps(files, chats)
        .map_err(|error| Unread::Failed(unread(&error)))?;
    let state = phone
        .state(files, chats)
        .map_err(|error| Unread::Failed(unread(&error)))?;
    let front = match state.front {
        None => None,
        Some(front) => {
            let (screen, message) =
                match phone.look(files, chats, front.app.as_str(), front.view.as_str(), now) {
                    Ok(screen) => (Some(screen), None),
                    Err(PhoneError::Store(error)) => return Err(Unread::Failed(unread(&error))),
                    Err(failure) => (None, Some(sentence(&failure.to_string()))),
                };

            Some(Box::new(PhoneFront {
                app_id: front.app,
                view_id: front.view,
                screen,
                message,
            }))
        }
    };

    Ok(PhoneOutcome::Ok {
        apps: on_phone
            .apps
            .iter()
            .map(|app| drawn(app, &on_phone, linked))
            .collect(),
        front,
        did: state.did.map(|did| PhoneDid {
            app_id: did.app,
            words: did.words,
            at: did.at,
        }),
        read: chats
            .read()
            .map(|(message_id, at)| PhoneRead { message_id, at }),
        ringing,
    })
}

/// The newest message of hers in `chat` the person read, as its log
/// `state` says, and when they read it.
fn newest_read(chat: &Conversation, state: &ChatState) -> Option<(MessageId, Timestamp)> {
    let person = Member::local_user();
    let mark = state.read_mark(&person)?;
    let hers = state
        .messages()
        .iter()
        .rev()
        .find(|message| message.n <= mark && message.from != person)?;

    Some((
        MessageId::new(chat.id().clone(), hers.n),
        state.read_at(&person, hers.n)?.clone(),
    ))
}

/// What came of a look at a view: its screen, or the phone's refusal of
/// it in its own sentence.
fn looked(looked: Result<Screen, PhoneError>) -> Result<ScreenOutcome, Unread> {
    let refusal = match looked {
        Ok(screen) => return Ok(ScreenOutcome::Ok { screen }),
        Err(PhoneError::Store(error)) => return Err(Unread::Failed(unread(&error))),
        Err(refusal) => refusal,
    };
    let reason = match refusal {
        PhoneError::NoApp(_) => ScreenRefusal::UnknownApp,
        PhoneError::NoView { .. } => ScreenRefusal::UnknownView,
        _ => ScreenRefusal::AppFailed,
    };

    Ok(ScreenOutcome::Refused {
        reason,
        message: sentence(&refusal.to_string()),
    })
}

/// `app`, on her phone as `on_phone` has it, as her window draws it and
/// her settings show it, `linked` what of the person's her phone is linked
/// to: whether she and the person write to each other in it, the account
/// it uses by a key, with whether the person gave her phone that key, or,
/// for an app that asks a model, the connections of theirs it can sign in
/// with now and how it is signed in.
pub(crate) fn drawn(app: &Listed, on_phone: &OnPhone, linked: &Linked) -> PhoneApp {
    PhoneApp {
        id: app.id.clone(),
        name: app.name.clone(),
        summary: app.summary.clone(),
        version: app.version.clone(),
        source: match app.source {
            None => AppSource::BuiltIn,
            Some(Source::Catalog) => AppSource::Catalog,
            Some(Source::File) => AppSource::File,
        },
        messaging: app.messaging,
        icon: app.icon.clone(),
        tint: app.tint.clone(),
        wakes: app.asks.wakes(),
        may_wake: on_phone.may_wake(app),
        it_may: it_may(&app.asks),
        account: app
            .asks
            .account()
            .filter(|account| matches!(account.kind(), AccountKind::Key { .. }))
            .map(|account| AppAccount {
                id: account_id(account),
                name: account.name().to_owned(),
                has_key: linked.has_key(account),
            }),
        sign_in: app.asks.connection().map(|connection| AppSignIn {
            connections: linked.connections(connection),
            signed_in: on_phone
                .signed_in(app)
                .and_then(|signed_in| linked.signed_in(connection, signed_in)),
        }),
        views: app
            .views
            .iter()
            .map(|view| AppView {
                id: view.id().clone(),
                title: view.title().to_owned(),
                icon: view.icon().to_owned(),
            })
            .collect(),
        opens_on: app.opens_on.clone(),
    }
}

/// The accounts of a key her phone knows, as health says them: each with
/// whether the person gave her phone its key, which the home's settings
/// alone hold for every character's phone, and where a key comes from. It
/// waits on the disk.
pub(crate) fn accounts(world: &World) -> Vec<PersonAccount> {
    let linked = Linked::now(world);

    Account::all()
        .iter()
        .filter_map(|account| match account.kind() {
            AccountKind::Key { key_from, .. } => Some(PersonAccount {
                id: account_id(account),
                name: account.name().to_owned(),
                has_key: linked.has_key(account),
                key_from: (*key_from).to_owned(),
            }),
            AccountKind::Connection => None,
        })
        .collect()
}

/// The id of `account`, one of the phone's own, as a client is told it.
fn account_id(account: &Account) -> Identifier {
    Identifier::new(account.id()).expect("the phone's accounts have ids")
}

/// Why her phone could not be read, in a sentence: `error` and its causes.
pub(crate) fn unread(error: &dyn std::error::Error) -> String {
    sentence(&format!(
        "her phone could not be read: {}",
        error_chain(error)
    ))
}

impl From<Unread> for PhoneOutcome {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::UnknownCharacter(message) => Self::Refused {
                reason: PhoneRefusal::UnknownCharacter,
                message,
            },
            Unread::NoPhone(message) => Self::Refused {
                reason: PhoneRefusal::NoPhone,
                message,
            },
            Unread::Failed(message) => Self::Failed { message },
        }
    }
}

impl From<Unread> for ScreenOutcome {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::UnknownCharacter(message) => Self::Refused {
                reason: ScreenRefusal::UnknownCharacter,
                message,
            },
            Unread::NoPhone(message) => Self::Refused {
                reason: ScreenRefusal::NoPhone,
                message,
            },
            Unread::Failed(message) => Self::Failed { message },
        }
    }
}
