//! The wire's contract, written from the types that cross the socket: the
//! TypeScript declarations the page and the client compile against, and
//! the JSON Schema the conformance suite's wire client and stream reader
//! hold every answer and frame they read to. Both are generated files,
//! which the repository's formatter and linter leave alone.

use std::any::TypeId;
use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use p02_characters::discover;
use p02_config::{Sections, config_view, connector_config_view};
use p02_core::{
    ClientStamp, ConversationId, LanguageTag, Member, MessageId, SpeakerName, Timestamp,
    VisibleMessageRole, VisibleText,
};
use p02_shared::{DanglingLinks, Identifier, canonical_path};
use p02_store::{Home, SettingsDocument};
use p02_wire::{
    AddCharacterOutcome, Answer, AnswerBody, AppInstallOutcome, AppPreviewOutcome,
    AppRemoveOutcome, AppSignInBody, AppSignInOutcome, BotState, BotUsername, CancelReason,
    ChangeOutcome, CharacterPreviewOutcome, CharacterState, CharacterSummary, ChatMessage,
    ChatSummary, ChatgptOutcome, ChatgptSignIn, ConfigChange, ConfigHealth, ConfigTarget,
    ConfigView, ConfirmationAnswer, ConfirmationId, ConfirmationQuestion, ConnectorBot,
    ConnectorBotsBody, ConnectorBotsOutcome, ConnectorBotsRefusal, ConnectorConfigView,
    ConnectorPresence, ConnectorRefusal, ErrorBody, Event, GatewayMessage, Health, HistoryOutcome,
    LeaveThingBody, LeaveThingOutcome, MaintenanceFailure, NeedsOutcome, NotificationsBody,
    NotificationsOutcome, OpenConversationBody, OpenOutcome, OpenRefusal, PackageReport,
    PackagesHealth, PairingAnswer, PairingDecision, PairingOutcome, PairingRefusal, PairingRequest,
    PairingRequestBody, PairingSubject, PendingConfirmation, PersonAccount, PhoneOutcome,
    PluginAddOutcome, PluginPreviewOutcome, PluginRemoveOutcome, PortraitOutcome, ProtocolVersion,
    ReadBody, ReadOutcome, Ready, Refusal, RemoveCharacterOutcome, RemovePlaceOutcome,
    RemoveThingOutcome, RosterState, RunningTurn, ScreenOutcome, SetNeedSpeedBody, Settlement,
    StartOutcome, StorageFailure, StoreOutcome, SubmitOutcome, SwitchNeedsBody, ToolCallStatus,
    TurnProgress, TurnRefusal, TurnStamp, TurnStatus, WorldOutcome,
};
use schemars::generate::{SchemaGenerator, SchemaSettings};
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::{Map, Value, json};
use ts_rs::{Config, TS, TypeVisitor};

const REGENERATE: &str = "cargo test -p p02-gateway contract";

/// The roots of the wire: what the daemon writes, every route's answer and
/// every frame, and what it reads, every route's body and query. The
/// contract holds every type they reach.
trait Wire {
    fn written<T: TS + JsonSchema + 'static>(&mut self);
    fn read<T: TS + JsonSchema + 'static>(&mut self);
}

fn walk(wire: &mut impl Wire) {
    wire.written::<Health>();
    wire.written::<StartOutcome>();
    wire.written::<CharacterPreviewOutcome>();
    wire.written::<AddCharacterOutcome>();
    wire.written::<RemoveCharacterOutcome>();
    wire.written::<PortraitOutcome>();
    wire.written::<OpenOutcome>();
    wire.written::<SubmitOutcome>();
    wire.written::<HistoryOutcome>();
    wire.written::<ReadOutcome>();
    wire.written::<NotificationsOutcome>();
    wire.written::<PendingConfirmation>();
    wire.written::<ConfirmationAnswer>();
    wire.written::<ConfigView>();
    wire.written::<ChangeOutcome>();
    wire.written::<ConnectorConfigView>();
    wire.written::<PairingOutcome>();
    wire.written::<ConnectorBotsOutcome>();
    wire.written::<PairingRequest>();
    wire.written::<PairingAnswer>();
    wire.written::<PhoneOutcome>();
    wire.written::<ScreenOutcome>();
    wire.written::<StoreOutcome>();
    wire.written::<AppPreviewOutcome>();
    wire.written::<AppInstallOutcome>();
    wire.written::<AppRemoveOutcome>();
    wire.written::<AppSignInOutcome>();
    wire.written::<WorldOutcome>();
    wire.written::<LeaveThingOutcome>();
    wire.written::<RemoveThingOutcome>();
    wire.written::<RemovePlaceOutcome>();
    wire.written::<PluginPreviewOutcome>();
    wire.written::<PluginAddOutcome>();
    wire.written::<PluginRemoveOutcome>();
    wire.written::<NeedsOutcome>();
    wire.written::<ChatgptOutcome>();
    wire.written::<ErrorBody>();
    wire.written::<Ready>();
    wire.written::<Event>();
    // Only ever flattened into the frame that settles a confirmation, and
    // named by the clients that read it.
    wire.written::<Settlement>();
    wire.read::<OpenConversationBody>();
    wire.read::<GatewayMessage>();
    wire.read::<ReadBody>();
    wire.read::<NotificationsBody>();
    wire.read::<AnswerBody>();
    wire.read::<PairingRequestBody>();
    wire.read::<ConnectorBotsBody>();
    wire.read::<ConfigChange>();
    wire.read::<ConfigTarget>();
    wire.read::<AppSignInBody>();
    wire.read::<LeaveThingBody>();
    wire.read::<SwitchNeedsBody>();
    wire.read::<SetNeedSpeedBody>();
}

