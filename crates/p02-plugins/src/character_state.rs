//! The character-state package: how the character last noted she was, her
//! mood and her attention, told to her before each turn as what she noted
//! and when, and noted by her alone through one tool. Of an aspect she
//! never noted, nothing is told. Each accepted patch is a line of her log,
//! `events.jsonl`, the one truth of the state, and a line of the log that
//! is no patch is passed over and said.
//! What a line says of anything else is let go: of her energy, what she was
//! doing and how much she wanted company, which the state once kept. A line
//! kept before a patch had its time stands, and is told without one.

use std::sync::Arc;

use async_trait::async_trait;
use p02_contracts::{
    BeforeRoleModelCallOutput, ContextItem, ContextItemKind, EvidenceKind, EvidenceNote,
    EvidenceStatus, FactoryInput, FileStore, HookContext, PluginError, ProvidedTool, RuntimePlugin,
    ToolCall, ToolCallOutcome,
};
use p02_core::Timestamp;
use p02_shared::Identifier;
use serde_json::{Map, Value, json};

use crate::package::{evidence, leased, rejected, since, tool};
use crate::text::entry_text;

const TOOL: &str = "character_state.patch";
const EVENTS: &str = "events.jsonl";
const VALUE_CHARS: usize = 40;

const DESCRIPTION: &str = "Note how you feel now: your mood, or where your attention is. From then \
     on you are told what you last noted, and when.";

/// One aspect of the state: its field in a patch and in the files, what
/// the model is told of it, and what the note calls it.
struct Aspect {
    field: &'static str,
    description: &'static str,
    noted: &'static str,
}

/// The aspects, in the order the note says them.
const ASPECTS: [Aspect; 2] = [
    Aspect {
        field: "mood",
        description: "Your mood.",
        noted: "how you felt",
    },
    Aspect {
        field: "attention",
        description: "Where your attention is.",
        noted: "where your attention was",
    },
];

/// The package's factory: it reads no config.
pub(crate) fn create(_input: &FactoryInput<'_>) -> Result<Arc<dyn RuntimePlugin>, PluginError> {
    let properties: Map<String, Value> = ASPECTS
        .iter()
        .map(|aspect| {
            (
                aspect.field.to_owned(),
                json!({
                    "type": "string",
                    "minLength": 1,
                    "maxLength": VALUE_CHARS,
                    "description": aspect.description,
                }),
            )
        })
        .collect();

    // The tool runs alone, so a round's patches land in the order the model
    // made them.
    Ok(Arc::new(CharacterStatePlugin {
        tools: vec![tool(
            TOOL,
            DESCRIPTION,
            json!({
                "type": "object",
                "properties": properties,
                "required": [],
                "additionalProperties": false,
            }),
        )?],
    }))
}

#[derive(Debug)]
struct CharacterStatePlugin {
    tools: Vec<ProvidedTool>,
}

/// What she last noted of an aspect: its value, and when, which a line
/// kept before a patch had its time does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Noted {
    value: String,
    at: Option<Timestamp>,
}

/// What she last noted of each aspect, in the order of [`ASPECTS`]: none of
/// one she never noted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State([Option<Noted>; 2]);

/// What a patch sets: a value for some of the aspects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Patch([Option<String>; 2]);

/// Where folding the log ends: the state, and how many of its lines were
/// no patch.
#[derive(Clone, Debug)]
struct Folded {
    state: State,
    passed_over: usize,
}

#[async_trait]
impl RuntimePlugin for CharacterStatePlugin {
    fn provided_tools(&self) -> &[ProvidedTool] {
        &self.tools
    }

    async fn before_role_model_call(
        &self,
        context: &HookContext,
    ) -> Result<BeforeRoleModelCallOutput, PluginError> {
        let folded = leased(store(context)?, |files| {
            Ok(fold(&files.read_jsonl(EVENTS)?))
        })
        .await?;
        let noted = folded.state.note(&Timestamp::now());
        let told = if noted.is_some() {
            "Told her what she last noted of how she is."
        } else {
            "She has noted nothing of how she is."
        };
        let passed_over = match folded.passed_over {
            0 => Vec::new(),
            lines => vec![format!(
                "{lines} line(s) of {EVENTS} that are no patch were passed over"
            )],
        };
        let context_items = match noted {
            None => Vec::new(),
            Some(noted) => {
                let id = Identifier::new("current").map_err(|error| {
                    PluginError::with_source("the state note needs an id", error)
                })?;

                vec![ContextItem::new(id, ContextItemKind::RuntimeNote, noted)]
            }
        };

        Ok(BeforeRoleModelCallOutput {
            context_items,
            curated_sections: Vec::new(),
            evidence: vec![evidence(
                EvidenceKind::BeforeRoleModelCall,
                told.to_owned(),
                &passed_over,
            )],
        })
    }

