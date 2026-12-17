//! The arguments the core reads beyond the forms of [`crate::model::Form`]: a send's file.

use wyrm_core::{Status, Value};
use wyrm_link_api::AppError;

use crate::api::Attachment;
use crate::model::{self, Map, MsgKind};

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(Status::InvalidParameter, msg)
}

/// A send's `file` (bytes) and `file_name`: the attachment, `None` without a file.
pub fn file_arg(vars: &Map, kind: MsgKind) -> Result<Option<Attachment>, AppError> {
    let data = match vars.get("file") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Bytes(b)) => b.clone(),
        Some(_) => return Err(invalid("file: the file's bytes")),
    };
    let name = match vars.get("file_name") {
        Some(Value::Str(n)) if !n.trim().is_empty() => n.trim().to_owned(),
        _ if kind == MsgKind::Photo => "photo.jpg".to_owned(),
        _ => "file.bin".to_owned(),
    };
    if !model::file_name_ok(&name) {
        return Err(invalid(model::file_name_error(&name)));
    }
    Ok(Some(Attachment {
        mime: model::mime_of(&name),
        name,
        data,
    }))
}
