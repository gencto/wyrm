//! The JSON this crate reads: the error a workflow answers with.

use serde_json::Value as Json;

/// `error.message` of a Power Automate error answer.
pub fn error_message(j: &Json) -> Option<String> {
    j["error"]["message"].as_str().map(str::to_owned)
}
