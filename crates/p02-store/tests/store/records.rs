//! Session logs written by hand, apart from the encoder: what a valid log
//! holds, spelled out, reads back and re-encodes to the same bytes; a
//! record is taken as it was written, and one that fits no turn is skipped
//! and named.

use std::path::PathBuf;

use p02_contracts::{DecisionResult, Rang};
use p02_core::{ClientStamp, Timestamp};
use p02_store::{EventReceived, LogRecord, RecordBody, SessionLog};

use crate::support::{World, lines_of, session};

/// Sam writes German, which Mira reads in English: the event keeps what he
/// wrote.
const TEA_RECEIVED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"runtime_event_received","payloadSummary":{"rawInput":" Tee? ","normalizedCurrentUserMessage":"Tee?"}}"#;
/// Sam's line as Mira read it, what he wrote beside it, sent half a minute
/// before the turn that took it began.
const TEA_ASKED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"visible_message_committed","visibleMessageIds":["mira.1:message-1"],"visibleMessage":{"id":"mira.1:message-1","role":"user","speakerId":"local-user","speakerName":"Sam","text":"Tea?","sentAt":"2026-10-21T08:59:30.000Z"},"written":"Tee?","source":"web","clientMessageId":"tea"}"#;
const TEA_ROUND_1: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"role_model_round","round":1,"output":{"toolCalls":[{"name":"character_state.patch","input":{"mood":"warm"}}],"text":"Checking."},"finishReason":"tool_calls","usage":{"promptTokens":1200,"completionTokens":14},"parsedRoleModelDecisionSnapshot":{"result":{"status":"accepted","decision":{"toolCalls":[{"name":"character_state.patch","input":{"mood":"warm"}}],"text":"Checking."}}}}"#;
const TEA_CALLED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"tool_call_started","round":1,"toolCallId":"evt_1.trace_1.round-1.1.character_state.patch","toolName":"character_state.patch","toolPluginId":"character-state","toolInput":{"mood":"warm"}}"#;
const TEA_ANSWERED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"tool_call_finished","round":1,"toolCallId":"evt_1.trace_1.round-1.1.character_state.patch","toolName":"character_state.patch","toolPluginId":"character-state","toolResult":{"status":"accepted","output":{"mood":"warm"}},"runtimePluginEvidence":[{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","pluginId":"character-state","evidenceKind":"tool_invocation","status":"accepted","summary":"Mood set.","redactionLabels":[]}]}"#;
const TEA_ROUND_2: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"role_model_round","round":2,"output":{"toolCalls":[],"text":"Tea, always."},"finishReason":"stop","usage":{"promptTokens":1260,"completionTokens":4},"parsedRoleModelDecisionSnapshot":{"result":{"status":"accepted","decision":{"toolCalls":[{"name":"visible_reply","input":{"text":"Tea, always."}}]}}}}"#;
/// Mira's reply, with the same words in Sam's German beside it.
const TEA_REPLIED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"visible_message_committed","visibleMessageIds":["mira.1:message-2"],"visibleMessage":{"id":"mira.1:message-2","role":"character","speakerId":"mira","speakerName":"Mira","text":"Tea, always.","sentAt":"2026-10-21T09:00:04.000Z"},"translation":"Tee, immer.","app":"messages","round":2}"#;
const TEA_COMPLETED: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"runtime_turn_completed","status":"completed","visibleMessageIds":["mira.1:message-1","mira.1:message-2"],"toolCallIds":["evt_1.trace_1.round-1.1.character_state.patch"],"round":2,"commitValidation":{"result":{"status":"accepted","acceptedVisibleReplyText":"Tea, always."}}}"#;
const TEA_AFTER: &str = r#"{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","kind":"after_turn_committed","status":"completed_with_failures","runtimePluginEvidence":[{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","pluginId":"mem0","evidenceKind":"after_turn_committed","status":"degraded","summary":"Not queued.","redactionLabels":[]}]}"#;
const BLANK_RECEIVED: &str = r#"{"eventId":"evt_2","traceId":"trace_2","createdAt":"2026-10-21T09:01:00.000Z","kind":"runtime_event_received","payloadSummary":{"rawInput":" \t\n "}}"#;
const BLANK_REFUSED: &str = r#"{"eventId":"evt_2","traceId":"trace_2","createdAt":"2026-10-21T09:01:00.000Z","kind":"runtime_turn_rejected","reason":"input_validation_rejected","message":"Provide a non-empty message."}"#;
const FAILED_RECEIVED: &str = r#"{"eventId":"evt_3","traceId":"trace_3","createdAt":"2026-10-21T09:02:00.000Z","kind":"runtime_event_received","payloadSummary":{"rawInput":"Still there?","normalizedCurrentUserMessage":"Still there?"}}"#;
const FAILED_ASKED: &str = r#"{"eventId":"evt_3","traceId":"trace_3","createdAt":"2026-10-21T09:02:00.000Z","kind":"visible_message_committed","visibleMessageIds":["mira.1:message-4"],"visibleMessage":{"id":"mira.1:message-4","role":"user","speakerId":"local-user","speakerName":"Sam","text":"Still there?","sentAt":"2026-10-21T09:02:00.000Z"},"source":"web","clientMessageId":"still"}"#;
const FAILED_ROUND: &str = r#"{"eventId":"evt_3","traceId":"trace_3","createdAt":"2026-10-21T09:02:00.000Z","kind":"role_model_round","round":1,"failure":{"code":"http_error","message":"The provider answered 503.","status":503},"parsedRoleModelDecisionSnapshot":{"result":{"status":"rejected","rejection":{"reason":"provider_error","details":"The provider answered 503."}}}}"#;
const FAILED_REJECTED: &str = r#"{"eventId":"evt_3","traceId":"trace_3","createdAt":"2026-10-21T09:02:00.000Z","kind":"runtime_turn_rejected","reason":"provider_error","message":"The provider answered 503.","visibleMessageIds":["mira.1:message-4"],"round":1}"#;
const MOMENT_RECEIVED: &str = r#"{"eventId":"evt_4","traceId":"trace_4","createdAt":"2026-10-21T09:03:00.000Z","kind":"runtime_event_received","occasion":"moment"}"#;
const MOMENT_THOUGHT: &str = r#"{"eventId":"evt_4","traceId":"trace_4","createdAt":"2026-10-21T09:03:00.000Z","kind":"role_model_round","round":1,"output":{"toolCalls":[],"text":"I wonder if Sam found the keys."},"finishReason":"stop","parsedRoleModelDecisionSnapshot":{"result":{"status":"accepted","decision":{"toolCalls":[],"text":"I wonder if Sam found the keys."}}}}"#;
const MOMENT_COMPLETED: &str = r#"{"eventId":"evt_4","traceId":"trace_4","createdAt":"2026-10-21T09:03:00.000Z","kind":"runtime_turn_completed","status":"completed","round":1,"commitValidation":{"result":{"status":"accepted"}}}"#;
/// A moment of Mira's own that her phone's ringing began.
const RINGING_RECEIVED: &str = r#"{"eventId":"evt_6","traceId":"trace_6","createdAt":"2026-10-22T07:00:01.000Z","kind":"runtime_event_received","occasion":"moment","rang":[{"app":"Clock","title":"Alarm","body":"Wake Sam","at":"2026-10-22T07:00:00.000Z"},{"app":"Clock","title":"Timer","at":"2026-10-22T07:00:00.500Z"}]}"#;
/// The continuation of the first segment, carrying its first turn as the
/// model replays it.
const CONTINUED: &str = r#"{"eventId":"evt_5","traceId":"trace_5","createdAt":"2026-10-21T09:05:00.000Z","kind":"session_continued","sessionContinuation":{"sessionId":"mira.2","continuedFrom":{"sessionId":"mira.1","lastEventId":"evt_4"},"summary":"They talked about tea.","summarizedTurnCount":1,"carriedTurns":[{"eventId":"evt_1","traceId":"trace_1","createdAt":"2026-10-21T09:00:00.000Z","userMessage":{"id":"mira.1:message-1","role":"user","speakerId":"local-user","speakerName":"Sam","text":"Tea?","sentAt":"2026-10-21T08:59:30.000Z"},"source":"web","written":"Tee?","toolRounds":[{"round":1,"text":"Checking.","interimReplies":[],"toolCalls":[{"toolCallId":"evt_1.trace_1.round-1.1.character_state.patch","pluginId":"character-state","toolName":"character_state.patch","input":{"mood":"warm"},"result":{"status":"accepted","output":{"mood":"warm"}}}]}],"finalReplies":[{"id":"mira.1:message-2","role":"character","speakerId":"mira","speakerName":"Mira","text":"Tea, always.","sentAt":"2026-10-21T09:00:04.000Z"}]}],"summarizer":{"status":"fallback","reason":"The provider has no model to ask."}}}"#;

