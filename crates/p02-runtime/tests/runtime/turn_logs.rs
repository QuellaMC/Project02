//! What closing a turn log lets go.

use p02_runtime::TurnLog;

use crate::support::{Chat, mira};

/// Closing a turn log lets its lease go, so it opens again.
#[tokio::test]
async fn closing_a_turn_log_lets_it_open_again() {
    let mut chat = Chat::new(&[]);
    let refused = TurnLog::open(&chat.world.home, mira()).unwrap_err();

    assert_eq!(refused.code(), "session_busy");
    assert_eq!(chat.reopen().await, None);
}
