//! What an AI agent link reaches at the flow engine (ADR 0049, amendment 3), said once: the
//! broker makes the engine's trust of it ([`flow_key`]) and the agent link the grants of its
//! own tokens ([`flow_scopes`]), so the two cannot come apart.

use crate::auth::{LimitedKey, Subject};
use ed25519_dalek::VerifyingKey;
use wyrm_core::Perm;

wyrm_core::name_enum! {
    /// The actions of the engine an agent that may propose a flow needs beside that flow. They
    /// answer from the engine's own code and the caller's arguments: no stored flow and no
    /// block of the library is in an answer.
    pub enum EngineAction as "engine action" {
        Validate => "validate",
        NodeTypes => "node_types",
    }
}

/// What the subject of every agent link begins with (`ai:<link>`).
pub const SUBJECT_PREFIX: &str = "ai:";

/// A prefix of `allowed_prefixes` (a full key, or one relative to the site) as a full key;
/// `None` for a blank one, one of another site and one that is no plain node key.
fn full_prefix(site: &str, prefix: &str) -> Option<String> {
    let root = format!("wy/{site}");
    let p = prefix.trim().trim_matches('/');
    if p.is_empty() {
        return None;
    }
    let key = if p == "wy" || p.starts_with("wy/") {
        p.to_owned()
    } else {
        format!("{root}/{p}")
    };
    let ours = key == root || key.strip_prefix(&root).is_some_and(|r| r.starts_with('/'));
    let plain = key
        .split('/')
        .all(|s| !s.is_empty() && !s.starts_with('~') && !s.contains(['*', '$', '?', '#']));
    (ours && plain).then_some(key)
}

/// What an agent with `allowed_prefixes` reads of the site's flows: each scope is a key and
/// all below it. A prefix that holds `dataflows` gives the whole section; else each prefix
/// inside it, with the two engine actions a proposal needs (`validate`, `node_types`). Empty:
/// no prefix reaches a flow, and the agent reads nothing there. A scope is a key and all below
/// it, so the whole section holds the engine's other actions too: the engine itself refuses
/// those to an agent's key (`wyrm_flow`, `agent_may`).
pub fn flow_scopes(site: &str, allowed_prefixes: &[String]) -> Vec<String> {
    let site_root = format!("wy/{site}");
    let flows = format!("{site_root}/dataflows");
    let inside = format!("{flows}/");
    let mut scopes = Vec::new();
    for key in allowed_prefixes.iter().filter_map(|p| full_prefix(site, p)) {
        if key == site_root || key == flows {
            return vec![flows];
        }
        if key.starts_with(&inside) && !scopes.contains(&key) {
            scopes.push(key);
        }
    }
    if !scopes.is_empty() {
        scopes.extend(
            EngineAction::NAMES
                .iter()
                .map(|a| format!("{flows}/~act/{a}")),
        );
    }
    scopes
}

/// The key of agent link `link` as the flow engine trusts it: at `read`, in [`flow_scopes`]
/// and for the subject `ai:<link>` alone. `None` when no prefix reaches a flow. It is no proof
/// key of a deploy.
pub fn flow_key(
    key: VerifyingKey,
    site: &str,
    link: &str,
    allowed_prefixes: &[String],
) -> Option<LimitedKey> {
    let scopes = flow_scopes(site, allowed_prefixes);
    (!scopes.is_empty()).then(|| LimitedKey {
        key,
        cap: Perm::Read,
        scopes,
        subject: Subject::Is(format!("{SUBJECT_PREFIX}{link}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_reads_the_flows_of_its_prefixes_alone() {
        let of = |p: &[&str]| {
            let p: Vec<String> = p.iter().map(|&s| s.to_owned()).collect();
            flow_scopes("s", &p)
        };
        for whole in ["dataflows", "wy/s/dataflows/", "wy/s"] {
            assert_eq!(of(&["dataflows/a", whole]), ["wy/s/dataflows"], "{whole:?}");
        }
        for one in ["dataflows/shed", "wy/s/dataflows/shed/"] {
            assert_eq!(
                of(&["downstream/m", one]),
                [
                    "wy/s/dataflows/shed",
                    "wy/s/dataflows/~act/validate",
                    "wy/s/dataflows/~act/node_types"
                ],
                "{one}"
            );
        }
        for none in [
            "",
            " / ",
            "wy/s/downstream/mock",
            "dataflowsx",
            "wy/t/dataflows",
            "wy/sx",
            "wy",
            "dataflows/*",
            "dataflows/~act/deploy",
            "dataflows//a",
        ] {
            assert!(of(&[none]).is_empty(), "{none}");
        }
        assert!(of(&[]).is_empty());
    }
}
