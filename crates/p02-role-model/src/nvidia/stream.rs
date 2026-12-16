//! A streamed chat completion, OpenAI's shape as the NVIDIA endpoint
//! speaks it, read back into one message: content pieces joined, each tool
//! call's pieces joined by index under the name its first pieces carried,
//! the last finish reason and token counts seen. The reassembled message is
//! what is judged.

use std::collections::BTreeMap;

use p02_contracts::TokenUsage;
use p02_shared::SseFrameSplitter;
use serde_json::{Map, Value};

use crate::transport::{Call, FailureCode, Fold, StreamError, malformed, provider_error};

/// The whole message, as a body that was not streamed would carry it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Completion {
    pub(super) content: Option<String>,
    pub(super) finish_reason: Option<String>,
    pub(super) calls: Vec<Call>,
    pub(super) usage: Option<TokenUsage>,
}

#[derive(Debug, Default)]
pub(super) struct StreamFold {
    frames: SseFrameSplitter,
    content: Option<String>,
    finish_reason: Option<String>,
    usage: Option<TokenUsage>,
    calls: BTreeMap<u64, Call>,
}

impl Fold for StreamFold {
    type Answer = Completion;

    /// Takes the next bytes, cut anywhere. `data: [DONE]` ends the stream;
    /// what follows it is not read.
    fn push(&mut self, bytes: &[u8]) -> Result<Option<Completion>, StreamError> {
        for frame in self.frames.push(bytes) {
            match frame.data.as_deref() {
                None => {}
                Some("[DONE]") => return Ok(Some(self.finished())),
                Some(data) => self.take(data)?,
            }
        }

        Ok(None)
    }

    /// A finish reason makes the message whole; `[DONE]` only ends the read.
    fn ended(&mut self) -> Option<Completion> {
        self.finish_reason.is_some().then(|| self.finished())
    }
}

impl StreamFold {
    fn finished(&mut self) -> Completion {
        let fold = std::mem::take(self);

        Completion {
            content: fold.content,
            finish_reason: fold.finish_reason,
            calls: fold.calls.into_values().collect(),
            usage: fold.usage,
        }
    }

    fn take(&mut self, data: &str) -> Result<(), StreamError> {
        let chunk = serde_json::from_str::<Value>(data)
            .map_err(|_| malformed("stream chunk must be JSON."))?;
        let Value::Object(chunk) = chunk else {
            return Err(malformed("stream chunk must be an object."));
        };

        // A 200 can still carry the provider's error, as a chunk of its own.
        if let Some(message) = provider_error(&chunk) {
            return Err(StreamError {
                code: FailureCode::ProviderError,
                message,
            });
        }

        if let Some(usage) = chunk.get("usage").and_then(token_usage) {
            self.usage = Some(usage);
        }

        let Some(Value::Array(choices)) = chunk.get("choices") else {
            return Err(malformed("stream chunk must carry choices."));
        };
        let Some(choice) = choices.first() else {
            return Ok(());
        };
        let Value::Object(choice) = choice else {
            return Err(malformed("stream chunk choices[0] must be an object."));
        };

        if let Some(Value::String(reason)) = choice.get("finish_reason") {
            self.finish_reason = Some(reason.clone());
        }

        match choice.get("delta") {
            None | Some(Value::Null) => Ok(()),
            Some(Value::Object(delta)) => self.take_delta(delta),
            Some(_) => Err(malformed("stream chunk delta must be an object.")),
        }
    }

    fn take_delta(&mut self, delta: &Map<String, Value>) -> Result<(), StreamError> {
        if let Some(Value::String(content)) = delta.get("content") {
            self.content
                .get_or_insert_with(String::new)
                .push_str(content);
        }

        match delta.get("tool_calls") {
            None | Some(Value::Null) => Ok(()),
            Some(Value::Array(pieces)) => pieces.iter().try_for_each(|piece| self.take_call(piece)),
            Some(_) => Err(malformed("stream chunk tool_calls must be an array.")),
        }
    }

    fn take_call(&mut self, piece: &Value) -> Result<(), StreamError> {
        let Some(index) = piece.get("index").and_then(Value::as_u64) else {
            return Err(malformed(
                "stream chunk tool_calls[] must carry a numeric index.",
            ));
        };
        let call = self.calls.entry(index).or_default();
        let Some(function) = piece
            .get("function")
            .filter(|function| function.is_object())
        else {
            return Ok(());
        };

        if call.name.is_none()
            && let Some(name) = function
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
        {
            call.name = Some(name.to_owned());
        }

        if let Some(text) = function.get("arguments").and_then(Value::as_str) {
            call.arguments.push_str(text);
        }

        Ok(())
    }
}

