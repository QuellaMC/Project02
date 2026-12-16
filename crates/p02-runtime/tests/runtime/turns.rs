//! A message through the turn: what it records, in the order the gate
//! admits it, and what it announces.

use std::sync::{Arc, Mutex};

use p02_contracts::{ChatMessage, ModelOutput, ToolCallOutcome};
use p02_core::{Member, VisibleText};
use p02_runtime::{CompletedTurn, Delivery, Progress, Taken};
use p02_store::{RecordBody, RecordKind};
use serde_json::{Value, json};

use crate::support::{Chat, Fixed, Round, Toy, reply, stamp, told, written};

const RECEIVED: RecordKind = RecordKind::RuntimeEventReceived;
const COMMITTED: RecordKind = RecordKind::VisibleMessageCommitted;
const ROUND: RecordKind = RecordKind::RoleModelRound;
const STARTED: RecordKind = RecordKind::ToolCallStarted;
const FINISHED: RecordKind = RecordKind::ToolCallFinished;
const COMPLETED: RecordKind = RecordKind::RuntimeTurnCompleted;

fn texts(turn: &CompletedTurn) -> Vec<&str> {
    turn.messages
        .iter()
        .map(|message| message.text.as_str())
        .collect()
}

#[tokio::test]
async fn a_first_line_lands_in_order_and_its_round_is_announced_as_it_runs() {
    let mut chat = Chat::new(&[]);

    chat.model.script([Round::says(reply(&["Hello."]))]);

    let Chat {
        world,
        log,
        model,
        host,
        board,
        ..
    } = &mut chat;
    let message = board.post(
        Member::local_user(),
        "Sam",
        &VisibleText::normalize("Hello?").unwrap(),
    );
    let heard = Mutex::new(Vec::new());
    let delivery = log
        .as_mut()
        .unwrap()
        .take(
            Taken {
                message,
                written: None,
                source: stamp("web"),
                client_message_id: stamp("hello"),
            },
            &mut Fixed { model, host, board },
            &|progress: Progress| {
                let on_disk = world
                    .records(1)
                    .iter()
                    .filter(|record| record.kind() == COMMITTED)
                    .count();
                let asked = model.asked.lock().unwrap().len();

                heard.lock().unwrap().push((progress, asked, on_disk));
            },
        )
        .await;
    let heard = heard.into_inner().unwrap();
    let (progress, moments): (Vec<Progress>, Vec<(usize, usize)>) = heard
        .into_iter()
        .map(|(progress, asked, on_disk)| (progress, (asked, on_disk)))
        .unzip();

    assert_eq!(told(&progress), ["round_began", "round_ended"]);
    assert_eq!(moments, [(0, 1), (1, 2)]);

    let Delivery::Completed(turn) = delivery else {
        panic!("{delivery:?}");
    };

    assert_eq!(texts(&turn), ["Hello?", "Hello."]);
    assert_eq!(turn.post_commit_failures, Vec::<String>::new());
    assert_eq!(
        chat.kinds(1),
        [RECEIVED, COMMITTED, ROUND, COMMITTED, COMPLETED]
    );
}

/// A round of tool calls starts each in the model's order, finishes each as
/// its plugin answered or, for a tool the turn never offered, as the
/// refusal of it, shows the model the results in its next round, and
/// announces them, once the round that called them ended and before the
/// next begins.
#[tokio::test]
async fn a_tool_round_runs_its_calls_in_order_and_shows_the_model_their_results() {
    let notes = Toy::new("notes")
        .access(json!({"model_input": "write"}))
        .tool("notes.add", |call| ToolCallOutcome::Accepted {
            output: json!({"added": call.input()["note"]}),
            evidence: Vec::new(),
        });
    let mut chat = Chat::new(&[Arc::new(notes)]);

    chat.model.script([
        Round::says(ModelOutput {
            tool_calls: vec![
                written("notes.add", json!({"note": "tea"})),
                written("notes.burn", json!({"note": "all"})),
                written("notes.add", json!({"note": "cake"})),
            ],
            text: Some("Noting both.".to_owned()),
        }),
        Round::says(reply(&["Noted."])),
    ]);

    let Delivery::Completed(turn) = chat.say("Remember tea and cake.", "notes").await else {
        panic!("the turn completes");
    };
    let records = chat.records(1);
    let started: Vec<String> = records
        .iter()
        .filter_map(|record| match record.body() {
            RecordBody::ToolCallStarted(call) => Some(call.tool_input()["note"].to_string()),
            _ => None,
        })
        .collect();
    let finished: Vec<String> = records
        .iter()
        .filter_map(|record| match record.body() {
            RecordBody::ToolCallFinished(call) => Some(call.tool_plugin_id().to_string()),
            _ => None,
        })
        .collect();
    let asked = chat.model.asked.lock().unwrap();
    let shown: Vec<Value> = asked[1]
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { content, .. } => Some(serde_json::from_str(content).unwrap()),
            _ => None,
        })
        .collect();

    assert_eq!(texts(&turn), ["Remember tea and cake.", "Noted."]);
    assert_eq!(
        chat.kinds(1),
        [
            RECEIVED, COMMITTED, ROUND, STARTED, STARTED, STARTED, FINISHED, FINISHED, FINISHED,
            ROUND, COMMITTED, COMPLETED
        ]
    );
    assert_eq!(started, [r#""tea""#, r#""all""#, r#""cake""#]);
    assert_eq!(finished, ["notes", "undeclared.notes.burn", "notes"]);
    assert_eq!(
        shown,
        [
            json!({"status": "accepted", "pluginId": "notes", "toolName": "notes.add", "output": {"added": "tea"}}),
            json!({
                "status": "rejected",
                "pluginId": "undeclared.notes.burn",
                "toolName": "notes.burn",
                "reason": "tool_not_declared",
                "message": "Tool \"notes.burn\" is not declared for this turn.",
            }),
            json!({"status": "accepted", "pluginId": "notes", "toolName": "notes.add", "output": {"added": "cake"}}),
        ]
    );
    assert_eq!(
        chat.heard.take(),
        [
            "round_began",
            "round_ended",
            "tool_calls_requested 1 notes.add notes.burn notes.add",
            "tool_call_completed 1 notes.add accepted",
            "tool_call_completed 1 notes.burn rejected",
            "tool_call_completed 1 notes.add accepted",
            "round_began",
            "round_ended",
        ]
    );
}
