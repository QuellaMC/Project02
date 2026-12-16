//! What the tests build a turn log from: a canonical temporary home, Mira
//! as her bundled package defines her, a model and a plugin whose answers
//! and hooks are scripted, her chat with Sam as a count of its messages,
//! and an ear for what a turn says.

use std::collections::VecDeque;
use std::fmt;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use async_trait::async_trait;
use p02_characters::discover;
use p02_contracts::{
    BeforeRoleModelCallOutput, ChatMessage, HookContext, Invocation, Manifest, ModelOutput,
    PluginError, ProvidedTool, ProviderAnswer, ProviderFailure, RoleModelAdapter, RuntimePlugin,
    TextCompletionRequest, ToolCall, ToolCallOutcome, ToolInputContract, WrittenCall,
};
use p02_core::{
    AppNames, Calendar, ClientStamp, ConversationId, Member, MessageId, SessionId, SpeakerName,
    Timestamp, VisibleMessage, VisibleText,
};
use p02_phone::{Account, Chats};
use p02_plugins::{
    AppCatalog, AppInternet, ConfigControl, ConfirmationDecision, ConfirmationRequest, Confirmer,
    Connections, FieldChange, FieldChangeOutcome, PluginHost, PluginSettings, ReadConfigError,
    Unanswered,
};
use p02_runtime::{Character, Delivery, Mind, Posted, Progress, Taken, TurnLog};
use p02_shared::{BaseUrl, DanglingLinks, Identifier, canonical_path};
use p02_store::{CharacterData, Home, LogRecord, RecordKind};
use p02_wire::{ActivationStatus, AppConnection, HistoryMessage};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

/// A window the tests' turns never outgrow.
pub(crate) const ROOMY: NonZeroU64 = NonZeroU64::new(100_000).unwrap();

pub(crate) fn id(text: &str) -> Identifier {
    Identifier::new(text).unwrap()
}

pub(crate) fn stamp(text: &str) -> ClientStamp {
    ClientStamp::new(text).unwrap()
}

/// Mira as her bundled package defines her.
pub(crate) fn mira() -> Character {
    let empty = TempDir::new().unwrap();
    let definition = discover(empty.path())
        .characters
        .into_iter()
        .find(|character| character.profile.id.as_str() == "mira")
        .unwrap();

    Character {
        profile: definition.profile,
        persona: definition.persona,
    }
}

/// A model answer that says `replies`, in order.
pub(crate) fn reply(replies: &[&str]) -> ModelOutput {
    ModelOutput {
        tool_calls: replies
            .iter()
            .map(|text| written("send_message", json!({"text": text})))
            .collect(),
        text: None,
    }
}

pub(crate) fn written(tool: &str, input: Value) -> WrittenCall {
    WrittenCall {
        name: tool.to_owned(),
        input,
    }
}

/// A home of the test's own, spelled canonically as the daemon spells its
/// home; the directory goes with it.
pub(crate) struct World {
    _directory: TempDir,
    pub(crate) home: Home,
}

impl World {
    pub(crate) fn new() -> Self {
        let directory = TempDir::new().unwrap();
        let home = Home::new(canonical_path(directory.path(), DanglingLinks::Keep).unwrap());

        Self {
            _directory: directory,
            home,
        }
    }

    /// Mira's turn log, opened as the character's actor opens it.
    pub(crate) fn open(&self) -> TurnLog {
        TurnLog::open(&self.home, mira()).unwrap()
    }

    pub(crate) fn data(&self) -> CharacterData {
        CharacterData::open(&self.home, &id("mira"))
            .unwrap()
            .unwrap()
    }

    /// A host of `plugins` over Mira's storage, with nobody to ask and no
    /// settings.
    pub(crate) fn host(&self, plugins: &[Arc<Toy>]) -> PluginHost {
        plugins
            .iter()
            .fold(
                PluginHost::builder(
                    Arc::new(self.data()),
                    Arc::new(Nobody),
                    Arc::new(NoSettings),
                    // An App Store and an internet nothing serves: no test of
                    // these reaches either.
                    Arc::new(AppCatalog::new(
                        BaseUrl::parse("http://127.0.0.1:9").unwrap(),
                    )),
                    Arc::new(AppInternet::new(Some(
                        BaseUrl::parse("http://127.0.0.1:9").unwrap(),
                    ))),
                    Arc::new(Unconnected),
                    Arc::new(Quiet),
                ),
                |builder, toy| {
                    let plugin: Arc<dyn RuntimePlugin> = Arc::clone(toy) as _;

                    builder.plugin(toy.manifest(), Map::new(), move |_| Ok(Arc::clone(&plugin)))
                },
            )
            .activate()
            .unwrap()
    }