/// The first segment: a turn with a tool round and the plugins' work after
/// it, a blank text refused as no line, a turn whose provider failed, and a
/// moment of Mira's own that ended in a thought.
const FIRST_SEGMENT: [&str; 18] = [
    TEA_RECEIVED,
    TEA_ASKED,
    TEA_ROUND_1,
    TEA_CALLED,
    TEA_ANSWERED,
    TEA_ROUND_2,
    TEA_REPLIED,
    TEA_COMPLETED,
    TEA_AFTER,
    BLANK_RECEIVED,
    BLANK_REFUSED,
    FAILED_RECEIVED,
    FAILED_ASKED,
    FAILED_ROUND,
    FAILED_REJECTED,
    MOMENT_RECEIVED,
    MOMENT_THOUGHT,
    MOMENT_COMPLETED,
];

/// Both sessions of Mira's turn log in `world`, written by hand: the
/// first, then its continuation.
fn written_by_hand(world: &World) -> [(SessionLog, PathBuf); 2] {
    world.data.create_session().unwrap().release();

    let second = world.data.continue_session(&world.segment(1)).unwrap();

    assert_eq!(second.session_id(), &session("mira.2"));
    second.release();

    [(1, FIRST_SEGMENT.as_slice()), (2, &[CONTINUED])].map(|(segment, lines)| {
        let log = world.log(segment);
        let path = world.path_of(log.session_id());

        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        (log, path)
    })
}

