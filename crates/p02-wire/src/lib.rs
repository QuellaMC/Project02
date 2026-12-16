#![forbid(unsafe_code)]

mod apps;
mod bots;
mod chatgpt;
mod config;
mod confirmation;
mod conversation;
mod diagnostic;
mod event;
mod health;
mod needs;
mod packages;
mod pairing;
mod phone;
mod protocol;
mod refusal;
mod text;
mod world;

pub use apps::{
    AppInstallOutcome, AppInstallRefusal, AppPreviewOutcome, AppRemoveOutcome, AppRemoveRefusal,
    AppSignInBody, AppSignInOutcome, AppSignInRefusal, AppWakeBody, AppWakeOutcome, AppWakeRefusal,
    StoreApp, StoreAppStatus, StoreOutcome,
};
pub use bots::{
    BotState, ConnectorBot, ConnectorBotsBody, ConnectorBotsOutcome, ConnectorBotsRefusal,
};
pub use chatgpt::{ChatgptOutcome, ChatgptSignIn};
pub use config::{
    AccessLevel, AccessName, ActivationStatus, Authored, ChangeOutcome, ChangeRefusal,
    CharacterConnectorEntry, ConfigChange, ConfigTarget, ConfigValueType, ConfigView,
    ConnectorConfigView, ConnectorEntry, ConnectorRefusal, EffectiveView, FieldView, LayoutCard,
    LayoutRow, LayoutWhen, ModelService, Namespace, Operation, Placement, PlanAccount, PluginPage,
    RoleModelProvider, SectionActivation, SectionView, Setup, Source, ValueSource, ViewRefusal,
};
pub use confirmation::{
    Answer, AnswerBody, CancelReason, ConfirmationAnswer, ConfirmationId, ConfirmationQuestion,
    PendingConfirmation, Settlement, TurnStamp,
};
pub use conversation::{
    ChatMessage, ChatSummary, GatewayMessage, HistoryOutcome, HistoryRefusal, NotificationsBody,
    NotificationsOutcome, NotificationsRefusal, OpenConversationBody, OpenOutcome, OpenRefusal,
    ReadBody, ReadOutcome, ReadRefusal, StorageFailure, SubmitOutcome, TurnRefusal,
};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use event::{Event, Ready, RunningTurn, ToolCallStatus, TurnProgress, TurnStatus};
pub use health::{
    CharacterState, CharacterSummary, ConfigHealth, ConnectorPresence, Health, MaintenanceFailure,
    PackageReport, PackagesHealth, PersonAccount, RosterState, StartOutcome, StartRefusal,
};
pub use needs::{
    Need, NeedSpeed, NeedStep, NeedsOutcome, NeedsRefusal, NeedsView, SetNeedSpeedBody,
    SwitchNeedsBody,
};
pub use packages::{
    AddCharacterOutcome, AddCharacterRefusal, CharacterFeature, CharacterInstalled,
    CharacterPreviewOutcome, CharacterPreviewRefusal, PlacePreview, PluginPreview, Portrait,
    PortraitOutcome, PortraitRefusal, RemoveCharacterOutcome, RemoveCharacterRefusal, WorldPreview,
    WorldStanding,
};
pub use pairing::{
    PairingAnswer, PairingDecision, PairingOutcome, PairingRefusal, PairingRequest,
    PairingRequestBody, PairingSubject, PairingSubjectBody,
};
pub use phone::{
    AppAccount, AppConnection, AppModel, AppSignIn, AppSignedIn, AppSource, AppView, BubbleFrom,
    LiveReading, PhoneApp, PhoneDid, PhoneFront, PhoneOutcome, PhoneRead, PhoneRefusal, PhoneRing,
    Screen, ScreenCell, ScreenItem, ScreenOutcome, ScreenRange, ScreenRefusal, ScreenRow,
    ScreenTile, ScreenTime,
};
pub use protocol::{PROTOCOL_VERSION, ProtocolVersion};
pub use refusal::{ErrorBody, Refusal};
pub use text::{BotUsername, ParseBotUsernameError, ParseShortError, ParseTextError, Short, Text};
pub use world::{
    LeaveThingBody, LeaveThingOutcome, LeaveThingRefusal, PluginAddOutcome, PluginAddRefusal,
    PluginPreviewOutcome, PluginRemoveOutcome, PluginRemoveRefusal, PluginWakeBody,
    PluginWakeOutcome, PluginWakeRefusal, RemovePlaceOutcome, RemovePlaceRefusal,
    RemoveThingOutcome, RemoveThingRefusal, WorldCharacter, WorldDeed, WorldDoing, WorldEnough,
    WorldEntry, WorldHand, WorldKind, WorldNamed, WorldOutcome, WorldPassage, WorldPlace,
    WorldPlugin, WorldRefusal, WorldThing, WorldView, WorldWords,
};
