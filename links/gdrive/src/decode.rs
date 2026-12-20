//! The one typed boundary of the Drive link (docs/rust-rules.md rule 7): the answers of the
//! Drive and OAuth APIs it reads, the service account key, and in the simulator the requests
//! it reads. Each shape is a struct; a field of the wrong type fails the struct, never reads
//! as a default. Names a struct does not take are left (Google adds fields).

use serde::Deserialize;

/// A Drive file, the `FIELDS` the link asks for.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct File {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mime_type: String,
    /// Bytes, as decimal text.
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub modified_time: Option<String>,
    #[serde(default)]
    pub md5_checksum: Option<String>,
}

/// One page of `files.list`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileList {
    #[serde(default)]
    pub files: Vec<File>,
    #[serde(default)]
    pub next_page_token: Option<String>,
}

/// An error answer of the Drive API: `{error: {message, errors: [{reason}]}}`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct ApiError {
    #[serde(default)]
    pub error: ApiErrorBody,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct ApiErrorBody {
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub errors: Vec<ApiReason>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct ApiReason {
    #[serde(default)]
    pub reason: String,
}

impl ApiError {
    /// The first reason, empty when there is none.
    pub fn reason(&self) -> &str {
        self.error.errors.first().map_or("", |r| r.reason.as_str())
    }
}

/// An answer of the OAuth token endpoint: the token, or why not (never a secret).
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Token {
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub error_description: String,
}

/// A service account key file: the parts the link signs with.
#[derive(Deserialize)]
pub(crate) struct ServiceAccount {
    #[serde(default)]
    pub client_email: Option<String>,
    #[serde(default)]
    pub private_key: Option<String>,
}

/// A JSON body as `T`; `None` when it is no JSON of that shape.
pub(crate) fn body<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Option<T> {
    serde_json::from_slice(bytes).ok()
}

// ---- the simulator's side ----

/// The JSON metadata of a create or an update.
#[cfg(feature = "sim")]
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Meta {
    #[serde(default)]
    pub parents: Vec<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub trashed: Option<bool>,
}

/// The claims of a service account's JWT.
#[cfg(feature = "sim")]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Claims {
    #[serde(default)]
    pub iss: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub aud: String,
}

/// The form of a token request, its fields by name.
#[cfg(feature = "sim")]
#[derive(Debug, Default, Deserialize)]
pub(crate) struct TokenForm {
    #[serde(default)]
    pub grant_type: String,
    #[serde(default)]
    pub assertion: String,
    // plain text: a form value is a string, which serde's map reader gives no `Option` from
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default)]
    pub refresh_token: String,
}

#[cfg(feature = "sim")]
impl TokenForm {
    /// The form's fields (already decoded); `None` when one has the wrong shape.
    pub fn of(fields: std::collections::BTreeMap<String, String>) -> Option<Self> {
        use serde::de::value::{Error, MapDeserializer};
        Self::deserialize(MapDeserializer::<_, Error>::new(fields.into_iter())).ok()
    }
}

#[cfg(feature = "sim")]
impl Meta {
    /// The first parent, else `root`.
    pub fn parent(&self, root: &str) -> String {
        self.parents
            .first()
            .cloned()
            .unwrap_or_else(|| root.to_owned())
    }
}