/// Every declaration the roots reach, by name.
struct Declarations {
    config: Config,
    seen: HashSet<TypeId>,
    by_name: BTreeMap<String, String>,
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_none() || !self.seen.insert(TypeId::of::<T>()) {
            return;
        }

        let name = T::ident(&self.config);
        // A client reads what the daemon said and never changes it, so its
        // lists are read-only, as every list of the TypeScript code is.
        let declaration = format!(
            "{}export {}",
            T::docs().unwrap_or_default(),
            T::decl(&self.config).replace("Array<", "ReadonlyArray<")
        );

        // A type ts-rs stands in for, as `JsonValue` for serde_json's, is
        // reached as itself and as its stand-in.
        if let Some(other) = self.by_name.insert(name.clone(), declaration.clone()) {
            assert_eq!(other, declaration, "two wire types are named {name}");
        }

        T::visit_dependencies(self);
    }
}

impl Wire for Declarations {
    fn written<T: TS + JsonSchema + 'static>(&mut self) {
        self.visit::<T>();
    }

    fn read<T: TS + JsonSchema + 'static>(&mut self) {
        self.visit::<T>();
    }
}

/// Every schema the roots reach, by name: what is written as it is
/// serialized, and what is read as it is deserialized.
struct Schemas {
    written: SchemaGenerator,
    read: SchemaGenerator,
}

impl Wire for Schemas {
    fn written<T: TS + JsonSchema + 'static>(&mut self) {
        self.written.subschema_for::<T>();
    }

    fn read<T: TS + JsonSchema + 'static>(&mut self) {
        self.read.subschema_for::<T>();
    }
}

fn declarations() -> String {
    let mut declarations = Declarations {
        // Every integer on the wire is a count or a time in milliseconds,
        // which a JavaScript number holds exactly.
        config: Config::new().with_large_int("number"),
        seen: HashSet::new(),
        by_name: BTreeMap::new(),
    };

    walk(&mut declarations);

    let body: Vec<String> = declarations.by_name.into_values().collect();

    format!(
        "// Generated by ts-rs from the Rust types the socket carries: change those and run `{REGENERATE}`.\n\n{}\n",
        body.join("\n\n")
    )
}

/// The schema document: one definition per type, under `$defs`. A type
/// both written and read has one shape either way.
pub(crate) fn schema() -> Value {
    let settings = SchemaSettings::draft2020_12();
    let mut schemas = Schemas {
        written: settings
            .clone()
            .for_serialize()
            .with_transform(RecursiveTransform(never_null))
            .into_generator(),
        read: settings.for_deserialize().into_generator(),
    };

    walk(&mut schemas);

    let mut definitions: BTreeMap<String, Value> =
        schemas.written.take_definitions(true).into_iter().collect();

    for (name, read) in schemas.read.take_definitions(true) {
        if let Some(written) = definitions.get(&name) {
            assert_eq!(
                written, &read,
                "{name} is read in another shape than it is written"
            );
        }

        definitions.insert(name, read);
    }

    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$comment": format!("Generated by schemars from the Rust types the socket carries: change those and run `{REGENERATE}`."),
        "$defs": definitions.into_iter().collect::<Map<String, Value>>(),
    })
}

