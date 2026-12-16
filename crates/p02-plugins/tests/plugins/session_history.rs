//! The session-history package through the host: its index, its search
//! and its read, over a character's session history.

use p02_contracts::{CommittedTurn, ContextItemKind, ToolCallResult};
use p02_core::{Timestamp, VisibleMessageRole};
use p02_plugins::{BeforeCallOutcome, PluginHost, ToolCallReport, Turn, session_history};
use serde_json::{Map, Value, json};
use std::sync::Arc;

use crate::storage::Storage;
use crate::support::{
    Enable, Gate, Scripted, Spec, builder, bundled_manifest, call, run_round, turn, turn_in,
};

const INDEX: &str = "session-index";

/// A host of session-history alone, under a budget of `timeout_ms`.
fn history_host(storage: &Arc<Storage>, timeout_ms: u64) -> PluginHost {
    builder(Arc::clone(storage) as _)
        .plugin(
            bundled_manifest("session-history", |manifest| {
                manifest["runtimePolicy"]["timeoutMs"] = json!(timeout_ms);
            }),
            Map::new(),
            session_history::create,
        )
        .activate()
        .unwrap()
}

async fn ask(host: &PluginHost, tool: &str, input: Value, turn: &Turn) -> ToolCallReport {
    run_round(host, vec![call("c1", tool, input)], turn)
        .await
        .remove(0)
}

fn output(report: &ToolCallReport) -> &Value {
    match &report.result {
        ToolCallResult::Accepted { output } => output,
        ToolCallResult::Rejected { reason, message } => panic!("{reason}: {message}"),
    }
}

fn refused(report: &ToolCallReport) -> (&str, &str) {
    match &report.result {
        ToolCallResult::Rejected { reason, message } => (reason, message),
        ToolCallResult::Accepted { output } => panic!("answered {output}"),
    }
}

