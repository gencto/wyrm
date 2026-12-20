//! The arguments of the DQL link's actions (docs/rust-rules.md rule 7): one struct each is
//! what `~meta` declares and what the handler gets. An empty text is not there (`nonempty`).

use wyrm_link_api::Args;

const TEXT_ABOUT: &str = "list <pattern> | where <CEL> | subscribe … | expression … | \
     invoke … | set … (docs/dql.md). Keys are full: wy/<site>/downstream/…; * is one segment, \
     ** any.";
const TEXT_PLACEHOLDER: &str =
    "list wy/site/downstream/plc/** | where type == \"number\" | subscribe";
const PUBLISH_ABOUT: &str = "The table is published at most this often, ms (500; 100 to 60000).";
const PUBLISH_TABLE_ABOUT: &str = "Publish the whole table as the value <query>/table, live, for \
     whoever may read that node (needs config). Off: Get Table answers each caller with the rows \
     it may read itself.";

/// `add_query`.
#[derive(Args)]
pub(crate) struct AddQuery {
    #[param(display = "ID", placeholder = "temps", nonempty)]
    pub id: String,
    #[param(display = "Display", nonempty)]
    pub display: Option<String>,
    #[param(
        display = "Query",
        editor = "textarea",
        placeholder = TEXT_PLACEHOLDER,
        desc = TEXT_ABOUT,
        nonempty
    )]
    pub text: String,
    #[param(display = "Publish interval", desc = PUBLISH_ABOUT)]
    pub publish_ms: Option<u64>,
    #[param(display = "Publish table", desc = PUBLISH_TABLE_ABOUT)]
    pub publish: Option<bool>,
    #[param(display = "Enabled")]
    pub enabled: Option<bool>,
}

/// A query's `edit`: what is given changes.
#[derive(Args)]
pub(crate) struct EditQuery {
    #[param(display = "Display", nonempty)]
    pub display: Option<String>,
    #[param(
        display = "Query",
        editor = "textarea",
        placeholder = TEXT_PLACEHOLDER,
        desc = TEXT_ABOUT,
        nonempty
    )]
    pub text: Option<String>,
    #[param(display = "Publish interval", desc = PUBLISH_ABOUT)]
    pub publish_ms: Option<u64>,
    #[param(display = "Publish table", desc = PUBLISH_TABLE_ABOUT)]
    pub publish: Option<bool>,
}

/// `run`: an ad-hoc query.
#[derive(Args)]
pub(crate) struct Run {
    #[param(display = "Query", editor = "textarea", desc = TEXT_ABOUT, nonempty)]
    pub text: String,
    #[param(
        display = "ID",
        desc = "Name the ad-hoc query (a dataflow subscribes <id>/table).",
        nonempty
    )]
    pub id: Option<String>,
    #[param(
        display = "Time to live",
        desc = "Seconds the ad-hoc query lives unless read again (300; at most 3600)."
    )]
    pub ttl_s: Option<u64>,
    #[param(display = "Publish table", desc = PUBLISH_TABLE_ABOUT)]
    pub publish: Option<bool>,
}

/// `explain`.
#[derive(Args)]
pub(crate) struct Explain {
    #[param(display = "Query", editor = "textarea", nonempty)]
    pub text: String,
}

/// `import`: this link's export.
#[derive(Args)]
pub(crate) struct Import {
    #[param(
        display = "JSON",
        editor = "textarea",
        desc = "This link's export (wyrm-dql/1).",
        nonempty
    )]
    pub json: String,
    #[param(display = "ID", desc = "Default: the id in the export.", nonempty)]
    pub id: Option<String>,
    #[param(display = "Overwrite", desc = "Replace a query with the same id.")]
    pub overwrite: Option<bool>,
}

/// `convert_dsa`.
#[derive(Args)]
pub(crate) struct ConvertDsa {
    #[param(display = "DSA query", editor = "textarea", nonempty)]
    pub text: String,
    #[param(
        display = "Site",
        desc = "The site its /downstream, /upstream, /sys paths belong to.",
        nonempty
    )]
    pub site: String,
}

/// A query's `get_table`.
#[derive(Args)]
pub(crate) struct GetTable {
    #[param(display = "From")]
    pub from: Option<u64>,
    #[param(display = "Limit", desc = "Rows at most (1000; at most 5000).")]
    pub limit: Option<u64>,
}