/// The daemon leaves out a field it has nothing for and never writes null,
/// so what it writes is described without the null schemars allows an
/// `Option`.
fn never_null(schema: &mut Schema) {
    if let Some(Value::Array(types)) = schema.get_mut("type") {
        types.retain(|kind| kind != "null");

        if let [only] = types.as_slice() {
            let only = only.clone();

            schema.insert("type".to_owned(), only);
        }
    }

    if let Some(Value::Array(alternatives)) = schema.get_mut("anyOf") {
        alternatives.retain(|alternative| *alternative != json!({"type": "null"}));

        if let [Value::Object(only)] = alternatives.as_slice() {
            let only = only.clone();

            schema.remove("anyOf");
            schema.ensure_object().extend(only);
        }
    }
}

fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

/// Where a client imports the contract from.
fn generated(name: &str) -> PathBuf {
    repository()
        .join("packages/wire/src/contract/generated")
        .join(name)
}

/// Writes `text` to `path` unless the file already holds it.
fn write(path: &Path, text: &str) {
    if p02_shared::read_file(path).ok().as_deref() != Some(text.as_bytes()) {
        p02_shared::write_file_atomically(path, text.as_bytes()).unwrap();
    }
}

/// Writes the contract; a committed file it changes was stale.
#[test]
fn writes_the_contract_from_the_wire_types() {
    let contract = generated("contract.ts");
    let schema_file = generated("schema.json");

    p02_shared::create_directories(contract.parent().unwrap()).unwrap();
    write(&contract, &declarations());
    write(
        &schema_file,
        &format!("{}\n", serde_json::to_string_pretty(&schema()).unwrap()),
    );
}

