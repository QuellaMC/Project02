//! The home's sign-in to a ChatGPT plan, `chatgpt-sign-in.json`: the tokens
//! OpenAI gave for it, written whole and owner-only by the daemon serving
//! the home, one write at a time, and read forgivingly.

use std::fmt;
use std::path::PathBuf;

use p02_shared::{json_document, remove_file, write_file_atomically};
use serde::{Deserialize, Serialize};

use crate::error::StorageError;
use crate::home::Home;
use crate::jsonl::read_if_present;
use crate::layout::CHATGPT_SIGN_IN_FILE;

/// The tokens of a sign-in to a ChatGPT plan and whose they are: what a
/// request on the plan carries, and what keeps it fresh. Its `Debug` shows
/// none of the tokens.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatgptTokens {
    pub access_token: String,
    /// Traded once for new tokens: OpenAI replaces it each time and
    /// refuses the old one.
    pub refresh_token: String,
    #[serde(default)]
    pub id_token: String,
    /// The ChatGPT account the requests are made on.
    pub account_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The plan, such as `free`, `plus` or `pro`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// When the access token stops working, in milliseconds since the Unix
    /// epoch.
    pub expires_at: i64,
}

impl fmt::Debug for ChatgptTokens {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ChatgptTokens")
            .field("email", &self.email)
            .field("plan", &self.plan)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

impl Home {
    /// The home's sign-in to a ChatGPT plan as its file keeps it; none when
    /// there is no file.
    pub fn chatgpt_sign_in(&self) -> Result<Option<ChatgptTokens>, StorageError> {
        let path = self.chatgpt_sign_in_path();
        let Some(content) = read_if_present(&path)? else {
            return Ok(None);
        };

        // What the file holds is never repeated, not even in a refusal.
        serde_json::from_slice(&content)
            .map(Some)
            .map_err(|_| StorageError::MalformedSignIn { path })
    }

    /// Keeps `tokens` as the home's sign-in, in place of the one before,
    /// whole and owner-only. Only the daemon serving the home writes it, one
    /// write at a time. A folder not yet a home is made one first, as
    /// anything kept there makes it.
    pub fn keep_chatgpt_sign_in(&self, tokens: &ChatgptTokens) -> Result<(), StorageError> {
        self.ensure()?;

        let path = self.chatgpt_sign_in_path();

        write_file_atomically(&path, &json_document(tokens)).map_err(StorageError::write(&path))
    }

    /// Lets the home's sign-in go: its file is removed, and none there is
    /// no failure.
    ///
    /// # Errors
    ///
    /// [`StorageError::Write`] when the file is there and cannot be
    /// removed.
    pub fn forget_chatgpt_sign_in(&self) -> Result<(), StorageError> {
        let path = self.chatgpt_sign_in_path();

        remove_file(&path).map_err(StorageError::write(&path))
    }

    fn chatgpt_sign_in_path(&self) -> PathBuf {
        self.root().join(CHATGPT_SIGN_IN_FILE)
    }
}
