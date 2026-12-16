#![forbid(unsafe_code)]

mod access;
mod capability;
mod config;
mod context;
mod evidence;
mod label;
mod manifest;
mod output;
mod plugin;
mod role_model;
mod schema;
mod tool;
mod vocabulary;

pub use access::{AccessMap, AccessMapError};
pub use capability::{
    CharacterStorage, DatabaseError, DatabaseKind, DatabaseOpener, FileStore, FileStoreBackend,
    HistoryCursor, HistoryMessage, LeasedFiles, LeasedStore, MessageBatch, OpenedDatabase,
    PluginDatabase, ReadMessages, SessionHistory, SessionHistoryError, SessionHistoryFeed,
    SessionListing, SessionSummary, StoreAccess, StoreError, TEXT_FILE_KIB, WriteHold,
};
#[cfg(any(test, feature = "fake"))]
pub use capability::{MemoryFiles, MemoryStore};
pub use config::{ConfigField, ConfigSection, ResolvedConfig, text};
pub use context::{HookContext, TurnIdentity, TurnText};
pub use evidence::{Evidence, EvidenceError, EvidenceNote};
pub use label::{ParseRedactionLabelError, RedactionLabel};
pub use manifest::{Activation, FailureBehavior, Manifest, ManifestError, RuntimePolicy};
pub use output::{
    BeforeRoleModelCallOutput, CommittedTurn, ContextItem, ContextItemError, CuratedSection,
    CuratedSectionError, HookReport, HookStatus, PluginContextItem, PluginCuratedSection,
    SourceReference, SourceReferenceError, contains_forbidden_control_character, within_limits,
};
pub use p02_wire::{AccessLevel, AccessName, RoleModelProvider};
pub use plugin::{
    FactoryInput, Hook, PluginError, PluginFactory, Registration, RegistrationError, RuntimePlugin,
    SetupCheck,
};
pub use role_model::{
    ANSWER_LATER, BlankContextTextError, CharacterDecision, ChatCompletionTool, ChatFunctionCall,
    ChatMessage, ChatToolCall, ChatToolFunction, ConversationToolCall, ConversationTurn,
    DecisionContext, DecisionRejection, DecisionRejectionReason, DecisionResult,
    DuplicateToolError, Invocation, ModelOutput, ModelToolCall, ModelToolDefinition, Occasion,
    PLUGIN_LIST_TOOL, ParseModelToolCallError, PluginToolDefinition, PluginToolDefinitions,
    ProviderAnswer, ProviderFailure, Rang, RoleModelAdapter, RuntimeNote, SEND_MESSAGE,
    TextCompletion, TextCompletionRequest, TokenUsage, ToolCallResult, ToolRound, WrittenCall,
    scrub_reasoning_blocks,
};
pub use schema::{InputContractError, ToolInputContract, ToolInputRejection};
pub use tool::{
    Confirmation, ParseToolCallIdError, PreparedEffect, ProvidedTool, ToolCall, ToolCallId,
    ToolCallOutcome, ToolDefinitionError, ToolPreparation,
};
pub use vocabulary::{
    BEFORE_ROLE_MODEL_CALL_REJECTION, BeforeRoleModelCallFailure, CONTRACT_VERSION, ConfigScope,
    ContextItemKind, Declaration, EvidenceKind, EvidenceStatus, HOST_PLUGIN, HandleToolCallFailure,
    PluginKind, PolicyOutcome, SourceKind, ToolConcurrency,
};
