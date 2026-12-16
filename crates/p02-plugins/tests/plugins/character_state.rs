//! The character-state package over Mira's data.

use std::time::Duration;

use p02_contracts::{CharacterStorage, EvidenceStatus};
use p02_core::Timestamp;
use p02_plugins::PluginHost;
use serde_json::{Value, json};

use crate::home::MiraHome;
use crate::support::{ask, id, prepared, turn};

const PLUGIN: &str = "character-state";

fn state_host(home: &MiraHome) -> PluginHost {
    home.host(&[(PLUGIN, json!({}))])
}

/// The runtime notes the plugin hands the next model call.
async fn notes(host: &PluginHost) -> Vec<String> {
    prepared(host.before_role_model_call(&turn()).await)
        .runtime_notes
        .iter()
        .map(|note| note.text().to_owned())
        .collect()
}

/// Appends `line` to her log, as a build wrote it.
fn append(home: &MiraHome, line: &Value) {
    let backend = home.data().file_store(&id(PLUGIN));
    let mut files = backend
        .lease(std::time::Instant::now() + Duration::from_secs(5))
        .unwrap();

    files.append_jsonl("events.jsonl", line).unwrap();
}

#[tokio::test]
async fn she_is_told_only_what_she_noted_of_herself_and_when() {
    let home = MiraHome::new();
    let host = state_host(&home);
    let earlier = Timestamp::from_unix_millis(Timestamp::now().unix_millis() - 210 * 60_000);
    let nothing: [&str; 0] = [];

    assert_eq!(notes(&host).await, nothing);

    append(
        &home,
        &json!({
            "eventId": "evt_1",
            "callId": "p1",
            "at": earlier,
            "input": {"attention": "focused"},
            "before": {},
            "after": {"attention": "focused"},
        }),
    );
    ask(
        &host,
        "character_state.patch",
        json!({"mood": "curious"}),
        &turn(),
    )
    .await;

    assert_eq!(
        notes(&host).await,
        [
            "You last noted how you felt, just now: \"curious\". You last noted where your \
             attention was, 3 hours ago: \"focused\"."
        ]
    );
}

/// Her state once also held her energy, what she was doing and how much
/// she wanted company, and a line had no time: what a line kept then says
/// of her mood and her attention stands, told without when, and the rest is
/// let go without a word.
#[tokio::test]
async fn a_line_kept_while_her_state_held_more_reads_as_her_mood_and_attention() {
    let home = MiraHome::new();
    let host = state_host(&home);
    let kept = |mood: &str, energy: &str, attention: &str| {
        json!({
            "mood": mood,
            "energy": energy,
            "attention": attention,
            "currentActivity": "idle",
            "socialOrientation": "open",
        })
    };

    append(
        &home,
        &json!({
            "eventId": "evt_1",
            "callId": "p1",
            "input": {"mood": "tired", "energy": "low", "attention": "distracted"},
            "before": kept("steady", "medium", "present"),
            "after": kept("tired", "low", "distracted"),
        }),
    );

    let prepared = prepared(host.before_role_model_call(&turn()).await);
    let noted = prepared
        .evidence
        .iter()
        .find(|evidence| evidence.plugin_id().as_str() == PLUGIN)
        .unwrap();

    assert_eq!(
        prepared.runtime_notes[0].text(),
        "You last noted how you felt: \"tired\". You last noted where your attention was: \
         \"distracted\"."
    );
    assert_eq!(noted.status(), EvidenceStatus::Accepted);
}