fn read_back<T: serde::Serialize + serde::de::DeserializeOwned>(name: &str, value: &T) {
    let written = serde_json::to_value(value).unwrap();
    let read: T = serde_json::from_value(written.clone())
        .unwrap_or_else(|error| panic!("{name} does not read back {written}: {error}"));

    assert_eq!(serde_json::to_value(read).unwrap(), written, "{name}");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "values of the answers and frames a Rust client reads"
)]
fn a_rust_client_reads_back_what_the_daemon_writes() {
    let id = |text: &str| Identifier::new(text).unwrap();
    let stamp = |text: &str| ClientStamp::new(text).unwrap();
    let conversation = ConversationId::new("conv_1").unwrap();
    let at = Timestamp::new("2026-10-21T00:00:00.000Z").unwrap();
    let mira = SpeakerName::new("Mira").unwrap();
    let message_id = MessageId::parse("conv_1:message-2").unwrap();
    let (diagnosed, connector) = settings();
    let maintenance = MaintenanceFailure {
        at: at.clone(),
        message: "A segment did not close.".to_owned(),
    };
    let health = Health {
        protocol_version: ProtocolVersion,
        home_root: "/home/person/.project02".to_owned(),
        user_display_name: SpeakerName::new("Sam").unwrap(),
        config: ConfigHealth {
            diagnostics: match &diagnosed {
                ConfigView::Ok { diagnostics, .. } => diagnostics.clone(),
                ConfigView::Refused { .. } => Vec::new(),
            },
        },
        packages: PackagesHealth {
            diagnostics: vec![PackageReport {
                message: "The package's id is not its folder's.".to_owned(),
                path: "/home/person/.project02/characters/nova".to_owned(),
            }],
        },
        characters: vec![CharacterSummary {
            id: id("mira"),
            display_name: mira.clone(),
            portrait: Some("2.2.0".to_owned()),
            language: Some(LanguageTag::parse("ja").unwrap()),
            enabled: true,
            built_in: true,
            state: RosterState::NeedsModel,
            diagnostic: Some("Choose an AI service.".to_owned()),
            maintenance: Some(maintenance.clone()),
        }],
        connectors: vec![ConnectorPresence {
            id: id("telegram"),
            connected: true,
            bots: vec![
                ConnectorBot {
                    target: ConfigTarget::Global,
                    username: None,
                    state: BotState::Unreachable,
                },
                ConnectorBot {
                    target: ConfigTarget::Character {
                        character_id: "mira".to_owned(),
                    },
                    username: Some(BotUsername::new("mira_bot").unwrap()),
                    state: BotState::On,
                },
            ],
        }],
        accounts: vec![PersonAccount {
            id: id("tavily"),
            name: "Tavily".to_owned(),
            has_key: true,
            key_from: "Get a free key at tavily.com.".to_owned(),
        }],
        chatgpt: ChatgptSignIn::SignedIn {
            email: Some("sam@example.com".to_owned()),
            plan: Some("plus".to_owned()),
        },
    };
    let turn = TurnStamp {
        conversation_id: conversation.clone(),
        source: stamp("web"),
        client_message_id: stamp("line-1"),
    };
    let pending = PendingConfirmation {
        character_id: id("mira"),
        id: ConfirmationId::mint(),
        request: ConfirmationQuestion {
            plugin_id: id("runtime.plugin"),
            tool_name: id("runtime.plugin.config_update"),
            summary: "Change her tone.".to_owned(),
            preview: json!({"fieldName": "tone"}).as_object().unwrap().clone(),
        },
        deadline_at: 1_793_000_000_000,
        turn: Some(turn.clone()),
    };
    let subject = PairingSubject {
        id: stamp("381940562"),
        label: SpeakerName::new("Alice (@alice)").unwrap(),
    };
    let request = PairingRequest {
        connector_id: id("telegram"),
        code: "123456".to_owned(),
        subject: subject.clone(),
        source: stamp("telegram:mira_bot"),
        requested_at: at.clone(),
        expires_at: 1_793_000_000_000,
    };
    let running = RunningTurn {
        character_id: id("mira"),
        conversation_id: conversation.clone(),
        source: Some(stamp("web")),
        client_message_id: Some(stamp("line-1")),
        writing: true,
    };
    // A turn of her own, which no line began.
    let own = RunningTurn {
        source: None,
        client_message_id: None,
        writing: false,
        ..running.clone()
    };
    let hers = ChatMessage {
        message_id: MessageId::parse("conv_1:message-3").unwrap(),
        role: VisibleMessageRole::Character,
        speaker_id: id("mira"),
        speaker_name: mira.clone(),
        text: VisibleText::parse("うん、朝からずっと。").unwrap(),
        written: None,
        translation: Some(VisibleText::parse("Yeah, since this morning.").unwrap()),
        sent_at: at.clone(),
        read_at: None,
        app: "messages".to_owned(),
        source: None,
        client_message_id: None,
    };
    let members = vec![Member::character(id("mira")), Member::local_user()];
    let chat = ChatSummary {
        conversation_id: conversation.clone(),
        members: members.clone(),
        unread: 1,
        notifications: true,
        newest: Some(hers.clone()),
    };
    let empty = ChatSummary {
        conversation_id: ConversationId::new("conv_2").unwrap(),
        members: vec![Member::character(id("nova")), Member::local_user()],
        unread: 0,
        notifications: true,
        newest: None,
    };
    let events = [
        Event::ChatMessage {
            conversation_id: conversation.clone(),
            message: hers,
            notify: true,
        },
        Event::ChatRead {
            conversation_id: conversation.clone(),
            reader: Member::character(id("mira")),
            message_id: message_id.clone(),
            read_at: at.clone(),
        },
        Event::ChatChanged { chat: chat.clone() },
        Event::TurnProgress {
            character_id: id("mira"),
            conversation_id: conversation.clone(),
            progress: TurnProgress::ToolCallCompleted {
                round: NonZeroU32::MIN,
                status: ToolCallStatus::Rejected,
                plugin_id: id("notes"),
                tool_name: id("notes.add"),
            },
        },
        Event::TurnRunning(running.clone()),
        Event::TurnCompleted {
            character_id: id("mira"),
            conversation_id: conversation.clone(),
            source: Some(stamp("web")),
            client_message_id: Some(stamp("line-1")),
            status: TurnStatus::Rejected,
            reason: Some("malformed_output".to_owned()),
            message: None,
        },
        Event::TurnRunning(own.clone()),
        Event::TurnCompleted {
            character_id: own.character_id,
            conversation_id: own.conversation_id,
            source: None,
            client_message_id: None,
            status: TurnStatus::Completed,
            reason: None,
            message: None,
        },
        Event::ConfirmationRequested(pending.clone()),
        Event::ConfirmationSettled {
            character_id: id("mira"),
            id: pending.id.clone(),
            settlement: Settlement::Cancelled {
                reason: CancelReason::Stopped,
            },
        },
        Event::PairingRequested(request.clone()),
        Event::PairingSettled {
            connector_id: id("telegram"),
            code: "123456".to_owned(),
            subject,
            decision: PairingDecision::Expired,
        },
        Event::StateChanged {
            character_id: id("mira"),
            state: CharacterState::Failed,
            message: None,
        },
        Event::HealthChanged {
            health: Health {
                chatgpt: ChatgptSignIn::Waiting {
                    code: "ABCD-EFGH".to_owned(),
                    url: "https://auth.openai.com/codex/device".to_owned(),
                    expires_at: 1_793_000_000_000,
                },
                ..health.clone()
            },
        },
        Event::HealthChanged {
            health: Health {
                chatgpt: ChatgptSignIn::SignedOut {
                    message: Some(
                        "The code expired before it was approved. Start again.".to_owned(),
                    ),
                },
                ..health.clone()
            },
        },
        Event::MaintenanceFailed {
            character_id: id("mira"),
            failure: maintenance,
        },
        Event::PhoneChanged {
            character_id: id("mira"),
        },
        Event::WorldChanged {
            world: id("the-port"),
        },
    ];

    read_back("GatewayHealth", &health);
    read_back(
        "OpenOutcome",
        &OpenOutcome::Refused {
            reason: OpenRefusal::CharacterUnavailable,
            message: "Mira is not ready.".to_owned(),
        },
    );
    read_back(
        "SubmitOutcome",
        &SubmitOutcome::Posted {
            message_id: message_id.clone(),
        },
    );
    read_back(
        "SubmitOutcome",
        &SubmitOutcome::AlreadyPosted {
            message_id: message_id.clone(),
        },
    );
    read_back(
        "SubmitOutcome",
        &SubmitOutcome::Refused {
            reason: TurnRefusal::LineNotTranslated,
            message: "Your message did not reach Mira, because it could not be put into her \
                      language: the translator did not answer."
                .to_owned(),
        },
    );
    read_back(
        "SubmitOutcome",
        &SubmitOutcome::Failed(StorageFailure {
            message: "The disk is full.".to_owned(),
        }),
    );
    read_back("AnswerOutcome", &ConfirmationAnswer::Expired);
    read_back("ConnectorConfigView", &connector);
    read_back(
        "ConnectorConfigView",
        &ConnectorConfigView::Refused {
            reason: ConnectorRefusal::UnknownConnector,
            message: "Unknown connector \"discord\". Connectors: telegram.".to_owned(),
        },
    );
    read_back(
        "PairingRequestOutcome",
        &PairingOutcome::Pending {
            request: request.clone(),
        },
    );
    read_back(
        "PairingRequestOutcome",
        &PairingOutcome::Refused {
            reason: PairingRefusal::UnknownConnector,
            message: "Unknown connector \"discord\". Connectors: telegram.".to_owned(),
        },
    );
    read_back("ConnectorBotsOutcome", &ConnectorBotsOutcome::Kept);
    read_back(
        "ConnectorBotsOutcome",
        &ConnectorBotsOutcome::Refused {
            reason: ConnectorBotsRefusal::NotConnected,
            message: "Connector \"telegram\" has no event stream open.".to_owned(),
        },
    );
    read_back(
        "PairingSettleOutcome",
        &PairingAnswer::Settled {
            decision: Answer::Denied,
        },
    );
    read_back(
        "GatewayErrorBody",
        &ErrorBody {
            error: Refusal {
                code: "unauthorized".to_owned(),
                message: "A bearer token is required.".to_owned(),
            },
        },
    );
    read_back(
        "GatewayReady",
        &Ready {
            protocol_version: ProtocolVersion,
            health,
            confirmations: vec![pending],
            pairings: vec![request],
            turns: vec![running],
            chats: vec![chat, empty],
        },
    );

    for event in &events {
        read_back("GatewayEvent", event);
    }
}

/// A home whose document names a connector this build lacks, so the home's
/// view carries a warning.
fn settings() -> (ConfigView, ConnectorConfigView) {
    let directory = tempfile::TempDir::new().unwrap();
    let home = Home::new(canonical_path(directory.path(), DanglingLinks::Keep).unwrap());
    let document = json!({"version": "project02.config.v2", "connectors": {"discord": {}}});

    home.ensure().unwrap();
    p02_shared::write_file_atomically(
        &home.settings_path(SettingsDocument::Home),
        document.to_string().as_bytes(),
    )
    .unwrap();

    let sections = Sections::new(
        p02_plugins::list::plugins()
            .unwrap()
            .iter()
            .map(|(manifest, check, _)| (manifest.clone(), *check)),
    );
    let discovery = discover(home.root());

    (
        config_view(
            &home,
            &sections,
            &discovery,
            &ConfigTarget::Global,
            |_| Err("Choose an AI service.".to_owned()),
            None,
        ),
        connector_config_view(&home, &sections, &discovery, "telegram"),
    )
}
