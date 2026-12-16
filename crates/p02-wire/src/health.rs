//! Health: the daemon's whole state in one read, each installed character
//! as it reports her, and what an explicit start of one came to.

use p02_core::{LanguageTag, SpeakerName, Timestamp};
use p02_shared::{Identifier, vocabulary};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::bots::ConnectorBot;
use crate::chatgpt::ChatgptSignIn;
use crate::diagnostic::Diagnostic;
use crate::protocol::ProtocolVersion;

/// The daemon's whole state in one read.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GatewayHealth")]
#[schemars(rename = "GatewayHealth")]
pub struct Health {
    pub protocol_version: ProtocolVersion,
    pub home_root: String,
    /// You until they choose one.
    pub user_display_name: SpeakerName,
    /// What the home's settings document says of itself.
    pub config: ConfigHealth,
    /// The packages discovery could not publish, which the roster lacks.
    pub packages: PackagesHealth,
    pub characters: Vec<CharacterSummary>,
    pub connectors: Vec<ConnectorPresence>,
    /// The person's accounts her phone knows, which the home's settings
    /// hold the keys of.
    pub accounts: Vec<PersonAccount>,
    /// The home's sign-in to a ChatGPT plan.
    pub chatgpt: ChatgptSignIn,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct ConfigHealth {
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct PackagesHealth {
    pub diagnostics: Vec<PackageReport>,
}

/// A package discovery could not publish, and why, where.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct PackageReport {
    pub message: String,
    pub path: String,
}

/// Whether a process of a built-in connector is on the event stream now,
/// and the bots it last said it runs, none while it is not.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct ConnectorPresence {
    pub id: Identifier,
    pub connected: bool,
    pub bots: Vec<ConnectorBot>,
}

/// An account of the person's at a service her apps may use: the id her
/// phone knows it by, its name, whether the person gave her phone its key,
/// and where a key comes from, in a sentence.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PersonAccount {
    pub id: Identifier,
    pub name: String,
    pub has_key: bool,
    pub key_from: String,
}

/// One installed character, as health reports her.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
pub struct CharacterSummary {
    pub id: Identifier,
    pub display_name: SpeakerName,
    /// When she has a portrait, a text that changes when her package's
    /// version does, which the page keeps her picture by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
    /// The language her settings say she speaks. A translator stands
    /// between her and the person unless the person chose to read that
    /// language too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<LanguageTag>,
    pub enabled: bool,
    /// Whether she comes with the app: she can be switched off, never
    /// removed.
    pub built_in: bool,
    pub state: RosterState,
    /// Why she failed, what she needs for a model, or what her start
    /// warned of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
    /// The latest background failure, kept until a newer one, until she
    /// starts again after a stop, or until the daemon stops.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maintenance: Option<MaintenanceFailure>,
}

/// Where an installed character stands as health reports her: her
/// runtime's state, or `not_started` until the daemon built it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum RosterState {
    NotStarted,
    Starting,
    Ready,
    NeedsModel,
    Stopping,
    Stopped,
    Failed,
}

impl From<Option<CharacterState>> for RosterState {
    fn from(state: Option<CharacterState>) -> Self {
        match state {
            None => Self::NotStarted,
            Some(CharacterState::Starting) => Self::Starting,
            Some(CharacterState::Ready) => Self::Ready,
            Some(CharacterState::NeedsModel) => Self::NeedsModel,
            Some(CharacterState::Stopping) => Self::Stopping,
            Some(CharacterState::Stopped) => Self::Stopped,
            Some(CharacterState::Failed) => Self::Failed,
        }
    }
}

vocabulary! {
    /// Where a character's runtime stands.
    #[ts(rename = "CharacterRuntimeState")]
    #[schemars(rename = "CharacterRuntimeState")]
    CharacterState {
        Starting = "starting",
        Ready = "ready",
        /// Her settings give her no AI model she can use: she is built
        /// without one, and the lines sent to her wait until they do.
        NeedsModel = "needs_model",
        Stopping = "stopping",
        Stopped = "stopped",
        Failed = "failed",
    }
}

/// A background failure the conversation never sees: the plugins' work
/// after a turn's commit, a segment rotation that failed, which the next
/// turn plans again, what closing a segment left undone, or what opening
/// her thread skipped because it could not be read.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub struct MaintenanceFailure {
    pub at: Timestamp,
    pub message: String,
}

/// What an explicit start came to: `settled` says it ran, and the summary's
/// state says how it ended.
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum StartOutcome {
    Settled {
        character: CharacterSummary,
    },
    Refused {
        reason: StartRefusal,
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum StartRefusal {
    UnknownCharacter,
    GatewayStopped,
}