/// The token counts of a chunk's usage, when it has both.
fn token_usage(usage: &Value) -> Option<TokenUsage> {
    Some(TokenUsage {
        prompt_tokens: usage.get("prompt_tokens")?.as_u64()?,
        completion_tokens: usage.get("completion_tokens")?.as_u64()?,
        cached_prompt_tokens: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written by hand after the endpoint's shape: content beside a ping
    /// and a reasoning chunk, two tool calls whose pieces interleave by
    /// index with the name on their first, one named only after its
    /// arguments began, the finish reason, usage on a chunk without
    /// choices, the terminator, and a chunk after it that is never read.
    /// CRLF and LF both end lines, and the text is not all ASCII.
    const SAMPLE: &str = concat!(
        ": ping\r\n\r\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"reasoning_content\":\"hmm\"},\"finish_reason\":null}]}\r\n\r\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"ダーリン、\"},\"finish_reason\":null}]}\r\n\r\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_a\",\"type\":\"function\",\"function\":{\"name\":\"send_message\",\"arguments\":\"\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"text\\\":\\\"ゼロ\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_b\",\"function\":{\"arguments\":\"{\\\"q\\\":\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"一緒に\"}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":1,\"function\":{\"name\":\"memory_search\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ツー💖\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":1,\"function\":{\"arguments\":\"\\\"sky\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":42,\"completion_tokens\":17}}\n\n",
        "data: [DONE]\n\n",
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"never read\"}}]}\n\n",
    );

    fn read(pieces: &[&[u8]]) -> Result<Option<Completion>, StreamError> {
        let mut fold = StreamFold::default();

        for piece in pieces {
            if let Some(completion) = fold.push(piece)? {
                return Ok(Some(completion));
            }
        }

        Ok(None)
    }

    fn call(name: &str, arguments: &str) -> Call {
        Call {
            name: Some(name.to_owned()),
            arguments: arguments.to_owned(),
        }
    }

    #[test]
    fn a_stream_cut_at_any_byte_reads_back_as_one_message() {
        let bytes = SAMPLE.as_bytes();
        let whole = read(&[bytes]);

        assert_eq!(
            whole,
            Ok(Some(Completion {
                content: Some("ダーリン、一緒に".to_owned()),
                finish_reason: Some("tool_calls".to_owned()),
                calls: vec![
                    call("send_message", "{\"text\":\"ゼロツー💖\"}"),
                    call("memory_search", "{\"q\":\"sky\"}"),
                ],
                usage: Some(TokenUsage {
                    prompt_tokens: 42,
                    completion_tokens: 17,
                    cached_prompt_tokens: None,
                }),
            }))
        );

        for cut in 0..=bytes.len() {
            assert_eq!(
                read(&[&bytes[..cut], &bytes[cut..]]),
                whole,
                "cut at byte {cut}"
            );
        }

        for size in 1..=16 {
            let pieces: Vec<&[u8]> = bytes.chunks(size).collect();

            assert_eq!(read(&pieces), whole, "pieces of {size} bytes");
        }
    }

    #[test]
    fn a_stream_says_no_more_than_arrived() {
        assert_eq!(
            read(&[
                b"data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\"}}]}\n\n",
                b"data: [DONE]\n\n"
            ]),
            Ok(Some(Completion::default()))
        );
        assert_eq!(
            read(&[
                b"data: {\"choices\":[{\"delta\":{\"content\":\"\"}}]}\n\n",
                b"data: [DONE]\n\n"
            ])
            .unwrap()
            .unwrap()
            .content
            .as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_chunk_that_is_no_completion_is_refused_and_a_provider_error_named() {
        for (data, code, message) in [
            (
                "{oops",
                FailureCode::MalformedResponse,
                "stream chunk must be JSON.",
            ),
            (
                "[]",
                FailureCode::MalformedResponse,
                "stream chunk must be an object.",
            ),
            (
                "{\"choices\":\"nope\"}",
                FailureCode::MalformedResponse,
                "stream chunk must carry choices.",
            ),
            (
                "{\"object\":\"chat.completion.chunk\"}",
                FailureCode::MalformedResponse,
                "stream chunk must carry choices.",
            ),
            (
                "{\"choices\":[7]}",
                FailureCode::MalformedResponse,
                "stream chunk choices[0] must be an object.",
            ),
            (
                "{\"choices\":[{\"delta\":\"x\"}]}",
                FailureCode::MalformedResponse,
                "stream chunk delta must be an object.",
            ),
            (
                "{\"choices\":[{\"delta\":{\"tool_calls\":{}}}]}",
                FailureCode::MalformedResponse,
                "stream chunk tool_calls must be an array.",
            ),
            (
                "{\"choices\":[{\"delta\":{\"tool_calls\":[{}]}}]}",
                FailureCode::MalformedResponse,
                "stream chunk tool_calls[] must carry a numeric index.",
            ),
            (
                "{\"error\":{\"message\":\"model overloaded\",\"type\":\"server\"}}",
                FailureCode::ProviderError,
                "provider error: model overloaded",
            ),
            (
                "{\"message\":\"slow down\",\"choices\":[]}",
                FailureCode::ProviderError,
                "provider error: slow down",
            ),
        ] {
            let frame = format!("data: {data}\n\n");

            assert_eq!(
                read(&[frame.as_bytes()]),
                Err(StreamError {
                    code,
                    message: message.to_owned(),
                }),
                "{data}"
            );
        }
    }
}
