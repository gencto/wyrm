//! What this crate reads of a bot: its signing fields and secret.

use std::collections::BTreeMap;

use crate::sign::{Signature, DEFAULT_HEADER, SIGNING_SECRET};

/// `signature` (none when it is not set).
pub fn signature(fields: &BTreeMap<String, String>) -> Signature {
    fields
        .get("signature")
        .and_then(|s| Signature::from_name(s))
        .unwrap_or(Signature::None)
}

/// `signature_header` (the default when it is not set).
pub fn header(fields: &BTreeMap<String, String>) -> &str {
    fields
        .get("signature_header")
        .map_or(DEFAULT_HEADER, String::as_str)
}

pub fn secret(secrets: &BTreeMap<String, String>) -> Option<&String> {
    secrets.get(SIGNING_SECRET)
}
