use std::path::{Path, PathBuf};
use std::time::Duration;

use p02_characters::{CharacterDefinition, Discovery, discover};
use p02_config::{Resolution, Sections, apply_change, config_view, connector_config_view};
use p02_contracts::{Manifest, SetupCheck};
use p02_shared::{DanglingLinks, Identifier, canonical_path};
use p02_store::Home;
use p02_wire::{ChangeOutcome, ConfigChange, ConfigTarget, PlanAccount};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

pub(crate) const VERSION: &str = "project02.config.v2";

/// Long enough that a test's own writers never give up on each other.
pub(crate) const WAIT: Duration = Duration::from_secs(10);

pub(crate) fn id(text: &str) -> Identifier {
    Identifier::new(text).unwrap()
}

pub(crate) fn document(stanzas: Value) -> Value {
    let Value::Object(stanzas) = stanzas else {
        panic!("a document's stanzas are an object");
    };
    let mut document = Map::new();

    document.insert("version".to_owned(), json!(VERSION));
    document.extend(stanzas);
    Value::Object(document)
}

fn described(id: &str, kind: &str, scope: &str, on: bool, fields: &Value) -> Value {
    json!({
        "id": id,
        "displayName": id,
        "version": "1.0.0",
        "kind": kind,
        "description": "A plugin of the test's.",
        "contractVersion": "mvp-008.runtime_plugin.v2",
        "declaredPlugins": ["before_role_model_call"],
        "config": {"scope": scope, "fields": fields},
        "runtimePolicy": {
            "timeoutMs": 1000,
            "redactionLabels": [],
            "failureBehavior": {
                "beforeRoleModelCall": "degrade",
                "handleToolCall": "reject_tool_call",
            },
        },
        "activation": {"defaultEnabled": on, "reasons": [format!("bundled_{id}")]},
        "requestedAccess": {"model_input": "write"},
    })
}

pub(crate) fn manifest(id: &str, kind: &str, scope: &str, on: bool, fields: &Value) -> Manifest {
    Manifest::from_value(&described(id, kind, scope, on, fields)).unwrap()
}

pub(crate) fn plugins() -> Vec<Manifest> {
    let platform = json!({"field": "backend", "is": ["platform"]});
    let mut mem0 = described(
        "mem0",
        "memory_provider",
        "global_with_character_overrides",
        false,
        &json!([
            {
                "name": "backend", "label": "Kept At",
                "description": "Where memories are kept.",
                "secret": false, "scope": "global_only", "valueType": "string",
                "allowedValues": ["platform", "server", "oss"], "defaultValue": "platform",
                "choices": {
                    "platform": "Mem0 Cloud", "server": "Your Server", "oss": "This Computer",
                },
                "redactionLabels": [],
            },
            {
                "name": "baseUrl", "description": "Where memories are sent.",
                "secret": false, "scope": "global_only", "valueType": "url",
                "redactionLabels": [],
            },
            {
                "name": "apiKey", "description": "The key.", "placeholder": "Paste key",
                "secret": true, "scope": "global_only", "valueType": "string",
                "redactionLabels": ["memory"],
            },
        ]),
    );

    mem0["page"] = json!({
        "summary": "Remembers across all chats",
        "icon": "archive",
        "tint": "brown",
        "placement": "mind_body",
        "order": 3,
        "connection": "Memory",
    });
    mem0["config"]["layout"] = json!([
        {"rows": ["backend"]},
        {"when": platform, "rows": ["apiKey"], "footer": "Get a key at app.mem0.ai."},
        {"title": "Advanced", "advanced": true, "rows": [{"field": "baseUrl", "when": platform}]},
    ]);

    vec![
        manifest(
            "character-state",
            "first_party",
            "character_only",
            false,
            &json!([]),
        ),
        Manifest::from_value(&mem0).unwrap(),
        manifest(
            "reply-style",
            "context_provider",
            "character_only",
            false,
            &json!([
                {
                    "name": "tone", "description": "The tone.",
                    "secret": false, "valueType": "string",
                    "allowedValues": ["neutral", "warm", "formal", "playful", "pirate"],
                    "agentMutable": true, "redactionLabels": [],
                },
                {
                    "name": "signoff", "description": "The signoff.",
                    "secret": false, "valueType": "string", "agentMutable": true,
                    "redactionLabels": [],
                },
            ]),
        ),
        manifest(
            "session-history",
            "first_party",
            "global_with_character_overrides",
            true,
            &json!([]),
        ),
        manifest("world", "first_party", "character_only", false, &json!([])),
    ]
}

pub(crate) struct World {
    _directory: TempDir,
    pub(crate) home: Home,
    pub(crate) sections: Sections,
}

impl World {
    pub(crate) fn new() -> Self {
        Self::with_plugins(plugins())
    }

