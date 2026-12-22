//! Flow definitions and node state, persisted with `wyrm-state` (the broker
//! owns flow definitions, ADR 0003). Node state is flushed every
//! `policy.state_flush_s` and on graceful stop.

use minicbor::{Decode, Encode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Encode, Decode)]
pub struct NodeStateRec {
    #[n(0)]
    pub node: String,
    /// Config hash of the node that wrote it; restored only on a match.
    #[n(1)]
    pub hash: u32,
    /// Microseconds since the Unix epoch.
    #[n(2)]
    pub t: u64,
    #[n(3)]
    #[cbor(with = "minicbor::bytes")]
    pub cbor: Vec<u8>,
}

#[derive(Debug, Encode, Decode)]
pub enum Op {
    #[n(0)]
    PutDef {
        #[n(0)]
        id: String,
        #[n(1)]
        #[cbor(with = "minicbor::bytes")]
        cbor: Vec<u8>,
        /// Subject of the deployer (`origin` of the deploy request); absent
        /// in records written before it was kept.
        #[n(2)]
        by: Option<String>,
        /// The key of this site (an admin key or the gateway's, hex) that signed the
        /// deployer's proofs for command targets on sites below (ADR 0075): what the re-check
        /// of each config command asks about. Absent for a flow with none.
        #[n(3)]
        key: Option<String>,
    },
    #[n(1)]
    RemoveDef(#[n(0)] String),
    #[n(2)]
    SetEnabled {
        #[n(0)]
        id: String,
        #[n(1)]
        on: bool,
    },
    /// Every state of a flow at once. Written until SCHEMA 5; still read, so a journal of
    /// that time replays. The engine writes [`Op::PutNodeStates`].
    #[n(3)]
    PutStates {
        #[n(0)]
        id: String,
        #[n(1)]
        states: Vec<NodeStateRec>,
    },
    /// A custom block of the site's library (ADR 0040 §3): each put is a new version.
    #[n(4)]
    PutBlock {
        #[n(0)]
        name: String,
        #[n(1)]
        #[cbor(with = "minicbor::bytes")]
        cbor: Vec<u8>,
    },
    #[n(5)]
    RemoveBlock(#[n(0)] String),
    /// The states of a flow that changed since its last flush, each node alone (ADR 0077
    /// amendment 2026-12-21): `put` replaces the records of its nodes, `gone` names the nodes
    /// that have no state any more. A node in neither keeps its record, so a table variable's
    /// table is written when it changed and not with every counter beside it.
    #[n(6)]
    PutNodeStates {
        #[n(0)]
        id: String,
        #[n(1)]
        put: Vec<NodeStateRec>,
        #[n(2)]
        gone: Vec<String>,
    },
}

/// A custom block of the library: its definition (CBOR) and how often it was put.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockRec {
    pub version: u64,
    pub cbor: Vec<u8>,
}

/// Custom blocks of one site's library at most.
pub const MAX_LIBRARY: usize = 256;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FlowStore {
    pub defs: BTreeMap<String, Vec<u8>>,
    /// Operator start/stop, separate from `~def.enabled`.
    pub stopped: BTreeMap<String, bool>,
    pub states: BTreeMap<String, Vec<NodeStateRec>>,
    /// Replaced definitions per flow, oldest first, at most [`HISTORY`].
    pub history: BTreeMap<String, Vec<Vec<u8>>>,
    /// Who deployed the current definition. A flow keeps running when its
    /// deployer loses rights (owner decision, ADR 0008); this tells an
    /// operator whose flows to review.
    pub deployers: BTreeMap<String, String>,
    /// The key (hex) that signed the deployer's proofs for the targets below the site, for a
    /// flow with config targets (ADR 0075, `Op::PutDef.key`).
    pub deployer_keys: BTreeMap<String, String>,
    /// The library of custom blocks (ADR 0040 §3). A flow never reads it: an editor copies a
    /// block into the definition it deploys.
    pub blocks: BTreeMap<String, BlockRec>,
}

/// Replaced definitions kept per flow (for `history` and `rollback`).
pub const HISTORY: usize = 10;

impl wyrm_state::State for FlowStore {
    // 5: `deployer_keys` (ADR 0075)
    // 6: `Op::PutNodeStates` (ADR 0077 amendment 2026-12-21): the state itself is as it was,
    //    but an older engine cannot read a journal with that operation
    const SCHEMA: u32 = 6;
    type Op = Op;

