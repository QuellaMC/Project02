//! The character-state package: how the character last noted she was, her
//! mood and her attention, told to her before each turn as what she noted
//! and when, and noted by her alone through one tool. Of an aspect she
//! never noted, nothing is told. Each accepted patch is a line of her log,
//! `events.jsonl`, the one truth of the state; `checkpoint.json` holds what
//! the log folds to and how many lines it held then, so a read folds
//! nothing. The checkpoint is a cache: one the log has outgrown, none, one
//! an older build wrote, or one that does not read is folded anew from the
//! log, and a line of the log that is no patch is passed over and said.
//! What a line says of anything else is let go: of her energy, what she was
//! doing and how much she wanted company, which the state kept before her
//! body in her world did. A line kept before a patch had its time stands,
//! and is told without one.

use std::sync::Arc;

use async_trait::async_trait;
use p02_contracts::{
    BeforeRoleModelCallOutput, ContextItem, ContextItemKind, EvidenceKind, EvidenceNote,
    EvidenceStatus, FactoryInput, FileStore, HookContext, LeasedStore, PluginError, ProvidedTool,
    RuntimePlugin, ToolCall, ToolCallOutcome,
};
use p02_core::Timestamp;
use p02_shared::Identifier;
use serde_json::{Map, Value, json};

use crate::package::{FilesError, leased, since, tool};

const TOOL: &str = "character_state.patch";
const EVENTS: &str = "events.jsonl";
const CHECKPOINT: &str = "checkpoint.json";

/// The version of `checkpoint.json` this build writes. One of a newer
/// version fails closed and is left as it is, since its build may write a
/// log this one cannot fold; one of an older version is folded anew.
const CHECKPOINT_VERSION: u64 = 2;

const DESCRIPTION: &str = "Note how you feel now: your mood, or where your attention is. From then \
     on you are told what you last noted, and when.";

/// One aspect of the state: its field in a patch and in the files, what
/// the model is told of it, what the note calls it, and the values it
/// takes, in the words she notes them in and the note says them in.
struct Aspect {
    field: &'static str,
    description: &'static str,
    noted: &'static str,
    values: &'static [&'static str],
}

/// The aspects, in the order the note says them.
const ASPECTS: [Aspect; 2] = [
    Aspect {
        field: "mood",
        description: "Your mood.",
        noted: "how you felt",
        values: &["steady", "curious", "concerned", "playful", "tired"],
    },
    Aspect {
        field: "attention",
        description: "Where your attention is.",
        noted: "where your attention was",
        values: &["present", "focused", "distracted"],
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
                    "description": aspect.description,
                    "enum": aspect.values,
                }),
            )
        })
        .collect();

    // Each aspect's values are the contract's, so the host refuses any
    // other before the plugin sees it; the tool runs alone, so a round's
    // patches land in the order the model made them.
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
    value: &'static str,
    at: Option<Timestamp>,
}

/// What she last noted of each aspect, in the order of [`ASPECTS`]: none of
/// one she never noted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State([Option<Noted>; 2]);