#[test]
fn a_log_written_by_hand_reads_back_and_re_encodes_to_its_own_bytes() {
    let world = World::new();

    for (log, path) in written_by_hand(&world) {
        let replay = log.read().unwrap();
        let encoded: Vec<String> = replay.records().iter().map(LogRecord::to_line).collect();

        assert_eq!(encoded, lines_of(&path));
        assert!(replay.skipped_lines().is_empty());
    }
}

/// The person's words beside a line she read in her own language are its
/// turn's as the history holds it, and are carried with the turn into the
/// session that continues it.
#[test]
fn what_the_person_wrote_is_its_turn_s_and_survives_a_continued_session() {
    let world = World::new();
    let written: Vec<Option<String>> = written_by_hand(&world)
        .iter()
        .map(|(log, _)| {
            log.read().unwrap().history().turns[0]
                .written
                .as_ref()
                .map(ToString::to_string)
        })
        .collect();

    assert_eq!(written, [Some("Tee?".to_owned()), Some("Tee?".to_owned())]);
}

/// A moment's event keeps what rang on her phone, and one that says nothing
/// of it, as every moment was recorded before her phone could ring, is a
/// moment in which nothing rang; each writes back to its own bytes.
#[test]
fn a_moment_s_event_keeps_what_rang_and_an_earlier_one_rang_nothing() {
    let rang = |title: &str, body: Option<&str>, at: &str| Rang {
        app: "Clock".to_owned(),
        title: title.to_owned(),
        body: body.map(str::to_owned),
        at: Timestamp::new(at).unwrap(),
    };

    for (line, rang) in [
        (MOMENT_RECEIVED, Vec::new()),
        (
            RINGING_RECEIVED,
            vec![
                rang("Alarm", Some("Wake Sam"), "2026-10-22T07:00:00.000Z"),
                rang("Timer", None, "2026-10-22T07:00:00.500Z"),
            ],
        ),
    ] {
        let record = LogRecord::from_line(line.as_bytes()).unwrap();

        assert_eq!(
            record.body(),
            &RecordBody::EventReceived(EventReceived::Moment(rang))
        );
        assert_eq!(record.to_line(), line);
    }
}