    pub(crate) fn with_plugins(plugins: Vec<Manifest>) -> Self {
        let directory = TempDir::new().unwrap();
        let home = Home::new(canonical_path(directory.path(), DanglingLinks::Keep).unwrap());

        home.ensure().unwrap();

        Self {
            _directory: directory,
            home,
            sections: Sections::new(plugins.into_iter().map(|manifest| {
                let ready: SetupCheck = |_| Ok(());

                (manifest, ready)
            })),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        self.home.root()
    }

    pub(crate) fn home_document(&self) -> PathBuf {
        self.root().join("config.json")
    }

    pub(crate) fn overlay(&self, character: &str) -> PathBuf {
        self.root()
            .join("character-data")
            .join(character)
            .join("config.json")
    }

    pub(crate) fn write_home(&self, content: &Value) -> &Self {
        std::fs::write(self.home_document(), content.to_string()).unwrap();
        self
    }

    pub(crate) fn write_overlay(&self, character: &str, content: &Value) -> &Self {
        let path = self.overlay(character);

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content.to_string()).unwrap();
        self
    }

    pub(crate) fn package(&self, character: &str, parts: &Value, version: &str) -> &Self {
        let folder = self.root().join("characters").join(character);
        let mut descriptor = json!({
            "format": "project02.character.v1",
            "identity": {"id": character, "displayName": character},
            "persona": {"system": [format!("You are {character}.")]},
            "meta": {"version": version},
        });

        descriptor
            .as_object_mut()
            .unwrap()
            .extend(parts.as_object().unwrap().clone());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("project02.character.json"),
            descriptor.to_string(),
        )
        .unwrap();
        self
    }

    pub(crate) fn discovery(&self) -> Discovery {
        discover(self.root())
    }

    pub(crate) fn character(&self, character: &str) -> CharacterDefinition {
        self.discovery().find(character).unwrap().clone()
    }

    pub(crate) fn resolve(&self, target: &ConfigTarget) -> Resolution<'_> {
        Resolution::read(&self.home, &self.sections, &self.discovery(), target).unwrap()
    }

    pub(crate) fn view(&self, target: &ConfigTarget) -> Value {
        self.signed_in_view(target, None)
    }

    pub(crate) fn signed_in_view(
        &self,
        target: &ConfigTarget,
        account: Option<&PlanAccount>,
    ) -> Value {
        serde_json::to_value(config_view(
            &self.home,
            &self.sections,
            &self.discovery(),
            target,
            |_| Ok(()),
            account,
        ))
        .unwrap()
    }

    pub(crate) fn connector(&self, connector: &str) -> Value {
        serde_json::to_value(connector_config_view(
            &self.home,
            &self.sections,
            &self.discovery(),
            connector,
        ))
        .unwrap()
    }

    pub(crate) fn change_bound(
        &self,
        target: &ConfigTarget,
        expected: &str,
        operation: Value,
    ) -> ChangeOutcome {
        let mut change = Map::new();

        change.insert("target".to_owned(), target_json(target));
        change.insert("expectedFingerprint".to_owned(), json!(expected));
        change.insert("operation".to_owned(), operation);

        let change: ConfigChange = serde_json::from_value(Value::Object(change)).unwrap();

        apply_change(&self.home, &self.sections, &self.discovery(), &change, WAIT)
    }

    pub(crate) fn change(&self, target: &ConfigTarget, operation: Value) -> ChangeOutcome {
        let fingerprint = self.view(target)["fingerprint"]
            .as_str()
            .unwrap_or("sha256:none")
            .to_owned();

        self.change_bound(target, &fingerprint, operation)
    }

    pub(crate) fn save(&self, target: &ConfigTarget, operation: Value) -> &Self {
        let outcome = self.change(target, operation);

        assert!(
            matches!(outcome, ChangeOutcome::Applied { .. }),
            "{outcome:?}"
        );
        self
    }
}

pub(crate) fn home() -> ConfigTarget {
    ConfigTarget::Global
}

pub(crate) fn of(character: &str) -> ConfigTarget {
    ConfigTarget::Character {
        character_id: character.to_owned(),
    }
}

fn target_json(target: &ConfigTarget) -> Value {
    match target {
        ConfigTarget::Global => json!({"scope": "global"}),
        ConfigTarget::Character { character_id } => {
            json!({"scope": "character", "characterId": character_id})
        }
    }
}

pub(crate) fn host_field<'a>(view: &'a Value, name: &str) -> &'a Value {
    view["project02"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == name)
        .unwrap_or_else(|| panic!("no host field {name} in {view}"))
}

pub(crate) fn section<'a>(view: &'a Value, namespace: &str, id: &str) -> Option<&'a Value> {
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| section["namespace"] == namespace && section["id"] == id)
}

pub(crate) fn field<'a>(section: &'a Value, name: &str) -> Option<&'a Value> {
    section["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == name)
}

pub(crate) fn findings(diagnostics: &Value) -> Vec<(String, String)> {
    diagnostics
        .as_array()
        .unwrap()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic["code"].as_str().unwrap().to_owned(),
                diagnostic["path"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

pub(crate) fn tree(root: &Path) -> Vec<String> {
    let mut names = Vec::new();

    for entry in std::fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();

        if entry.file_type().unwrap().is_dir() {
            names.extend(
                tree(&entry.path())
                    .into_iter()
                    .map(|inner| format!("{name}/{inner}")),
            );
        }

        names.push(name);
    }

    names.sort();
    names
}