    async fn handle_tool_call(
        &self,
        call: &ToolCall,
        context: &HookContext,
    ) -> Result<ToolCallOutcome, PluginError> {
        let patch = match Patch::from_input(call.input()) {
            Ok(patch) => patch,
            Err(message) => return Ok(rejected("invalid_input", message.clone(), &message)),
        };
        let (event, call_id, at) = (
            context.turn()?.event.event_id().to_string(),
            call.call_id().to_string(),
            Timestamp::now(),
        );
        let (before, after) = leased(store(context)?, move |files| {
            let before = fold(&files.read_jsonl(EVENTS)?).state;
            let mut after = before.clone();

            after.take(&patch, Some(&at));
            files.append_jsonl(
                EVENTS,
                &json!({
                    "eventId": event,
                    "callId": call_id,
                    "at": at,
                    "input": patch.to_value(),
                    "before": before.values(),
                    "after": after.values(),
                }),
            )?;
            Ok((before, after))
        })
        .await?;
        let changes = before.changes(&after);
        let summary = if changes.is_empty() {
            "Recorded a Character State patch that changed nothing.".to_owned()
        } else {
            format!("Applied {} Character State change(s).", changes.len())
        };

        Ok(ToolCallOutcome::Accepted {
            output: json!({
                "status": "accepted",
                "current": after.values(),
                "appliedChanges": changes,
            }),
            evidence: vec![EvidenceNote::new(
                EvidenceKind::ToolInvocation,
                EvidenceStatus::Accepted,
                summary,
            )],
        })
    }
}

fn store(context: &HookContext) -> Result<FileStore, PluginError> {
    context.character_file_store().cloned().ok_or_else(|| {
        PluginError::new("Character State needs the character file store its manifest requests")
    })
}

/// The log folded line by line, each patch onto the state before it in the
/// order the lines were written, noted when its line says; a line that is
/// no patch is passed over, and counted.
fn fold(lines: &[Value]) -> Folded {
    let mut folded = Folded {
        state: State::default(),
        passed_over: 0,
    };

    for line in lines {
        match patch_of(line) {
            Some(patch) => folded.state.take(&patch, noted_at(line).as_ref()),
            None => folded.passed_over += 1,
        }
    }

    folded
}

/// The patch a line of the log records.
fn patch_of(line: &Value) -> Option<Patch> {
    Patch::from_input(line.get("input")?.as_object()?).ok()
}

/// When the patch a line of the log records was made: none for a line kept
/// before a patch had its time.
fn noted_at(line: &Value) -> Option<Timestamp> {
    Timestamp::new(line.get("at")?.as_str()?).ok()
}

fn words(value: &Value) -> Option<String> {
    entry_text(value.as_str()?).map(str::to_owned)
}

fn value(noted: Option<&Noted>) -> Option<&str> {
    noted.map(|noted| noted.value.as_str())
}

impl State {
    /// Takes `patch`, made at `at`: each aspect it sets is noted then.
    fn take(&mut self, patch: &Patch, at: Option<&Timestamp>) {
        for (noted, set) in self.0.iter_mut().zip(&patch.0) {
            if let Some(value) = set {
                *noted = Some(Noted {
                    value: value.clone(),
                    at: at.cloned(),
                });
            }
        }
    }

    /// The note of the state: of each aspect she has noted, in order, what
    /// she last noted and how long before `now`, on one line; none when she
    /// has noted nothing.
    fn note(&self, now: &Timestamp) -> Option<String> {
        let said: Vec<String> = ASPECTS
            .iter()
            .zip(&self.0)
            .filter_map(|(aspect, noted)| {
                let Noted { value, at } = noted.as_ref()?;

                Some(match at {
                    Some(at) => format!(
                        "You last noted {}, {}: \"{value}\".",
                        aspect.noted,
                        since(at, now)
                    ),
                    None => format!("You last noted {}: \"{value}\".", aspect.noted),
                })
            })
            .collect();

        (!said.is_empty()).then(|| said.join(" "))
    }

    /// What each aspect `after` holds otherwise than this state, none
    /// standing for an aspect not noted.
    fn changes(&self, after: &Self) -> Vec<Value> {
        ASPECTS
            .iter()
            .zip(self.0.iter().zip(&after.0))
            .map(|(aspect, (before, after))| {
                (aspect, value(before.as_ref()), value(after.as_ref()))
            })
            .filter(|(_, before, after)| before != after)
            .map(|(aspect, before, after)| {
                json!({"field": aspect.field, "before": before, "after": after})
            })
            .collect()
    }

    /// Each aspect she has noted at its value, as a call's answer and a
    /// line of her log say the state.
    fn values(&self) -> Value {
        Value::Object(
            ASPECTS
                .iter()
                .zip(&self.0)
                .filter_map(|(aspect, noted)| {
                    Some((
                        aspect.field.to_owned(),
                        Value::from(noted.as_ref()?.value.as_str()),
                    ))
                })
                .collect(),
        )
    }
}

impl Patch {
    /// The patch `input` spells, else the sentence the model is told; any
    /// other field is let go.
    fn from_input(input: &Map<String, Value>) -> Result<Self, String> {
        let mut patch = Self::default();

        for (set, aspect) in patch.0.iter_mut().zip(&ASPECTS) {
            if let Some(value) = input.get(aspect.field) {
                *set = Some(words(value).ok_or_else(|| {
                    format!(
                        "{TOOL} field \"{}\" needs words, and no control characters.",
                        aspect.field
                    )
                })?);
            }
        }

        Ok(patch)
    }

    fn to_value(&self) -> Value {
        Value::Object(
            ASPECTS
                .iter()
                .zip(&self.0)
                .filter_map(|(aspect, value)| {
                    Some((aspect.field.to_owned(), Value::from(value.as_deref()?)))
                })
                .collect(),
        )
    }
}