    /// The records of session `segment` of Mira's turn log, read as every
    /// reader of the log reads them, which skips none of what the runtime
    /// wrote.
    pub(crate) fn records(&self, segment: u64) -> Vec<LogRecord> {
        let replay = self.data().session_log(&session(segment)).read().unwrap();

        assert!(
            replay.skipped_lines().is_empty(),
            "{}",
            replay.skipped_lines()
        );
        replay.records().to_vec()
    }

    pub(crate) fn kinds(&self, segment: u64) -> Vec<RecordKind> {
        self.records(segment).iter().map(LogRecord::kind).collect()
    }

    /// Where session `segment` of Mira's turn log keeps its log.
    pub(crate) fn log(&self, segment: u64) -> PathBuf {
        self.data()
            .root()
            .join("turn-log")
            .join(session(segment).to_string())
            .join("raw-events.jsonl")
    }
}

/// Session `segment` of Mira's turn log.
pub(crate) fn session(segment: u64) -> SessionId {
    SessionId::new(id("mira"), NonZeroU64::new(segment).unwrap())
}

/// The name the person goes by in the turn log's tests.
static SAM: LazyLock<SpeakerName> = LazyLock::new(|| SpeakerName::new("Sam").unwrap());

/// The apps Sam writes in, by the names the daemon gives them.
static APPS: LazyLock<AppNames> = LazyLock::new(|| AppNames::new([("telegram", "Telegram")]));

/// Her chat with Sam as the turn log's tests keep it: how many messages it
/// took, which numbers the next.
#[derive(Debug, Default)]
pub(crate) struct Board(Mutex<u64>);

impl Board {
    /// The chat's next message, `text`, from `from` under `name`, posted
    /// now.
    pub(crate) fn post(&self, from: Member, name: &str, text: &VisibleText) -> VisibleMessage {
        let mut count = self.0.lock().unwrap();

        *count += 1;
        VisibleMessage {
            id: MessageId::new(
                ConversationId::new("conv_1").unwrap(),
                NonZeroU64::new(*count).unwrap(),
            ),
            role: from.kind,
            speaker_id: from.id,
            speaker_name: SpeakerName::new(name).unwrap(),
            text: text.clone(),
            sent_at: Timestamp::now(),
        }
    }
}

/// What the turn log's tests answer a turn with: settings never change it,
/// her messages go in Messages alone, its turns never outgrow its window,
/// she lives in no world of her own, and her chat with Sam takes what she
/// reads and posts, untranslated.
pub(crate) struct Fixed<'c> {
    pub(crate) model: &'c Model,
    pub(crate) host: &'c PluginHost,
    pub(crate) board: &'c Board,
}

#[async_trait]
impl Mind for Fixed<'_> {
    fn person(&self) -> &SpeakerName {
        &SAM
    }

    fn apps(&self) -> &AppNames {
        &APPS
    }

    fn apps_now(&self) -> AppNames {
        AppNames::new([])
    }

    fn adapter(&self) -> &dyn RoleModelAdapter {
        self.model
    }

    fn host(&self) -> &PluginHost {
        self.host
    }

    fn context_window(&self) -> NonZeroU64 {
        ROOMY
    }

    fn calendar(&self) -> Calendar {
        Calendar::THEIRS
    }

    async fn read(&self, _message: &MessageId) -> Result<Timestamp, String> {
        Ok(Timestamp::now())
    }

    async fn post(&self, text: &VisibleText, _app: &str) -> Result<Posted, String> {
        Ok(Posted {
            message: self.board.post(Member::character(id("mira")), "Mira", text),
            translation: None,
        })
    }

    async fn refresh(&mut self) -> Result<bool, String> {
        Ok(false)
    }
}

