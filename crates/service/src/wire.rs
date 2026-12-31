//! The JSON lines a `call`, `send-usage` or `events` request is answered with.

use anibeam_core::{CoreError, Event, Reply};
use serde::{Deserialize, Serialize};

/// The words before the JSON: what a request line starts with.
pub const CALL: &str = "call";
pub const SEND_USAGE: &str = "send-usage";
pub const EVENTS: &str = "events";
/// Asks which build the service runs; the answer is its `anibeam_core::VERSION`.
pub const VERSION: &str = "version";
/// The answer to a request that needs the core while the service holds none.
pub const WAITING: &str = "waiting";

/// One answer line after the request.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Line {
    /// The call's reply, and the jobs it started, whose events follow.
    Reply { reply: Reply, jobs: Vec<u64> },
    /// The call failed, or was refused; nothing follows.
    Error(CoreError),
    /// One event of a job the call started, or of the stream `events` asked for.
    Event(Event),
}

impl Line {
    /// One that cannot be written goes out as an error, never as an empty line.
    pub fn to_line(&self) -> String {
        let mut text = serde_json::to_string(self).unwrap_or_else(|e| {
            let error = CoreError::internal(format!("the answer could not be written: {e}"));
            serde_json::to_string(&Line::Error(error)).unwrap_or_default()
        });
        text.push('\n');
        text
    }
}

/// Why `call` will not carry the call named `name`, if it will not. The usage log leaves
/// only by `send-usage`, which the CLI sends after the owner said yes, never by the generic
/// route.
pub fn refused(call: &anibeam_core::Call) -> Option<String> {
    matches!(call, anibeam_core::Call::SendUsage { .. })
        .then(|| "call SendUsage does not send the usage log; usage send --yes does".to_string())
}