    fn apply(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::PutDef { id, cbor, by, key } => {
                match by {
                    Some(b) => self.deployers.insert(id.clone(), b.clone()),
                    None => self.deployers.remove(id),
                };
                match key {
                    Some(k) => self.deployer_keys.insert(id.clone(), k.clone()),
                    None => self.deployer_keys.remove(id),
                };
                if let Some(old) = self.defs.insert(id.clone(), cbor.clone()) {
                    let h = self.history.entry(id.clone()).or_default();
                    h.push(old);
                    if h.len() > HISTORY {
                        h.remove(0);
                    }
                }
            }
            Op::RemoveDef(id) => {
                self.defs
                    .remove(id)
                    .ok_or_else(|| format!("no flow {id}"))?;
                self.states.remove(id);
                self.history.remove(id);
                self.stopped.remove(id);
                self.deployers.remove(id);
                self.deployer_keys.remove(id);
            }
            Op::SetEnabled { id, on } => {
                if !self.defs.contains_key(id) {
                    return Err(format!("no flow {id}"));
                }
                self.stopped.insert(id.clone(), !on);
            }
            Op::PutStates { id, states } => {
                if self.defs.contains_key(id) {
                    self.states.insert(id.clone(), states.clone());
                }
            }
            Op::PutNodeStates { id, put, gone } => {
                if self.defs.contains_key(id) {
                    let recs = self.states.entry(id.clone()).or_default();
                    recs.retain(|r| {
                        !gone.contains(&r.node) && !put.iter().any(|p| p.node == r.node)
                    });
                    recs.extend(put.iter().cloned());
                    // one order whatever the order of the flushes: by node
                    recs.sort_by(|a, b| a.node.cmp(&b.node));
                    recs.dedup_by(|a, b| a.node == b.node);
                    if recs.is_empty() {
                        self.states.remove(id);
                    }
                }
            }
            Op::PutBlock { name, cbor } => {
                if !self.blocks.contains_key(name) && self.blocks.len() >= MAX_LIBRARY {
                    return Err(format!("the library holds {MAX_LIBRARY} blocks"));
                }
                let rec = self.blocks.entry(name.clone()).or_default();
                rec.version += 1;
                rec.cbor = cbor.clone();
            }
            Op::RemoveBlock(name) => {
                self.blocks
                    .remove(name)
                    .ok_or_else(|| format!("no block {name}"))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_state::State;

    fn rec(node: &str, cbor: &[u8]) -> NodeStateRec {
        NodeStateRec {
            node: node.to_owned(),
            hash: 1,
            t: 1,
            cbor: cbor.to_vec(),
        }
    }

    fn nodes(s: &FlowStore) -> Vec<(String, Vec<u8>)> {
        s.states
            .get("f")
            .map(|r| r.iter().map(|r| (r.node.clone(), r.cbor.clone())).collect())
            .unwrap_or_default()
    }

    #[test]
    fn node_states_are_put_and_removed_one_by_one() -> Result<(), String> {
        let mut s = FlowStore::default();
        let put = |put: &[NodeStateRec], gone: &[&str]| Op::PutNodeStates {
            id: "f".to_owned(),
            put: put.to_vec(),
            gone: gone.iter().map(|g| (*g).to_owned()).collect(),
        };
        // no such flow: nothing kept
        s.apply(&put(&[rec("t", b"1")], &[]))?;
        assert!(s.states.is_empty());
        s.apply(&Op::PutDef {
            id: "f".to_owned(),
            cbor: Vec::new(),
            by: None,
            key: None,
        })?;
        s.apply(&put(&[rec("t", b"table"), rec("n", b"1")], &[]))?;
        // another node's record changes: the table's stays as it is
        s.apply(&put(&[rec("n", b"2")], &[]))?;
        assert_eq!(
            nodes(&s),
            [
                ("n".to_owned(), b"2".to_vec()),
                ("t".to_owned(), b"table".to_vec())
            ]
        );
        // a node gone, one added; a name that holds nothing is no error
        s.apply(&put(&[rec("a", b"x")], &["n", "nope"]))?;
        assert_eq!(
            nodes(&s),
            [
                ("a".to_owned(), b"x".to_vec()),
                ("t".to_owned(), b"table".to_vec())
            ]
        );
        // the operation of SCHEMA 5 still replays: every record at once
        s.apply(&Op::PutStates {
            id: "f".to_owned(),
            states: vec![rec("n", b"3")],
        })?;
        assert_eq!(nodes(&s), [("n".to_owned(), b"3".to_vec())]);
        s.apply(&put(&[], &["n"]))?;
        assert!(!s.states.contains_key("f"));
        Ok(())
    }
}