/// An open turn log with what answers it and what hears it.
pub(crate) struct Chat {
    pub(crate) world: World,
    /// None only while the turn log is closed to be opened again.
    pub(crate) log: Option<TurnLog>,
    pub(crate) model: Model,
    pub(crate) host: PluginHost,
    pub(crate) board: Board,
    pub(crate) heard: Heard,
}

impl Chat {
    /// A fresh turn log, its plugins `plugins`.
    pub(crate) fn new(plugins: &[Arc<Toy>]) -> Self {
        let world = World::new();
        let log = world.open();
        let host = world.host(plugins);

        Self {
            world,
            log: Some(log),
            model: Model::default(),
            host,
            board: Board::default(),
            heard: Heard::default(),
        }
    }

    /// Sam posts `line` from the web page as `client_message_id`, and she
    /// reads it in her turn.
    pub(crate) async fn say(&mut self, line: &str, client_message_id: &str) -> Delivery {
        self.say_hearing(line, client_message_id, |_| {}).await
    }

    /// Sam posts `line` as [`Chat::say`] has it, `hearing` each piece of
    /// what the turn says the moment it is said.
    pub(crate) async fn say_hearing(
        &mut self,
        line: &str,
        client_message_id: &str,
        hearing: impl Fn(&Progress) + Send + Sync,
    ) -> Delivery {
        let heard = &self.heard;
        let message = self.board.post(
            Member::local_user(),
            "Sam",
            &VisibleText::normalize(line).unwrap(),
        );

        self.log
            .as_mut()
            .unwrap()
            .take(
                Taken {
                    message,
                    written: None,
                    source: stamp("web"),
                    client_message_id: stamp(client_message_id),
                },
                &mut Fixed {
                    model: &self.model,
                    host: &self.host,
                    board: &self.board,
                },
                &|progress| {
                    hearing(&progress);
                    heard.push(progress);
                },
            )
            .await
    }

    /// Closes the turn log, saying what failed of its end, and opens it
    /// again, as a restarted character does.
    pub(crate) async fn reopen(&mut self) -> Option<String> {
        let closed = self.log.take().unwrap().close().await;

        self.log = Some(self.world.open());
        closed
    }

    pub(crate) fn kinds(&self, segment: u64) -> Vec<RecordKind> {
        self.world.kinds(segment)
    }

    pub(crate) fn records(&self, segment: u64) -> Vec<LogRecord> {
        self.world.records(segment)
    }

    pub(crate) fn log(&self, segment: u64) -> PathBuf {
        self.world.log(segment)
    }
}

/// One round of a scripted model: its answer, if it ever gives one.
pub(crate) struct Round {
    answer: Option<ProviderAnswer>,
}

impl Round {
    pub(crate) fn says(output: ModelOutput) -> Self {
        Self {
            answer: Some(ProviderAnswer::Answered {
                output,
                finish_reason: Some("stop".to_owned()),
                usage: None,
            }),
        }
    }

    /// A provider that gave nothing usable, as `details` says.
    pub(crate) fn fails(details: &str) -> Self {
        Self {
            answer: Some(ProviderAnswer::Failed(ProviderFailure {
                code: "http_error".to_owned(),
                message: details.to_owned(),
                status: Some(503),
            })),
        }
    }

    /// A provider that never answers.
    pub(crate) fn hangs() -> Self {
        Self { answer: None }
    }
}

/// A model that answers each round as scripted, and keeps the messages
/// each round was given. A round it has no answer for fails.
#[derive(Default)]
pub(crate) struct Model {
    rounds: Mutex<VecDeque<Round>>,
    pub(crate) asked: Mutex<Vec<Vec<ChatMessage>>>,
}

impl Model {
    pub(crate) fn script(&self, rounds: impl IntoIterator<Item = Round>) {
        self.rounds.lock().unwrap().extend(rounds);
    }
}