/// A record is read as it was written: a field this build does not know
/// is ignored, a round keeps the verdict it recorded, and no record is held
/// to the order or the agreement of the records before it.
#[test]
fn a_record_is_taken_as_written_whatever_the_records_before_it_say() {
    let world = World::new();
    let log = world.log(1);
    let lines = [
        TEA_RECEIVED.to_owned(),
        // A round before the line, its verdict other than its output reads
        // as.
        replace(
            TEA_ROUND_1,
            r#""text":"Checking."}}}}"#,
            r#""text":"Something else."}}}}"#,
        ),
        replace(
            TEA_ASKED,
            r#""source":"web""#,
            r#""source":"web","mood":"warm""#,
        ),
        // A reply its round never said, and an ending naming other messages.
        replace(TEA_REPLIED, "Tea, always.", "Coffee."),
        replace(TEA_COMPLETED, r#""mira.1:message-1","#, ""),
        BLANK_RECEIVED.to_owned(),
        // The line submitted as "tea" committed a second time.
        second(TEA_ASKED).replace("message-1", "message-3"),
    ];

    world.data.create_session().unwrap().release();
    std::fs::write(world.path_of(log.session_id()), lines.join("\n") + "\n").unwrap();

    let replay = log.read().unwrap();
    let RecordBody::ModelRound(round) = replay.records()[1].body() else {
        panic!("{:?}", replay.records()[1]);
    };
    let DecisionResult::Accepted { decision } = round.result() else {
        panic!("{round:?}");
    };

    assert!(replay.skipped_lines().is_empty());
    assert_eq!(replay.records().len(), lines.len());
    assert_eq!(decision.text(), Some("Something else."));
    assert_eq!(replay.records()[2].to_line(), TEA_ASKED);
    assert_eq!(
        replay.user_lines()[&ClientStamp::new("tea").unwrap()].to_string(),
        "mira.1:message-1"
    );
}

/// A record whose turn never started, a continuation after the session
/// began, and a message whose number does not climb fit no turn: each is
/// skipped and named, and the session reads without it.
#[test]
fn a_record_that_fits_no_turn_is_skipped_and_named_and_the_session_reads() {
    let world = World::new();
    let log = world.log(1);
    let lines = [
        TEA_ASKED.to_owned(),
        BLANK_RECEIVED.to_owned(),
        BLANK_REFUSED.to_owned(),
        CONTINUED.to_owned(),
        TEA_RECEIVED.to_owned(),
        TEA_ASKED.to_owned(),
        second(TEA_ASKED),
    ];

    world.data.create_session().unwrap().release();
    std::fs::write(world.path_of(log.session_id()), lines.join("\n") + "\n").unwrap();

    let replay = log.read().unwrap();

    assert_eq!(replay.skipped_lines().numbers(), [1, 4, 7]);
    assert_eq!(
        replay
            .records()
            .iter()
            .map(LogRecord::to_line)
            .collect::<Vec<_>>(),
        [BLANK_RECEIVED, BLANK_REFUSED, TEA_RECEIVED, TEA_ASKED]
    );
    assert_eq!(replay.session().messages().len(), 1);
    assert_eq!(replay.skipped_lines().to_string(), "lines 1, 4, 7");
}

/// `line` with the first `from` in it made `to`; `from` must be there.
fn replace(line: &str, from: &str, to: &str) -> String {
    assert!(line.contains(from), "{from}");
    line.replacen(from, to, 1)
}

/// A record of the first turn, made the second turn's: its event and trace,
/// a minute later.
fn second(line: &str) -> String {
    line.replace("evt_1", "evt_2")
        .replace("trace_1", "trace_2")
        .replace("09:00:00", "09:01:00")
}
