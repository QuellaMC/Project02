//! What a turn log takes as it opens, and lets go as it closes.

use p02_runtime::{Delivery, TurnLog};
use p02_store::StorageError;

use crate::support::{Chat, Round, mira, reply, session};

/// Closing a turn log lets its lease go, so it opens again.
#[tokio::test]
async fn closing_a_turn_log_lets_it_open_again() {
    let mut chat = Chat::new(&[]);
    let refused = TurnLog::open(&chat.world.home, mira()).unwrap_err();

    assert!(matches!(refused, StorageError::Busy { .. }), "{refused}");
    assert_eq!(chat.reopen().await, None);
}

/// A continued session whose only line cannot be read is no rotation's
/// leftover: it opens, the skip is said, and the next line is taken.
#[tokio::test]
async fn a_continued_session_whose_only_line_cannot_be_read_opens_and_says_so() {
    let mut chat = Chat::new(&[]);

    assert_eq!(chat.log.take().unwrap().close().await, None);
    chat.world
        .data()
        .continue_session(&session(1))
        .unwrap()
        .release();
    std::fs::write(chat.log(2), "not a record\n").unwrap();
    chat.log = Some(chat.world.open());
    chat.model.script([Round::says(reply(&["Here."]))]);

    assert_eq!(
        chat.log.as_ref().unwrap().skipped(),
        Some("Skipped what could not be read, line 1 of session mira.2; the rest was read.")
    );
    assert!(matches!(
        chat.say("Still there?", "there").await,
        Delivery::Completed(_)
    ));
}