impl fmt::Debug for Model {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Model")
            .field("rounds", &self.rounds.lock().unwrap().len())
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl RoleModelAdapter for Model {
    async fn invoke(&self, invocation: &Invocation<'_>) -> ProviderAnswer {
        self.asked
            .lock()
            .unwrap()
            .push(invocation.messages().to_vec());

        let Some(round) = self.rounds.lock().unwrap().pop_front() else {
            return Round::fails("No round was scripted.").answer.unwrap();
        };
        let Some(answer) = round.answer else {
            return std::future::pending().await;
        };

        answer
    }
}

/// What a turn said, in the order it said it.
#[derive(Debug, Default)]
pub(crate) struct Heard(Mutex<Vec<Progress>>);

impl Heard {
    pub(crate) fn push(&self, progress: Progress) {
        self.0.lock().unwrap().push(progress);
    }

    /// Everything heard since the last take, in plain words.
    pub(crate) fn take(&self) -> Vec<String> {
        told(&std::mem::take(&mut *self.0.lock().unwrap()))
    }
}

/// What a turn said, each piece its kind and then what it names, a message
/// with its other form after it when it has one.
pub(crate) fn told(progress: &[Progress]) -> Vec<String> {
    let said = |kind: &str, message: &VisibleText, other: Option<&VisibleText>| match other {
        Some(other) => format!("{kind} {message} ({other})"),
        None => format!("{kind} {message}"),
    };

    progress
        .iter()
        .map(|progress| match progress {
            Progress::UserMessage {
                message, written, ..
            } => said("user_message", &message.text, written.as_ref()),
            Progress::VisibleReply {
                message,
                translation,
                ..
            } => said("visible_reply", &message.text, translation.as_ref()),
            Progress::RoundBegan => "round_began".to_owned(),
            Progress::RoundEnded => "round_ended".to_owned(),
            Progress::ToolCallsRequested { round, tool_names } => {
                let names: Vec<&str> = tool_names.iter().map(Identifier::as_str).collect();

                format!("tool_calls_requested {round} {}", names.join(" "))
            }
            Progress::ToolCallCompleted {
                round,
                tool_name,
                accepted,
                ..
            } => format!(
                "tool_call_completed {round} {tool_name} {}",
                if *accepted { "accepted" } else { "rejected" }
            ),
        })
        .collect()
}

type Hook<T> = Box<dyn Fn(&HookContext) -> Result<T, PluginError> + Send + Sync>;
type Handler = Box<dyn Fn(&ToolCall) -> ToolCallOutcome + Send + Sync>;

/// A plugin whose hooks are what a test scripts, each one it is given
/// declared.
pub(crate) struct Toy {
    id: &'static str,
    access: Value,
    tools: Vec<ProvidedTool>,
    before: Option<Hook<BeforeRoleModelCallOutput>>,
    tool: Option<Handler>,
}

impl Toy {
    pub(crate) fn new(id: &'static str) -> Self {
        Self {
            id,
            access: json!({}),
            tools: Vec::new(),
            before: None,
            tool: None,
        }
    }

    pub(crate) fn access(mut self, access: Value) -> Self {
        self.access = access;
        self
    }

    pub(crate) fn before(
        mut self,
        hook: impl Fn(&HookContext) -> Result<BeforeRoleModelCallOutput, PluginError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.before = Some(Box::new(hook));
        self
    }

    /// Offers tool `name`, taking any object, answered by `handler`.
    pub(crate) fn tool(
        mut self,
        name: &str,
        handler: impl Fn(&ToolCall) -> ToolCallOutcome + Send + Sync + 'static,
    ) -> Self {
        self.tools.push(
            ProvidedTool::new(
                id(name),
                "A toy tool.",
                ToolInputContract::new(json!({"type": "object"})).unwrap(),
            )
            .unwrap(),
        );
        self.tool = Some(Box::new(handler));
        self
    }