/// What a patch sets: a value for some of the aspects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Patch([Option<&'static str>; 2]);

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
            let (folded, checkpointed) = current(files)?;

            if !checkpointed {
                write_checkpoint(files, &folded.state)?;
            }

            Ok(folded)
        })
        .await?;
        let noted = folded.state.note(&Timestamp::now());
        let told = if noted.is_some() {
            "Told her what she last noted of how she is"
        } else {
            "She has noted nothing of how she is"
        };
        let evidence = match folded.passed_over {
            0 => EvidenceNote::new(
                EvidenceKind::BeforeRoleModelCall,
                EvidenceStatus::Accepted,
                format!("{told}."),
            ),
            lines => EvidenceNote::new(
                EvidenceKind::BeforeRoleModelCall,
                EvidenceStatus::Degraded,
                format!("{told}, passing over {lines} line(s) of {EVENTS} that are no patch."),
            ),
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
            evidence: vec![evidence],
        })
    }

    async fn handle_tool_call(
        &self,
        call: &ToolCall,
        context: &HookContext,
    ) -> Result<ToolCallOutcome, PluginError> {
        let patch = Patch::from_input(call.input()).map_err(PluginError::new)?;
        let (event, call_id, at) = (
            context.turn()?.event.event_id().to_string(),
            call.call_id().to_string(),
            Timestamp::now(),
        );
        let (before, after) = leased(store(context)?, move |files| {
            let (Folded { state: before, .. }, _) = current(files)?;
            let mut after = before.clone();

            after.take(patch, Some(&at));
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
            write_checkpoint(files, &after)?;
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

/// What the log folds to now: the checkpoint's, while it reads and nothing
/// was written after it, or else the log folded anew; and whether the
/// checkpoint said it.
fn current(files: &LeasedStore<'_>) -> Result<(Folded, bool), FilesError> {
    if let Some(state) = checkpointed(files)? {
        return Ok((
            Folded {
                state,
                passed_over: 0,
            },
            true,
        ));
    }

    Ok((fold(&files.read_jsonl(EVENTS)?), false))
}

/// The state the checkpoint holds, while this build's version wrote it, it
/// reads, and her log holds the lines it folded and no more; it is refused
/// only when a newer build wrote it.
fn checkpointed(files: &LeasedStore<'_>) -> Result<Option<State>, FilesError> {
    let Ok(Some(checkpoint)) = files.read_json(CHECKPOINT) else {
        return Ok(None);
    };
    let version = checkpoint.get("version").and_then(Value::as_u64);

    if version.is_some_and(|version| version > CHECKPOINT_VERSION) {
        return Err(FilesError::Damaged(format!(
            "Character State {CHECKPOINT} is of a version this build does not read, so it is \
             left as it is."
        )));
    }

    let folded = checkpoint.get("logLines").and_then(Value::as_u64);

    Ok(
        if version == Some(CHECKPOINT_VERSION) && folded == Some(files.count_jsonl(EVENTS)?) {
            checkpoint.get("state").and_then(State::from_kept)
        } else {
            None
        },
    )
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
            Some(patch) => folded.state.take(patch, noted_at(line).as_ref()),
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

/// Writes the checkpoint of `state`, what her log folds to now, with the
/// number of lines it holds.
fn write_checkpoint(files: &mut LeasedStore<'_>, state: &State) -> Result<(), FilesError> {
    let lines = files.count_jsonl(EVENTS)?;

    files.write_json(
        CHECKPOINT,
        &json!({
            "version": CHECKPOINT_VERSION,
            "logLines": lines,
            "state": state.to_kept(),
        }),
    )?;
    Ok(())
}

impl Aspect {
    /// `value`, when it is one this aspect takes.
    fn value(&self, value: &Value) -> Option<&'static str> {
        let text = value.as_str()?;

        self.values
            .iter()
            .copied()
            .find(|candidate| *candidate == text)
    }
}

impl State {
    /// Takes `patch`, made at `at`: each aspect it sets is noted then.
    fn take(&mut self, patch: Patch, at: Option<&Timestamp>) {
        for (noted, set) in self.0.iter_mut().zip(patch.0) {
            if let Some(value) = set {
                *noted = Some(Noted {
                    value,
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
                        "You last noted {}, {}: {value}.",
                        aspect.noted,
                        since(at, now)
                    ),
                    None => format!("You last noted {}: {value}.", aspect.noted),
                })
            })
            .collect();

        (!said.is_empty()).then(|| said.join(" "))
    }

    /// What each aspect `after` holds otherwise than this state, none
    /// standing for an aspect not noted.
    fn changes(&self, after: &Self) -> Vec<Value> {
        let value = |noted: &Option<Noted>| noted.as_ref().map(|noted| noted.value);

        ASPECTS
            .iter()
            .zip(self.0.iter().zip(&after.0))
            .filter(|(_, (before, after))| value(before) != value(after))
            .map(|(aspect, (before, after))| {
                json!({"field": aspect.field, "before": value(before), "after": value(after)})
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
                    Some((aspect.field.to_owned(), Value::from(noted.as_ref()?.value)))
                })
                .collect(),
        )
    }

    /// The state as the checkpoint keeps it: each aspect she has noted at
    /// its value, with when she noted it while that is known.
    fn to_kept(&self) -> Value {
        Value::Object(
            ASPECTS
                .iter()
                .zip(&self.0)
                .filter_map(|(aspect, noted)| {
                    let Noted { value, at } = noted.as_ref()?;
                    let mut kept = json!({"value": value});

                    if let Some(at) = at {
                        kept["at"] = json!(at);
                    }

                    Some((aspect.field.to_owned(), kept))
                })
                .collect(),
        )
    }

    /// A state as the checkpoint keeps it: none when what it says of an
    /// aspect does not read, and anything else it holds let go.
    fn from_kept(value: &Value) -> Option<Self> {
        let fields = value.as_object()?;
        let mut state = Self::default();

        for (noted, aspect) in state.0.iter_mut().zip(&ASPECTS) {
            if let Some(kept) = fields.get(aspect.field) {
                *noted = Some(Noted {
                    value: aspect.value(kept.get("value")?)?,
                    at: match kept.get("at") {
                        None => None,
                        Some(at) => Some(Timestamp::new(at.as_str()?).ok()?),
                    },
                });
            }
        }

        Some(state)
    }
}

impl Patch {
    /// The patch `input` spells, each aspect's field in it at a value the
    /// aspect takes, else the sentence the model is told; any other field
    /// is let go.
    fn from_input(input: &Map<String, Value>) -> Result<Self, String> {
        let mut patch = Self::default();

        for (set, aspect) in patch.0.iter_mut().zip(&ASPECTS) {
            if let Some(value) = input.get(aspect.field) {
                *set = Some(aspect.value(value).ok_or_else(|| {
                    format!(
                        "{TOOL} field \"{}\" has unsupported value {value}.",
                        aspect.field
                    )
                })?);
            }
        }

        Ok(patch)
    }

    fn to_value(self) -> Value {
        Value::Object(
            ASPECTS
                .iter()
                .zip(self.0)
                .filter_map(|(aspect, value)| Some((aspect.field.to_owned(), Value::from(value?))))
                .collect(),
        )
    }
}
