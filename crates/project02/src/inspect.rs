//! The inspect command: a home's settings as they stand and its sign-in to
//! a ChatGPT plan, and beside them, when asked, a character's sessions,
//! the home's chats or one chat and its log, printed as one JSON document;
//! or one session's records as stored, one JSON object per line.
//! Everything is read through the store's own readers, and nothing is
//! written, ever: a folder that holds no store reports an empty one.

use std::process::ExitCode;

use p02_app::{kept_sign_in, package_report};
use p02_characters::{CharacterDefinition, Discovery, discover, discover_worlds};
use p02_config::{ConfigReport, Resolution, Sections};
use p02_core::{Conversation, ConversationId, SessionId, select_character};
use p02_shared::{Identifier, error_chain, error_sentence};
use p02_store::{CharacterData, ChatState, Home, LogRecord, SessionEntry, StorageError};
use p02_wire::ChatgptSignIn;
use serde::Serialize;

use crate::flags::{InspectFlags, Report};
use crate::{Console, home_of, package_problem};

/// Prints the report the flags ask for, or says why there is none.
pub(crate) fn run(flags: InspectFlags, console: &mut Console) -> ExitCode {
    match inspected(flags, console) {
        Ok(report) => {
            if !report.is_empty() {
                console.say(&report);
            }

            ExitCode::SUCCESS
        }
        Err(refusal) => console.failed(&refusal),
    }
}

/// What a report holds: the settings and the home's sign-in to a ChatGPT
/// plan, who it is for and on which plan and never a token, and beside
/// them what was asked for.
#[derive(Serialize)]
struct Inspection {
    #[serde(flatten)]
    settings: ConfigReport,
    chatgpt: ChatgptSignIn,
    #[serde(flatten)]
    asked: Asked,
}

/// The listing asked for beside the settings, under the keys it has.
#[derive(Serialize)]
#[serde(untagged)]
enum Asked {
    Settings {},
    Sessions {
        sessions: Vec<SessionEntry>,
    },
    Conversations {
        conversations: Vec<Conversation>,
    },
    Conversation {
        conversation: Conversation,
        /// Its messages, its members' reads and their notifications, as its
        /// log folds.
        log: ChatState,
    },
}

/// The report as its text, or the sentence that says why there is none. A
/// package discovery could not publish is warned of on the way, and the
/// report is of the healthy ones.
fn inspected(flags: InspectFlags, console: &mut Console) -> Result<String, String> {
    let home = home_of(flags.store).map_err(|error| error_sentence(&error))?;

    // Every way into a home asks this first, before anything in it is read.
    home.check().map_err(|error| error_sentence(&error))?;

    let manifests = p02_plugins::list::plugins().map_err(|error| error_sentence(error))?;
    let sections = Sections::new(
        manifests
            .iter()
            .map(|(manifest, check, _)| (manifest.clone(), *check)),
    );

    // Every character reads the home's document, so one that does not load
    // is said as itself, not as what it makes of each of them.
    Resolution::home(&home, &sections).map_err(|error| error.sentence())?;

    let discovery = discover(home.root());

    for diagnostic in discovery
        .diagnostics
        .iter()
        .chain(&discover_worlds(home.root()).diagnostics)
    {
        console.warn(&format!(
            "Warning: {}",
            package_problem(&package_report(diagnostic))
        ));
    }

    let character = chosen(flags.character.as_ref(), &discovery, &home, &sections)?;
    let data = || {
        CharacterData::open(&home, &character.profile.id).map_err(|error| error_sentence(&error))
    };
    let asked = match flags.report {
        Report::Session(session) => return records(data()?.as_ref(), &session, console),
        Report::Settings => Asked::Settings {},
        Report::Sessions => Asked::Sessions {
            sessions: sessions(data()?.as_ref(), console)?,
        },
        Report::Conversations => Asked::Conversations {
            conversations: chats(&home, console)?,
        },
        Report::Conversation(conversation) => Asked::Conversation {
            conversation: home
                .chat(&conversation)
                .map_err(|error| error_sentence(&error))?,
            log: chat_log(&home, &conversation, console)?,
        },
    };
    let settings = Resolution::character(&home, &sections, character)
        .map_err(|error| error.sentence())?
        .report(&home);

    serde_json::to_string_pretty(&Inspection {
        settings,
        chatgpt: kept_sign_in(&home),
        asked,
    })
    .map_err(|error| error_sentence(&error))
}

/// The records of her session `session` as her turn log stores them, one
/// JSON object per line, what the read skipped warned of.
fn records(
    data: Option<&CharacterData>,
    session: &SessionId,
    console: &mut Console,
) -> Result<String, String> {
    let replay = data
        .ok_or_else(|| StorageError::SessionNotFound(session.clone()))
        .and_then(|data| data.session_log(session).read())
        .map_err(|error| error_sentence(&error))?;

    if !replay.skipped_lines().is_empty() {
        console.warn(&format!(
            "Warning: Skipped {} of session \"{session}\", which could not be read.",
            replay.skipped_lines()
        ));
    }

    Ok(replay
        .records()
        .iter()
        .map(LogRecord::to_line)
        .collect::<Vec<_>>()
        .join("\n"))
}

fn chats(home: &Home, console: &mut Console) -> Result<Vec<Conversation>, String> {
    let catalog = home.chats().map_err(|error| error_sentence(&error))?;

    for left in &catalog.left_out {
        console.warn(&format!(
            "Warning: Left out chat \"{}\", which cannot be used: {}.",
            left.directory,
            error_chain(&left.error)
        ));
    }

    Ok(catalog.chats)
}

/// The log of chat `id` as it folds, what the read skipped warned of.
fn chat_log(home: &Home, id: &ConversationId, console: &mut Console) -> Result<ChatState, String> {
    let log = home.chat_log(id).map_err(|error| error_sentence(&error))?;

    if !log.skipped_lines().is_empty() {
        console.warn(&format!(
            "Warning: Skipped {} of chat \"{id}\", which could not be read.",
            log.skipped_lines()
        ));
    }

    Ok(log)
}

/// Her sessions, as her catalog lists them, what it skipped warned of; none
/// while she has no data.
fn sessions(
    data: Option<&CharacterData>,
    console: &mut Console,
) -> Result<Vec<SessionEntry>, String> {
    let Some(data) = data else {
        return Ok(Vec::new());
    };
    let catalog = data.sessions().map_err(|error| error_sentence(&error))?;

    if !catalog.skipped_lines.is_empty() {
        console.warn(&format!(
            "Warning: Skipped {} of the sessions catalog of \"{}\", which could not be read.",
            catalog.skipped_lines,
            data.character()
        ));
    }

    Ok(catalog.sessions)
}

/// The character the report is of: the one named, whether or not she is
/// switched on, or else the one character the settings switch on. Settings
/// that cannot be read leave her counted on, as the daemon counts her, so
/// their damage is reported rather than hiding her.
fn chosen<'d>(
    named: Option<&Identifier>,
    discovery: &'d Discovery,
    home: &Home,
    sections: &Sections,
) -> Result<&'d CharacterDefinition, String> {
    let id = match named {
        Some(id) => id.clone(),
        None => select_character(
            discovery
                .characters
                .iter()
                .filter(|character| {
                    Resolution::character(home, sections, character)
                        .ok()
                        .is_none_or(|resolution| resolution.settings().host().enabled)
                })
                .map(|character| character.profile.id.clone()),
        )
        .map_err(|error| format!("{} Name one with --character <id>.", error_sentence(&error)))?,
    };

    discovery
        .find(id.as_str())
        .map_err(|error| error_sentence(&error))
}