    fn manifest(&self) -> Manifest {
        let mut declared = Vec::new();

        if self.before.is_some() {
            declared.push("before_role_model_call");
        }

        if self.tool.is_some() {
            declared.extend(["tool_provider", "handle_tool_call"]);
        }

        Manifest::from_value(&json!({
            "id": self.id,
            "displayName": self.id,
            "version": "1.0.0",
            "kind": "context_provider",
            "description": "A toy plugin.",
            "contractVersion": "mvp-008.runtime_plugin.v2",
            "declaredPlugins": declared,
            "config": {"scope": "global_with_character_overrides", "fields": []},
            "runtimePolicy": {
                "timeoutMs": 10_000,
                "redactionLabels": [],
                "failureBehavior": {
                    "beforeRoleModelCall": "degrade",
                    "handleToolCall": "reject_tool_call",
                },
            },
            "activation": {"defaultEnabled": false, "reasons": ["test"]},
            "requestedAccess": self.access,
        }))
        .unwrap()
    }
}

impl fmt::Debug for Toy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Toy")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

fn unscripted<T>(hook: &str) -> Result<T, PluginError> {
    Err(PluginError::new(format!("{hook} was not scripted")))
}

#[async_trait]
impl RuntimePlugin for Toy {
    fn provided_tools(&self) -> &[ProvidedTool] {
        &self.tools
    }

    async fn before_role_model_call(
        &self,
        context: &HookContext,
    ) -> Result<BeforeRoleModelCallOutput, PluginError> {
        self.before
            .as_ref()
            .map_or_else(|| unscripted("beforeRoleModelCall"), |hook| hook(context))
    }

    async fn handle_tool_call(
        &self,
        call: &ToolCall,
        _context: &HookContext,
    ) -> Result<ToolCallOutcome, PluginError> {
        self.tool
            .as_ref()
            .map_or_else(|| unscripted("handleToolCall"), |handler| Ok(handler(call)))
    }
}

/// Nobody to ask: every question goes unanswered.
#[derive(Debug)]
struct Nobody;

#[async_trait]
impl Confirmer for Nobody {
    async fn confirm(&self, _request: ConfirmationRequest) -> ConfirmationDecision {
        ConfirmationDecision::Cancelled
    }
}

/// The person's connections, none connected: the turn log's tests run no
/// phone.
#[derive(Debug)]
struct Unconnected;

#[async_trait]
impl Connections for Unconnected {
    async fn connected(&self, _account: &'static Account) -> Vec<AppConnection> {
        Vec::new()
    }

    async fn ask(
        &self,
        _account: &'static Account,
        _connection: &str,
        _model: Option<&str>,
        _request: &TextCompletionRequest,
    ) -> Result<String, Unanswered> {
        unreachable!("the turn log's tests run no phone")
    }
}

/// Her chats as the turn log's tests have them: they run no phone.
#[derive(Debug)]
struct Quiet;

impl Chats for Quiet {
    fn apps(&self) -> AppNames {
        AppNames::new([])
    }

    fn newest(&self, _app: &str, _count: usize) -> Vec<HistoryMessage> {
        unreachable!("the turn log's tests run no phone")
    }

    fn read(&self) -> Option<(MessageId, Timestamp)> {
        unreachable!("the turn log's tests run no phone")
    }
}

/// Settings that never load, as no test of the turn log asks for them.
#[derive(Debug)]
struct NoSettings;

const NO_SETTINGS: &str = "the turn log's tests keep no settings";

impl ConfigControl for NoSettings {
    fn inspect(&self, _plugin: &Identifier) -> Result<PluginSettings, ReadConfigError> {
        Err(ReadConfigError {
            sentence: NO_SETTINGS.to_owned(),
        })
    }

    fn check(&self, _change: &FieldChange) -> Result<(), String> {
        Err(NO_SETTINGS.to_owned())
    }

    fn change(&self, _change: &FieldChange) -> FieldChangeOutcome {
        FieldChangeOutcome::Failed {
            message: NO_SETTINGS.to_owned(),
        }
    }

    fn activations(&self) -> Result<Vec<(Identifier, ActivationStatus)>, ReadConfigError> {
        Err(ReadConfigError {
            sentence: NO_SETTINGS.to_owned(),
        })
    }
}

/// Makes `path` read-only, handing back what its permissions were.
pub(crate) fn make_read_only(path: &Path) -> std::fs::Permissions {
    let before = std::fs::metadata(path).unwrap().permissions();
    let mut read_only = before.clone();

    read_only.set_readonly(true);
    std::fs::set_permissions(path, read_only).unwrap();
    before
}

pub(crate) fn restore(path: &Path, permissions: std::fs::Permissions) {
    std::fs::set_permissions(path, permissions).unwrap();
}
