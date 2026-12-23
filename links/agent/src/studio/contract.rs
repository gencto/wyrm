//! The contract with Studio, from `contracts/studio/` (its README says who reads what).

use serde_json::Value as Json;

/// The schemas of the parts of a page, `{catalog, parts: {<part>: schema}}`.
pub const CATALOG: &str = include_str!("../../../../contracts/studio/catalog.json");
/// How a page is written, with a line for each part.
pub const RULES: &str = include_str!("../../../../contracts/studio/rules.md");
/// A whole page.
pub const EXAMPLE: &str = include_str!("../../../../contracts/studio/example.a2ui.jsonl");

const TOOLS: &str = include_str!("../../../../contracts/studio/tools.json");
const DRAFT_SCHEMA: &str = include_str!("../../../../contracts/studio/draft.schema.json");

/// Bytes of a document in one part of `studio_read`.
pub const MAX_PART: usize = 48_000;
/// Bytes of a `studio_read` result handed to the model (the part and its first line). A longer
/// one is an error: a document is never cut without a word.
pub const MAX_PART_RESULT: usize = 50_000;
/// Bytes of a `studio_result`.
pub const MAX_RESULT: usize = 64 * 1024;
/// Bytes of one item of the `studio_args` stream.
pub const ARGS_PART: usize = 48 * 1024;
/// Bytes of a draft.
pub const MAX_DRAFT: usize = 2 * 1024 * 1024;
/// How long Studio has to answer a call.
pub const WAIT_S: u64 = 60;
/// `draft` calls in one task.
pub const MAX_DRAFTS: usize = 5;

wyrm_core::name_enum! {
    /// What the link asks Studio for (`studio_calls[].op`).
    pub enum StudioOp as "studio op" without codec {
        Projects => "projects",
        Read => "read",
        Draft => "draft",
        Open => "open",
    }
}

wyrm_core::name_enum! {
    /// Why Studio did not answer a call (`studio_result.error.code`).
    pub enum StudioError as "studio error" without codec {
        Closed => "closed",
        NotAllowed => "not_allowed",
        NotFound => "not_found",
        TooBig => "too_big",
        Stale => "stale",
        Invalid => "invalid",
    }
}

/// A tool as the Messages API takes it.
#[derive(serde::Serialize, serde::Deserialize)]
struct ToolDef {
    name: String,
    description: String,
    input_schema: Json,
}

/// The tools Studio's part adds, as the Messages API takes them, with the schema of `draft`
/// in its place (the file refers to it).
pub fn definitions() -> serde_json::Result<Json> {
    let mut tools: Vec<ToolDef> = serde_json::from_str(TOOLS)?;
    for t in &mut tools {
        if t.name == StudioOp::Draft.name() {
            t.input_schema = serde_json::from_str(DRAFT_SCHEMA)?;
        }
    }
    serde_json::to_value(tools)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAFTS: &str = include_str!("../../../../contracts/studio/drafts.json");
    const CALLS: &str = include_str!("../../../../contracts/studio/calls.json");

    fn json(s: &str) -> Json {
        serde_json::from_str(s).unwrap()
    }

    fn items(v: &Json) -> &[Json] {
        v.as_array().unwrap()
    }

    #[test]
    fn the_schema_takes_the_good_drafts_and_refuses_the_bad() {
        let schema = jsonschema::validator_for(&json(DRAFT_SCHEMA)).unwrap();
        let drafts = json(DRAFTS);
        for d in items(&drafts["good"]) {
            assert!(schema.is_valid(&d["draft"]), "{}", d["name"]);
        }
        for d in items(&drafts["bad"]) {
            // `schema: false`: only Studio can tell
            let refused = d["schema"].as_bool().unwrap();
            assert_eq!(!schema.is_valid(&d["draft"]), refused, "{}", d["name"]);
        }
    }

    #[test]
    fn every_tool_has_a_schema_of_its_own() {
        let tools = definitions().unwrap();
        let names: Vec<_> = items(&tools)
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "ui_catalog",
                "studio_projects",
                "studio_read",
                "draft",
                "studio_open"
            ]
        );
        for t in items(&tools) {
            let s = &t["input_schema"];
            assert_eq!(s["additionalProperties"], false, "{}", t["name"]);
            jsonschema::validator_for(s).unwrap();
            // names of the agent's own tools stay the agent's
            assert!(crate::tools::Tool::from_name(t["name"].as_str().unwrap()).is_none());
        }
    }

    #[test]
    fn names_and_bounds_are_those_of_the_contract() {
        let c = json(CALLS);
        assert_eq!(c["ops"], serde_json::json!(StudioOp::NAMES));
        assert_eq!(c["errors"], serde_json::json!(StudioError::NAMES));
        let b = &c["bounds"];
        for (name, have) in [
            ("part", MAX_PART),
            ("part_result", MAX_PART_RESULT),
            ("result", MAX_RESULT),
            ("args_part", ARGS_PART),
            ("draft", MAX_DRAFT),
            ("drafts_per_task", MAX_DRAFTS),
        ] {
            assert_eq!(b[name], have, "{name}");
        }
        assert_eq!(b["wait_s"], WAIT_S);
    }

    #[test]
    fn the_catalog_names_every_part_the_rules_describe() {
        let catalog = json(CATALOG);
        let parts = catalog["parts"].as_object().unwrap();
        let described = RULES.lines().filter(|l| l.starts_with("- `")).count();
        assert_eq!(parts.len(), described);
        for p in parts.keys() {
            assert!(RULES.contains(&format!("\n- `{p}`: ")), "{p}");
        }
    }
}