/// The sessions a search found, sorted.
fn found(output: &Value) -> Vec<&str> {
    let mut sessions: Vec<&str> = output["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|view| view["sessionId"].as_str().unwrap())
        .collect();

    sessions.sort_unstable();
    sessions
}

fn matched(view: &Value) -> &Value {
    view["aroundMatch"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["matched"] == json!(true))
        .unwrap()
}

/// The numbers of the messages listed, `conv_1:message-13` being 13.
fn numbers(messages: &Value) -> Vec<u64> {
    messages
        .as_array()
        .unwrap()
        .iter()
        .map(|message| {
            let id = message["messageId"].as_str().unwrap();

            id.rsplit_once(":message-").unwrap().1.parse().unwrap()
        })
        .collect()
}

fn committed() -> CommittedTurn {
    CommittedTurn::new(Timestamp::new("2026-10-18T01:00:00.000Z").unwrap())
}

#[tokio::test]
async fn a_search_finds_what_the_model_cannot_see_and_counts_what_it_can() {
    let storage = Storage::new();
    let history = &storage.history;
    let long = format!("{} anchovy pizza {}", "a".repeat(300), "b".repeat(300));

    history.exchange(
        "chat.1",
        "The kraken surfaced near the pier.",
        "The kraken waved.",
    );
    history.exchange("chat.2", "Echoed kraken phrase.", "Echoed kraken phrase.");
    history.exchange("chat.3", "我们讨论了插件权限设计吗？", "讨论过。");
    history.exchange("chat.4", "Привет, как дела?", "Хорошо!");
    history.exchange("chat.5", &long, "Noted.");
    history.exchange("chat.7", "Call it foo bar, not C++.", "Fine.");
    history.exchange("chat.8", "The food was cold.", "Sorry.");
    history.exchange("chat.9", "ᲐᲑᲒ, in capitals.", "Mtavruli.");
    history.exchange("chat.10", "ΤΕΛΟΣ, the film said.", "The end.");
    history.say(
        "chat.6",
        VisibleMessageRole::User,
        "My locker code is zephyr77.",
    );
    history.say(
        "chat.6",
        VisibleMessageRole::User,
        "Is zephyr77 still my code?",
    );
    history.say(
        "chat.6",
        VisibleMessageRole::Character,
        "One moment, the phrase is glimmerwing.",
    );

    // What the model sees now: the person's line and its own interim reply.
    let seen = ["conv_1:message-20", "conv_1:message-21"];
    let now = turn_in("chat.6", "evt_6", &seen);
    let host = history_host(&storage, 5_000);
    let cases: [(&str, &[&str]); 13] = [
        ("kraken", &["chat.1", "chat.2"]),
        ("插件权限", &["chat.3"]),
        ("su", &["chat.1"]),
        ("ПР", &["chat.4"]),
        ("\"kraken\" OR pier*", &[]),
        ("zephyr77", &["chat.6"]),
        ("glimmerwing", &[]),
        ("anchovy", &["chat.5"]),
        ("foo-bar", &[]),
        ("c++", &["chat.7"]),
        (" foo ", &["chat.7"]),
        ("აბგ", &["chat.9"]),
        ("τελος", &["chat.10"]),
    ];
    let reports = run_round(
        &host,
        cases
            .iter()
            .map(|(query, _)| call("c1", "sessions.search", json!({"query": query})))
            .collect(),
        &now,
    )
    .await;
    let results: Vec<&Value> = reports.iter().map(output).collect();

    assert_eq!(
        results
            .iter()
            .map(|result| found(result))
            .collect::<Vec<_>>(),
        cases.map(|(_, sessions)| sessions.to_vec())
    );
    assert_eq!(results[0]["totalSessionsWithHits"], json!(2));
    // What the model already sees is never a hit, and is counted: nothing
    // of the kraken, its own line beside the hit on the locker code, and
    // the phrase only its interim reply holds, so that answer of no session
    // says the phrase is in front of it.
    assert_eq!(
        [0, 5, 6].map(|case| &results[case]["matchesInView"]),
        [&json!(0), &json!(1), &json!(1)]
    );

    let echoed = results[0]["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["sessionId"] == json!("chat.2"))
        .unwrap();

    assert_eq!(
        matched(echoed)["messageId"],
        json!("conv_1:message-4"),
        "the newest of equal hits"
    );
    assert_eq!(
        matched(&results[5]["sessions"][0])["text"],
        json!("My locker code is zephyr77.")
    );

    let pizza = matched(&results[7]["sessions"][0]);
    let text = pizza["text"].as_str().unwrap();
    let snippet = pizza["snippet"].as_str().unwrap();
    let at = snippet.find("anchovy").unwrap();

    assert_eq!(text.chars().count(), 200);
    assert!(text.ends_with("..."));
    assert_eq!(snippet.chars().count(), 160);
    assert!(
        snippet.starts_with("...a") && snippet.ends_with("b..."),
        "{snippet}"
    );
    assert!(snippet.contains("a anchovy pizza b"), "{snippet}");
    assert!(at.abs_diff(80) < 10, "{snippet}");
}

#[tokio::test]
async fn a_read_scrolls_a_session_by_anchor_shows_a_message_read_alone_whole_and_says_what_it_could_not_find()
 {
    let storage = Storage::new();
    let history = &storage.history;
    let story = "A very long story. ".repeat(200);

    for turn in 0..10 {
        let line = if turn == 6 {
            "Where did we put the anchovy pizza?".to_owned()
        } else {
            format!("Filler question {turn}.")
        };

        history.exchange("chat.1", &line, &format!("Filler answer {turn}."));
    }

    history.exchange("chat.1", "Tell me a story.", &story);

    let now = turn_in("chat.2", "evt_2", &[]);
    let host = history_host(&storage, 5_000);
    let view = ask(&host, "sessions.search", json!({"query": "anchovy"}), &now).await;
    let view = &output(&view)["sessions"][0];
    let around = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.1", "anchorMessageId": "conv_1:message-13", "window": 2.0}),
        &now,
    )
    .await;
    let latest = ask(&host, "sessions.read", json!({"sessionId": "chat.1"}), &now).await;
    let alone = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.1", "window": 1}),
        &now,
    )
    .await;
    let unknown = ask(&host, "sessions.read", json!({"sessionId": "nope"}), &now).await;
    let unanchored = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.1", "anchorMessageId": "conv_1:message-99"}),
        &now,
    )
    .await;

    assert_eq!(
        [
            numbers(&view["conversationStart"]),
            numbers(&view["aroundMatch"]),
            numbers(&view["conversationEnd"]),
        ],
        [vec![1, 2], vec![10, 11, 12, 13, 14, 15, 16], vec![21, 22]]
    );
    assert_eq!(
        numbers(&output(&around)["messages"]),
        [11, 12, 13, 14, 15],
        "a window written 2.0 is the whole number its contract admitted"
    );
    assert_eq!(
        (&output(&around)["hasBefore"], &output(&around)["hasAfter"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(
        numbers(&output(&latest)["messages"]),
        [15, 16, 17, 18, 19, 20, 21, 22]
    );
    assert_eq!(
        (&output(&latest)["hasBefore"], &output(&latest)["hasAfter"]),
        (&json!(true), &json!(false))
    );
    assert!(
        output(&latest)["messages"][7]["text"]
            .as_str()
            .unwrap()
            .ends_with("...")
    );
    assert_eq!(numbers(&output(&alone)["messages"]), [22]);
    assert_eq!(output(&alone)["messages"][0]["text"], json!(story.trim()));
    assert_eq!(
        refused(&unknown),
        ("session_not_found", "You have no conversation \"nope\".")
    );
    assert_eq!(
        refused(&unanchored),
        (
            "message_not_found",
            "There is no message \"conv_1:message-99\" in conversation \"chat.1\"."
        )
    );

    let hidden = "/home/someone/.project02/character-data/mira/turn-log/chat.1/raw-events.jsonl";

    history.fail(&format!("permission denied: {hidden}"));

    let failed = ask(&host, "sessions.read", json!({"sessionId": "chat.1"}), &now).await;
    let seen = serde_json::to_string(&(&failed.result, &failed.evidence)).unwrap();

    assert_eq!(refused(&failed).0, "session_history_read_failed");
    assert!(!seen.contains("/home/someone"), "{seen}");
}

#[tokio::test]
async fn with_session_history_on_the_trusted_notes_carry_its_recall_guidance() {
    let storage = Storage::new();
    let guided = history_host(&storage, 5_000)
        .before_role_model_call(&turn())
        .await;
    let unguided = builder(Storage::new())
        .enable(
            &Spec::new("other"),
            Arc::new(Scripted::answering(ContextItemKind::RuntimeNote, 1)),
        )
        .activate()
        .unwrap()
        .before_role_model_call(&turn())
        .await;
    let guidance = |outcome: &BeforeCallOutcome| match outcome {
        BeforeCallOutcome::Prepared(prepared) => prepared
            .runtime_notes
            .iter()
            .any(|note| note.text().contains("sessions.search")),
        BeforeCallOutcome::Rejected(rejection) => panic!("rejected: {rejection:?}"),
    };

    assert!(guidance(&guided));
    assert!(!guidance(&unguided));
}

#[tokio::test]
async fn the_index_holds_what_the_history_committed_and_is_rebuilt_from_it() {
    let storage = Storage::new();
    let opener = storage.opener("session-history");
    let kraken = async |host: &PluginHost| {
        let elsewhere = turn_in("chat.9", "evt_9", &[]);
        let report = ask(
            host,
            "sessions.search",
            json!({"query": "kraken"}),
            &elsewhere,
        )
        .await;

        found(output(&report))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };

    storage
        .history
        .exchange("chat.1", "The kraken surfaced.", "Noted.");
    storage
        .history
        .exchange("chat.3", "The kraken slept.", "Hush.");

    let host = history_host(&storage, 5_000);
    let indexed = host.after_turn_committed(&turn(), &committed()).await;

    assert_eq!(
        indexed.evidence[0].summary(),
        "Caught the session index up to the committed turn."
    );
    assert_eq!(opener.opened(), 1, "the index opened once, and stays open");
    assert_eq!(kraken(&host).await, ["chat.1", "chat.3"]);
    assert_eq!(opener.opened(), 1);

    storage
        .history
        .exchange("chat.2", "The kraken dove.", "Gone.");
    storage.history.shrink("chat.1", 0);
    storage.history.forget("chat.3");
    assert_eq!(
        kraken(&host).await,
        ["chat.2"],
        "a log that shrank is read again from its start, and a session the history no longer \
         lists is forgotten"
    );
    drop(host);

    let version = opener.version(INDEX);

    opener.stamp_version(INDEX, 99);
    assert_eq!(kraken(&history_host(&storage, 5_000)).await, ["chat.2"]);
    assert_eq!(
        opener.version(INDEX),
        version,
        "rebuilt at the plugin's version"
    );

    let off = Storage::new();
    let without = builder(Arc::clone(&off) as _)
        .enable(
            &Spec {
                declared: json!(["after_turn_committed"]),
                ..Spec::new("other")
            },
            Arc::new(Scripted::default()),
        )
        .activate()
        .unwrap();

    off.history
        .exchange("chat.1", "The kraken surfaced.", "Noted.");
    without.after_turn_committed(&turn(), &committed()).await;
    assert_eq!(
        off.opener("session-history").opened(),
        0,
        "with the plugin off, nothing is kept"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_catch_up_stopped_with_its_hook_goes_on_where_it_stopped() {
    let storage = Storage::new();
    let gate = Arc::new(Gate::default());

    for line in ["One.", "Two.", "Three.", "Four.", "Five."] {
        storage
            .history
            .say("chat.1", VisibleMessageRole::User, line);
    }

    storage
        .history
        .say("chat.1", VisibleMessageRole::Character, "A dolphin!");
    storage.history.serve_at_most(1);
    storage.history.hold_after(2, Arc::clone(&gate));

    // The budget is what the held read runs out of; the reads after the
    // gate opens are in memory, and the budget gives them room on a loaded
    // machine, where a short one cut the catch-up a second time.
    let host = history_host(&storage, 3_000);
    let dolphin = json!({"query": "dolphin"});
    let stopped = ask(&host, "sessions.search", dolphin.clone(), &turn()).await;

    assert_eq!(refused(&stopped).0, "handler_timeout");

    gate.open();

    let resumed = ask(
        &host,
        "sessions.search",
        dolphin,
        &turn_in("chat.2", "evt_2", &[]),
    )
    .await;

    assert_eq!(found(output(&resumed)), ["chat.1"]);
    assert_eq!(
        storage
            .history
            .reads()
            .iter()
            .map(|(_, cursor)| cursor.as_deref())
            .collect::<Vec<_>>(),
        [
            None,
            Some("1"),
            Some("2"),
            Some("3"),
            Some("4"),
            Some("5"),
            Some("6")
        ],
        "each slice read once, from where the last one ended"
    );
}

#[tokio::test]
async fn a_full_search_and_a_read_alone_of_four_or_at_its_widest_over_long_four_byte_text_stay_inside_the_json_limits()
 {
    let storage = Storage::new();
    let wide = "\u{1f600}".repeat(300);
    let speaker = "\u{1f600}".repeat(100);
    let say = |session: &str, text: &str| {
        storage
            .history
            .say_as(session, VisibleMessageRole::User, &speaker, text)
    };

    for session in 1..=5 {
        let session = format!("chat.{session}");

        for at in 0..11 {
            let text = if at == 5 {
                format!("needle {wide}")
            } else {
                wide.clone()
            };

            say(&session, &text);
        }
    }

    let long: Vec<String> = (0..31).map(|_| say("chat.6", &wide.repeat(15))).collect();
    let now = turn_in("chat.9", "evt_9", &[]);
    let host = history_host(&storage, 5_000);
    let report = ask(
        &host,
        "sessions.search",
        json!({"query": "needle", "sessionLimit": 5}),
        &now,
    )
    .await;
    let widest = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.6", "anchorMessageId": long[15], "window": 15}),
        &now,
    )
    .await;
    let four = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.6", "window": 4}),
        &now,
    )
    .await;
    let alone = ask(
        &host,
        "sessions.read",
        json!({"sessionId": "chat.6", "window": 1}),
        &now,
    )
    .await;
    let views = output(&report)["sessions"].as_array().unwrap();

    assert_eq!(views.len(), 5);
    assert!(
        views
            .iter()
            .all(|view| view["aroundMatch"].as_array().unwrap().len() == 7)
    );
    assert_eq!(output(&widest)["messages"].as_array().unwrap().len(), 31);
    assert_eq!(output(&four)["messages"].as_array().unwrap().len(), 4);
    assert!(
        output(&alone)["messages"][0]["text"]
            .as_str()
            .unwrap()
            .ends_with("...")
    );
}
