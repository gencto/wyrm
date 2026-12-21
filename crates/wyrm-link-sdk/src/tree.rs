//! In-memory node tree of one link. The SDK answers `~meta` from here.
//!
//! Paths are relative to `wy/<site>/downstream/<link>`; the root is `""`.
//! `children`, `rev`, `children_count` and the `view=list` summary fields are
//! owned by the tree — whatever the driver puts there is replaced.

use crate::error::{LinkError, Result};
use std::collections::{BTreeMap, HashMap};
use wyrm_core::meta::{ActionMeta, Profile, TextOrCode, TypeCode};
use wyrm_core::{NodeMeta, Sample, Value};

/// The names of a node's children, in the order they were declared.
///
/// A removed child leaves a hole (an empty name: no path segment is empty)
/// that the next compaction closes, and each child node knows its place
/// ([`Node::slot`]): removing one child of n costs O(1), not a search of the
/// list, so removing them one at a time is O(n) in all, not O(n²).
#[derive(Debug, Clone, Default)]
pub struct Children {
    names: Vec<String>,
    live: usize,
}

/// Holes a list may hold beyond its children before it is compacted.
const HOLES_MIN: usize = 32;

impl Children {
    /// The names, in declaration order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.names.iter().filter(|n| !n.is_empty())
    }

    pub fn len(&self) -> usize {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    pub fn to_vec(&self) -> Vec<String> {
        self.iter().cloned().collect()
    }

    /// Add `name` at the end; its place (`u32::MAX`: none, it is searched).
    fn push(&mut self, name: &str) -> u32 {
        let slot = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push(name.to_owned());
        self.live += 1;
        slot
    }

    /// Remove `name`, found at `slot` (or searched if it is not there).
    fn take(&mut self, slot: u32, name: &str) {
        let at = usize::try_from(slot)
            .ok()
            .filter(|i| self.names.get(*i).is_some_and(|n| n == name))
            .or_else(|| self.names.iter().position(|n| n == name));
        if let Some(n) = at.and_then(|i| self.names.get_mut(i)) {
            n.clear();
            n.shrink_to_fit();
            self.live -= 1;
        }
    }

    /// More holes than children (and than [`HOLES_MIN`]): time to compact.
    fn sparse(&self) -> bool {
        let holes = self.names.len() - self.live;
        holes > HOLES_MIN && holes > self.live
    }

    /// Close the holes; the names in their new places.
    fn compact(&mut self) -> &[String] {
        self.names.retain(|n| !n.is_empty());
        &self.names
    }
}

impl PartialEq<[&str]> for Children {
    fn eq(&self, other: &[&str]) -> bool {
        self.iter().eq(other.iter().copied())
    }
}

impl<const N: usize> PartialEq<[&str; N]> for Children {
    fn eq(&self, other: &[&str; N]) -> bool {
        self == other.as_slice()
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    /// Fields declared by the driver (no tree-owned fields).
    pub meta: NodeMeta,
    pub children: Children,
    pub rev: u32,
    /// Its place in its parent's [`Children`].
    slot: u32,
    pub last: Option<Sample>,
    /// Extra documents served under other spec suffixes (`~def`, `~state`);
    /// boxed, as few nodes have one (16 bytes less per node).
    docs: Option<Box<Docs>>,
}

/// The documents of one node, by suffix.
#[derive(Debug, Clone, Default)]
struct Docs(BTreeMap<String, Vec<u8>>);

impl Node {
    fn new(meta: NodeMeta, slot: u32) -> Self {
        Self {
            meta,
            children: Children::default(),
            rev: 1,
            slot,
            last: None,
            docs: None,
        }
    }

    /// The document served under `suffix` ([`NodeTree::set_doc`]).
    pub fn doc(&self, suffix: &str) -> Option<&Vec<u8>> {
        self.docs.as_ref()?.0.get(suffix)
    }

    pub fn is_leaf(&self) -> bool {
        self.meta.ty.is_some()
    }

    /// `cfg.restricted == true`: reading `~meta` needs a `ptok` with `list`.
    pub fn is_restricted(&self) -> bool {
        matches!(self.meta.cfg_value("restricted"), Some(Value::Bool(true)))
    }

    /// Full `~meta` (`view=full`).
    pub fn full(&self) -> NodeMeta {
        let mut m = self.meta.clone();
        m.rev = Some(self.rev);
        if !self.is_leaf() || !self.children.is_empty() {
            m.children = Some(self.children.to_vec());
            m.children_count = Some(u32::try_from(self.children.len()).unwrap_or(u32::MAX));
        }
        m
    }

    /// Child summary for `view=list`: keys `{0,1,2?,4?,10,11,12?,15?}`
    /// (the tree adds 13, 16 and 17).
    pub fn summary(&self) -> NodeMeta {
        NodeMeta {
            is: self.meta.is.clone(),
            ty: self.meta.ty,
            unit: self.meta.unit.clone(),
            writable: self.meta.writable,
            rev: Some(self.rev),
            has_children: Some(!self.children.is_empty()),
            display: match self.meta.attr_value("display") {
                Some(Value::Str(s)) => Some(s.clone()),
                _ => None,
            },
            q: self.last.as_ref().map(|s| s.q.code()),
            ..Default::default()
        }
    }
}

/// Outcome of a mutation: which nodes need a fresh `~meta` publication.
#[derive(Debug, Default)]
pub struct Changed {
    pub node: bool,
    pub parent: Option<String>,
}

wyrm_core::name_enum! {
    /// Attributes the broker may lay over a node (ADR 0016); others in an
    /// overlay are ignored, so a forged one cannot rewrite `display` or `cfg`.
    pub enum OverlayName as "overlay attribute" without codec {
        /// The store keys of the node's history (`attr.history`).
        History => "history",
    }
}

wyrm_core::name_enum! {
    /// The suffixes a node serves a document at ([`crate::LinkCtx::set_doc`]).
    pub enum DocSuffix as "document suffix" without codec {
        Def => "~def",
        State => "~state",
    }
}

/// Overlays by node path: attribute name → value.
pub type Overlays = HashMap<String, BTreeMap<String, Value>>;

#[derive(Debug)]
pub struct NodeTree {
    /// Boxed: a `Node` is some 350 bytes, and a hash table keeps up to twice
    /// as many slots as entries (and both tables while it grows). The table
    /// holds a key and a pointer per slot; a node costs its own size once.
    nodes: HashMap<String, Box<Node>>,
    /// The broker's attributes for nodes (ADR 0016): a layer of its own, so
    /// a re-declared node keeps them; merged into answers only.
    overlays: Overlays,
}

/// `own` with the overlay laid over it: `history` is the union of both
/// lists (own first), any other name the overlay's.
fn merge_attr(
    own: Option<BTreeMap<String, Value>>,
    over: Option<&BTreeMap<String, Value>>,
) -> Option<BTreeMap<String, Value>> {
    let Some(over) = over.filter(|o| !o.is_empty()) else {
        return own;
    };
    let mut out = own.unwrap_or_default();
    for (name, v) in over {
        match (OverlayName::from_name(name), out.get(name), v) {
            (Some(OverlayName::History), Some(Value::Array(mine)), Value::Array(theirs)) => {
                let mut all = mine.clone();
                all.extend(theirs.iter().filter(|t| !mine.contains(t)).cloned());
                out.insert(name.clone(), Value::Array(all));
            }
            _ => {
                out.insert(name.clone(), v.clone());
            }
        }
    }
    Some(out)
}

/// `attr.history` holds at least one store key.
fn has_history(attr: Option<&BTreeMap<String, Value>>) -> bool {
    let history = attr.and_then(|a| a.get(OverlayName::History.name()));
    matches!(history, Some(Value::Array(a)) if !a.is_empty())
}

/// Parent path and last segment. `None` for the root.
pub fn split_parent(path: &str) -> Option<(&str, &str)> {
    if path.is_empty() {
        return None;
    }
    Some(match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    })
}

fn join(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_owned()
    } else {
        format!("{base}/{name}")
    }
}

/// Every action and parameter without a `display` gets one derived from its
/// key (ADR 0042); a given `display` stays.
fn fill_actions(m: &mut NodeMeta) {
    if let Some(actions) = &mut m.actions {
        for (name, a) in actions.iter_mut() {
            wyrm_core::display::fill(name, a);
        }
    }
}

/// Drop tree-owned fields from a driver-supplied meta.
fn sanitize(mut m: NodeMeta) -> NodeMeta {
    m.children = None;
    m.rev = None;
    m.has_children = None;
    m.display = None;
    m.has_override = None;
    m.children_count = None;
    m.q = None;
    m.has_history = None;
    m.has_nodes = None;
    m
}

impl NodeTree {
    pub fn new(root: NodeMeta) -> Self {
        let mut nodes = HashMap::new();
        let mut root = sanitize(root);
        fill_actions(&mut root);
        nodes.insert(String::new(), Box::new(Node::new(root, 0)));
        Self {
            nodes,
            overlays: HashMap::new(),
        }
    }

    /// Replace the broker's overlays (ADR 0016): names outside
    /// [`OverlayName`] and empty entries are dropped. Every declared node
    /// whose overlay changed gets a new `rev`, and so does its parent (its
    /// `view=list` summary changed). Returns the paths to publish again.
    pub fn set_overlays(&mut self, new: Overlays) -> Vec<String> {
        let new: Overlays = new
            .into_iter()
            .map(|(path, attrs)| {
                let attrs: BTreeMap<String, Value> = attrs
                    .into_iter()
                    .filter(|(name, _)| OverlayName::from_name(name).is_some())
                    .collect();
                (path, attrs)
            })
            .filter(|(_, attrs)| !attrs.is_empty())
            .collect();
        let mut paths: Vec<String> = new
            .iter()
            .filter(|(p, a)| self.overlays.get(*p) != Some(*a))
            .map(|(p, _)| p.clone())
            .chain(
                self.overlays
                    .keys()
                    .filter(|p| !new.contains_key(*p))
                    .cloned(),
            )
            .collect();
        self.overlays = new;
        paths.retain(|p| self.nodes.contains_key(p));
        let mut out = Vec::new();
        for p in paths {
            if let Some(n) = self.nodes.get_mut(&p) {
                n.rev = n.rev.wrapping_add(1);
            }
            if let Some((parent, _)) = split_parent(&p) {
                if let Some(pn) = self.nodes.get_mut(parent) {
                    pn.rev = pn.rev.wrapping_add(1);
                }
                out.push(parent.to_owned());
            }
            out.push(p);
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn get(&self, path: &str) -> Option<&Node> {
        self.nodes.get(path).map(|n| &**n)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Node)> {
        self.nodes.iter().map(|(p, n)| (p, &**n))
    }

    /// Create or replace a node. The parent must exist. Re-declaring with an
    /// identical meta is a no-op (no `rev` bump). Actions added with
    /// [`declare_action`](Self::declare_action) survive a re-declare that has none.
    pub fn declare(&mut self, path: &str, meta: NodeMeta) -> Result<Changed> {
        let mut meta = sanitize(meta);
        fill_actions(&mut meta);
        if let Some(node) = self.nodes.get_mut(path) {
            if meta.actions.is_none() {
                meta.actions = node.meta.actions.clone();
            }
            if node.meta == meta {
                return Ok(Changed::default());
            }
            // A value that becomes a node (or back) changes the parent's
            // `has_nodes`.
            let flipped = node.meta.ty.is_some() != meta.ty.is_some();
            node.meta = meta;
            node.rev = node.rev.wrapping_add(1);
            let parent = match split_parent(path) {
                Some((parent, _)) if flipped => {
                    if let Some(p) = self.nodes.get_mut(parent) {
                        p.rev = p.rev.wrapping_add(1);
                    }
                    Some(parent.to_owned())
                }
                _ => None,
            };
            return Ok(Changed { node: true, parent });
        }
        // only the root has no parent, and the root always exists
        let (parent, name) = split_parent(path)
            .ok_or_else(|| LinkError::not_found(format!("parent of {path} not declared")))?;
        let p = self
            .nodes
            .get_mut(parent)
            .ok_or_else(|| LinkError::not_found(format!("parent of {path} not declared")))?;
        if p.is_leaf() {
            return Err(LinkError::invalid_parameter(format!(
                "parent of {path} is a leaf"
            )));
        }
        let slot = p.children.push(name);
        p.rev = p.rev.wrapping_add(1);
        self.nodes
            .insert(path.to_owned(), Box::new(Node::new(meta, slot)));
        Ok(Changed {
            node: true,
            parent: Some(parent.to_owned()),
        })
    }

    pub fn declare_action(&mut self, path: &str, name: &str, action: ActionMeta) -> Result<bool> {
        let mut action = action;
        wyrm_core::display::fill(name, &mut action);
        let node = self
            .nodes
            .get_mut(path)
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        let actions = node.meta.actions.get_or_insert_with(Default::default);
        if actions.get(name) == Some(&action) {
            return Ok(false);
        }
        actions.insert(name.to_owned(), action);
        node.rev = node.rev.wrapping_add(1);
        Ok(true)
    }

    /// Remove one action; `false` if the node had no such action.
    pub fn remove_action(&mut self, path: &str, name: &str) -> Result<bool> {
        let node = self
            .nodes
            .get_mut(path)
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        let removed = node
            .meta
            .actions
            .as_mut()
            .is_some_and(|a| a.remove(name).is_some());
        if removed {
            node.rev = node.rev.wrapping_add(1);
        }
        Ok(removed)
    }

    /// Remove a node with its subtree. Returns removed paths (parent first)
    /// and the parent path.
    pub fn remove(&mut self, path: &str) -> Result<(Vec<String>, String)> {
        let (parent, name) = split_parent(path)
            .ok_or_else(|| LinkError::invalid_parameter("cannot remove the link root"))?;
        let Some(top) = self.nodes.remove(path) else {
            return Err(LinkError::not_found(path.to_owned()));
        };
        let mut removed = vec![path.to_owned()];
        let mut stack: Vec<String> = top.children.iter().map(|c| join(path, c)).collect();
        while let Some(p) = stack.pop() {
            if let Some(n) = self.nodes.remove(&p) {
                stack.extend(n.children.iter().map(|c| join(&p, c)));
                removed.push(p);
            }
        }
        let mut moved = Vec::new();
        if let Some(pn) = self.nodes.get_mut(parent) {
            pn.children.take(top.slot, name);
            pn.rev = pn.rev.wrapping_add(1);
            if pn.children.sparse() {
                moved = pn.children.compact().to_vec();
            }
        }
        // after a compaction each child is told its new place
        for (slot, c) in moved.iter().enumerate() {
            if let Some(n) = self.nodes.get_mut(&join(parent, c)) {
                n.slot = u32::try_from(slot).unwrap_or(u32::MAX);
            }
        }
        Ok((removed, parent.to_owned()))
    }

    /// Set (`Some`) or clear (`None`) a document under `suffix` (`~def`).
    pub fn set_doc(&mut self, path: &str, suffix: DocSuffix, doc: Option<Vec<u8>>) -> Result<()> {
        let suffix = suffix.name();
        let node = self
            .nodes
            .get_mut(path)
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        match doc {
            Some(d) => {
                node.docs
                    .get_or_insert_with(Default::default)
                    .0
                    .insert(suffix.to_owned(), d);
            }
            None => {
                if let Some(docs) = &mut node.docs {
                    docs.0.remove(suffix);
                    if docs.0.is_empty() {
                        node.docs = None;
                    }
                }
            }
        }
        Ok(())
    }

    /// Store the last value of a leaf.
    pub fn set_last(&mut self, path: &str, sample: Sample) -> Result<()> {
        let node = self
            .nodes
            .get_mut(path)
            .ok_or_else(|| LinkError::not_found(path.to_owned()))?;
        if !node.is_leaf() {
            return Err(LinkError::invalid_parameter(format!(
                "{path} is a container: containers have no ~val"
            )));
        }
        node.last = Some(sample);
        Ok(())
    }

    /// `cfg.restricted` on the node or any ancestor: restriction is inherited.
    pub fn restricted(&self, path: &str) -> bool {
        let mut p = path;
        loop {
            if self.get(p).is_some_and(Node::is_restricted) {
                return true;
            }
            match split_parent(p) {
                Some((parent, _)) => p = parent,
                None => return false,
            }
        }
    }

    /// Children of `path` a caller may see: restricted children are hidden
    /// unless `authorized`.
    fn visible_children<'a>(
        &'a self,
        path: &'a str,
        authorized: bool,
    ) -> impl Iterator<Item = &'a String> + 'a {
        let node = self.get(path);
        node.into_iter()
            .flat_map(|n| n.children.iter())
            .filter(move |c| {
                authorized || !self.get(&join(path, c)).is_some_and(Node::is_restricted)
            })
    }

    /// A child of `path` the caller may see has no `type`: a node, not a
    /// value (spec 02 `has_nodes`).
    fn has_nodes(&self, path: &str, authorized: bool) -> bool {
        self.visible_children(path, authorized)
            .any(|c| self.get(&join(path, c)).is_some_and(|n| !n.is_leaf()))
    }

    /// `view=full` for a caller; `children` hides restricted ones unless `authorized`.
    ///
    /// One pass over the children: each is looked up once (for `restricted`
    /// and `has_nodes`) through one reused key, and each name is copied once.
    pub fn full(&self, path: &str, authorized: bool) -> Option<NodeMeta> {
        let node = self.nodes.get(path)?;
        let mut m = node.meta.clone();
        m.rev = Some(node.rev);
        m.attr = merge_attr(m.attr.take(), self.overlays.get(path));
        if !node.is_leaf() || !node.children.is_empty() {
            let mut kids = Vec::with_capacity(node.children.len());
            let mut has_nodes = false;
            let mut key = String::with_capacity(path.len() + 32);
            for c in node.children.iter() {
                key.clear();
                if !path.is_empty() {
                    key.push_str(path);
                    key.push('/');
                }
                key.push_str(c);
                let child = self.get(key.as_str());
                if !authorized && child.is_some_and(Node::is_restricted) {
                    continue;
                }
                has_nodes |= child.is_some_and(|n| !n.is_leaf());
                kids.push(c.clone());
            }
            m.children_count = Some(u32::try_from(kids.len()).unwrap_or(u32::MAX));
            m.children = Some(kids);
            m.has_nodes = Some(has_nodes);
        }
        Some(m)
    }

    /// `view=list`: child summaries in `children` order, paginated.
    pub fn list(
        &self,
        path: &str,
        from: usize,
        limit: usize,
        authorized: bool,
    ) -> Option<Vec<NodeMeta>> {
        self.list_with(path, from, limit, authorized, |_| false)
    }

    /// [`list`](Self::list) with `has_override` set where `overrides(meta)`.
    pub fn list_with(
        &self,
        path: &str,
        from: usize,
        limit: usize,
        authorized: bool,
        overrides: impl Fn(&NodeMeta) -> bool,
    ) -> Option<Vec<NodeMeta>> {
        self.nodes.get(path)?;
        Some(
            self.visible_children(path, authorized)
                .skip(from)
                .take(limit)
                .filter_map(|c| {
                    let child = join(path, c);
                    self.nodes.get(&child).map(|n| {
                        let mut s = n.summary();
                        if !n.is_leaf() {
                            s.has_nodes = Some(self.has_nodes(&child, authorized));
                        }
                        if overrides(&n.meta) {
                            s.has_override = Some(true);
                        }
                        if has_history(n.meta.attr.as_ref())
                            || has_history(self.overlays.get(&child))
                        {
                            s.has_history = Some(true);
                        }
                        s
                    })
                })
                .collect(),
        )
    }

    /// Call `f` with every node whose own keys (`<path>/~meta`, `<path>/~val`: one chunk
    /// past its path) may meet `pattern`, a key expression relative to the link root
    /// (`ahu1/*/~meta`, `**/~val`). It is a superset: the caller checks each key. The
    /// pattern only prunes the walk: a literal chunk is looked up, a chunk with `*` or `$`
    /// visits every child, and `**` visits the node and its whole subtree. So a pattern
    /// that names its nodes costs what it answers, not the size of the tree.
    pub fn candidates<'a>(&'a self, pattern: &str, f: &mut impl FnMut(&str, &'a Node)) {
        let chunks: Vec<&str> = pattern.split('/').collect();
        self.descend("", &chunks, f);
    }

    fn descend<'a>(&'a self, path: &str, rest: &[&str], f: &mut impl FnMut(&str, &'a Node)) {
        let Some(node) = self.get(path) else {
            return;
        };
        // no chunk left for the node's own suffix: neither it nor anything below
        let Some((first, more)) = rest.split_first() else {
            return;
        };
        if *first == "**" {
            self.subtree(path, f);
            return;
        }
        if more.iter().all(|c| *c == "**") {
            // `first` may be its suffix (`*` meets `~meta` too)
            f(path, node);
        }
        if more.is_empty() {
            return;
        }
        if first.contains(['*', '$']) {
            let mut child = String::with_capacity(path.len() + 32);
            for c in node.children.iter() {
                child.clear();
                if !path.is_empty() {
                    child.push_str(path);
                    child.push('/');
                }
                child.push_str(c);
                self.descend(&child, more, f);
            }
        } else {
            // a literal chunk (an `@` chunk too: no path has one, so nothing is found)
            self.descend(&join(path, first), more, f);
        }
    }

    /// `f` for the node at `path` and every node below it.
    fn subtree<'a>(&'a self, path: &str, f: &mut impl FnMut(&str, &'a Node)) {
        if path.is_empty() {
            for (p, n) in self.iter() {
                f(p, n);
            }
            return;
        }
        let mut stack = vec![path.to_owned()];
        while let Some(p) = stack.pop() {
            if let Some(n) = self.get(&p) {
                stack.extend(n.children.iter().map(|c| join(&p, c)));
                f(&p, n);
            }
        }
    }

    /// `view=keys`: descendant paths relative to `path`, depth-first in
    /// `children` order, filtered by `filter`, not deeper than `depth`.
    pub fn keys(
        &self,
        path: &str,
        filter: &KeyFilter,
        depth: usize,
        authorized: bool,
    ) -> Option<Vec<String>> {
        let root = self.nodes.get(path)?;
        let mut out = Vec::new();
        // (relative path, absolute path, depth), pushed in reverse to keep order
        let mut stack: Vec<(String, String, usize)> = root
            .children
            .iter()
            .rev()
            .map(|c| (c.clone(), join(path, c), 1))
            .collect();
        while let Some((rel, abs, d)) = stack.pop() {
            let Some(n) = self.nodes.get(&abs) else {
                continue;
            };
            // A restricted subtree is skipped as a whole.
            if !authorized && n.is_restricted() {
                continue;
            }
            if filter.matches(&n.meta) {
                out.push(rel.clone());
            }
            if d < depth {
                for c in n.children.iter().rev() {
                    stack.push((join(&rel, c), join(&abs, c), d + 1));
                }
            }
        }
        Some(out)
    }
}

/// `match=is:<code>;type:<code>;unit:<str>;tag:<str>` (AND). `tag` tests
/// membership in `attr.tag` (array of strings) or equality with a string.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct KeyFilter {
    pub is: Option<String>,
    pub ty: Option<TypeCode>,
    pub unit: Option<String>,
    pub tag: Option<String>,
}

impl KeyFilter {
    pub fn parse(s: &str) -> Result<Self> {
        let mut f = KeyFilter::default();
        for part in s.split(';').filter(|p| !p.is_empty()) {
            let (k, v) = part
                .split_once(':')
                .ok_or_else(|| LinkError::invalid_parameter(format!("bad match term {part}")))?;
            match k {
                "is" => f.is = Some(v.to_owned()),
                "type" => {
                    let ty = v
                        .parse::<u8>()
                        .ok()
                        .and_then(|c| TypeCode::try_from(c).ok());
                    f.ty = Some(ty.ok_or_else(|| {
                        LinkError::invalid_parameter(format!("bad type code {v}"))
                    })?)
                }
                "unit" => f.unit = Some(v.to_owned()),
                "tag" => f.tag = Some(v.to_owned()),
                _ => {
                    return Err(LinkError::invalid_parameter(format!(
                        "unknown match key {k}"
                    )))
                }
            }
        }
        Ok(f)
    }

    pub fn matches(&self, m: &NodeMeta) -> bool {
        if let Some(is) = &self.is {
            let ok = match &m.is {
                Some(Profile::Code(c)) => is.parse::<u32>().is_ok_and(|x| x == *c),
                Some(Profile::Name(n)) => n == is,
                None => false,
            };
            if !ok {
                return false;
            }
        }
        if let Some(ty) = self.ty {
            if m.ty != Some(ty) {
                return false;
            }
        }
        if let Some(unit) = &self.unit {
            let ok = match &m.unit {
                Some(TextOrCode::Text(t)) => t == unit,
                Some(TextOrCode::Code(c)) => unit.parse::<u32>().is_ok_and(|x| x == *c),
                None => false,
            };
            if !ok {
                return false;
            }
        }
        if let Some(tag) = &self.tag {
            let ok = match m.attr_value("tag") {
                Some(Value::Array(a)) => a.iter().any(|v| matches!(v, Value::Str(s) if s == tag)),
                Some(Value::Str(s)) => s == tag,
                _ => false,
            };
            if !ok {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::meta::Writable;

    fn tree() -> NodeTree {
        let mut t = NodeTree::new(NodeMeta::folder());
        t.declare("ahu1", NodeMeta::folder()).unwrap();
        t.declare(
            "ahu1/supply_temp",
            NodeMeta::number()
                .unit("°C")
                .attr("tag", Value::Array(vec!["hvac".into()])),
        )
        .unwrap();
        t.declare("ahu1/fan", NodeMeta::leaf(wyrm_core::TypeCode::Bool))
            .unwrap();
        t.declare("ahu2", NodeMeta::folder()).unwrap();
        t.declare("ahu2/supply_temp", NodeMeta::number().unit("°C"))
            .unwrap();
        t
    }

    #[test]
    fn declare_tracks_children_and_rev() {
        let mut t = tree();
        assert_eq!(t.get("").unwrap().children, ["ahu1", "ahu2"]);
        assert_eq!(t.get("ahu1").unwrap().children, ["supply_temp", "fan"]);
        let rev = t.get("ahu1/fan").unwrap().rev;
        // identical re-declare: no change
        let c = t
            .declare("ahu1/fan", NodeMeta::leaf(wyrm_core::TypeCode::Bool))
            .unwrap();
        assert!(!c.node);
        assert_eq!(t.get("ahu1/fan").unwrap().rev, rev);
        let c = t
            .declare(
                "ahu1/fan",
                NodeMeta::leaf(wyrm_core::TypeCode::Bool).writable(Writable::Write),
            )
            .unwrap();
        assert!(c.node && c.parent.is_none());
        assert_eq!(t.get("ahu1/fan").unwrap().rev, rev + 1);
    }

    #[test]
    fn declare_requires_parent() {
        let mut t = tree();
        assert_eq!(
            t.declare("nope/x", NodeMeta::number()).unwrap_err().status,
            wyrm_core::Status::NotFound
        );
        assert!(t.declare("ahu1/fan/x", NodeMeta::number()).is_err());
    }

    #[test]
    fn remove_subtree() {
        let mut t = tree();
        let parent_rev = t.get("").unwrap().rev;
        let (removed, parent) = t.remove("ahu1").unwrap();
        assert_eq!(parent, "");
        assert_eq!(removed.len(), 3);
        assert!(t.get("ahu1/fan").is_none());
        assert_eq!(t.get("").unwrap().children, ["ahu2"]);
        assert_eq!(t.get("").unwrap().rev, parent_rev + 1);
        assert!(t.remove("").is_err());
    }

    #[test]
    fn keys_with_filter_and_depth() {
        let t = tree();
        let all = t
            .keys("", &KeyFilter::default(), usize::MAX, false)
            .unwrap();
        assert_eq!(
            all,
            [
                "ahu1",
                "ahu1/supply_temp",
                "ahu1/fan",
                "ahu2",
                "ahu2/supply_temp"
            ]
        );
        let top = t.keys("", &KeyFilter::default(), 1, false).unwrap();
        assert_eq!(top, ["ahu1", "ahu2"]);
        let f = KeyFilter::parse("type:1;unit:°C").unwrap();
        assert_eq!(
            t.keys("", &f, usize::MAX, false).unwrap(),
            ["ahu1/supply_temp", "ahu2/supply_temp"]
        );
        let f = KeyFilter::parse("tag:hvac").unwrap();
        assert_eq!(
            t.keys("", &f, usize::MAX, false).unwrap(),
            ["ahu1/supply_temp"]
        );
        let f = KeyFilter::parse("is:1").unwrap();
        assert_eq!(t.keys("", &f, usize::MAX, false).unwrap(), ["ahu1", "ahu2"]);
        assert!(KeyFilter::parse("bogus:1").is_err());
    }

    #[test]
    fn restriction_is_inherited_and_hidden() {
        let mut t = tree();
        t.declare("vault", NodeMeta::folder().cfg("restricted", true))
            .unwrap();
        t.declare("vault/key", NodeMeta::number()).unwrap();
        assert!(t.restricted("vault/key"));
        assert!(!t.restricted("ahu1/fan"));
        let root = t.full("", false).unwrap();
        assert_eq!(root.children.unwrap(), ["ahu1", "ahu2"]);
        assert_eq!(t.full("", true).unwrap().children.unwrap().len(), 3);
        assert_eq!(t.list("", 0, 100, false).unwrap().len(), 2);
        let keys = t
            .keys("", &KeyFilter::default(), usize::MAX, false)
            .unwrap();
        assert!(keys.iter().all(|k| !k.starts_with("vault")));
        let keys = t.keys("", &KeyFilter::default(), usize::MAX, true).unwrap();
        assert!(keys.contains(&"vault/key".to_owned()));
    }

    #[test]
    fn list_pagination() {
        let t = tree();
        let l = t.list("ahu1", 0, 1000, false).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].ty, Some(wyrm_core::TypeCode::Number));
        assert_eq!(l[0].has_children, Some(false));
        assert_eq!(t.list("ahu1", 1, 1, false).unwrap().len(), 1);
    }

    #[test]
    fn has_nodes_follows_node_children() {
        let mut t = tree();
        // ahu1 holds only values: a node, without nodes under it
        let top = t.list("", 0, 100, false).unwrap();
        assert_eq!(top[0].has_nodes, Some(false));
        assert_eq!(t.full("ahu1", false).unwrap().has_nodes, Some(false));
        assert_eq!(t.full("", false).unwrap().has_nodes, Some(true));
        // a folder added under ahu1: its parent is published again
        let c = t.declare("ahu1/zone", NodeMeta::folder()).unwrap();
        assert_eq!(c.parent.as_deref(), Some("ahu1"));
        assert_eq!(t.list("", 0, 100, false).unwrap()[0].has_nodes, Some(true));
        assert_eq!(t.full("ahu1", false).unwrap().has_nodes, Some(true));
        // values carry no has_nodes
        assert_eq!(t.list("ahu1", 0, 100, false).unwrap()[0].has_nodes, None);
        // the folder becomes a value: ahu1 has no nodes again, published too
        let c = t.declare("ahu1/zone", NodeMeta::number()).unwrap();
        assert_eq!(c.parent.as_deref(), Some("ahu1"));
        assert_eq!(t.full("ahu1", false).unwrap().has_nodes, Some(false));
        // a restricted node counts only for callers who may see it
        t.declare("ahu2/vault", NodeMeta::folder().cfg("restricted", true))
            .unwrap();
        assert_eq!(t.full("ahu2", false).unwrap().has_nodes, Some(false));
        assert_eq!(t.full("ahu2", true).unwrap().has_nodes, Some(true));
    }

    /// Children removed one at a time, from the front, the back and every
    /// third one, with compactions between: the rest keep their order, and
    /// each child is still found at its place.
    #[test]
    fn children_removed_one_at_a_time_keep_their_order() {
        let mut t = NodeTree::new(NodeMeta::folder());
        t.declare("f", NodeMeta::folder()).unwrap();
        let n = 3_000;
        for i in 0..n {
            t.declare(&format!("f/p{i}"), NodeMeta::number()).unwrap();
        }
        let mut want: Vec<String> = (0..n).map(|i| format!("p{i}")).collect();
        let gone: Vec<usize> = (0..500)
            .chain((2_500..n).rev())
            .chain((500..2_500).step_by(3))
            .collect();
        for (k, i) in gone.iter().enumerate() {
            t.remove(&format!("f/p{i}")).unwrap();
            want.retain(|w| *w != format!("p{i}"));
            if k % 97 == 0 {
                assert_eq!(t.get("f").unwrap().children.to_vec(), want);
            }
        }
        let f = t.get("f").unwrap();
        assert_eq!(f.children.to_vec(), want);
        assert_eq!(f.children.len(), want.len());
        // every child is at its place: none needs a search
        for (i, c) in f.children.names.iter().enumerate() {
            if !c.is_empty() {
                let node = t.get(&format!("f/{c}")).unwrap();
                assert_eq!(usize::try_from(node.slot).unwrap(), i, "{c}");
            }
        }
        assert!(!f.children.sparse(), "compacted");
        // and the rest goes too
        for w in want.clone() {
            t.remove(&format!("f/{w}")).unwrap();
        }
        assert!(t.get("f").unwrap().children.is_empty());
        t.declare("f/again", NodeMeta::number()).unwrap();
        assert_eq!(t.get("f").unwrap().children, ["again"]);
    }

    /// A node's size (docs/backlog.md §14): 352 bytes before; the boxed
    /// documents save 16, the count of the child list costs 8 (its place in
    /// the parent's list fills padding). `NodeMeta` is 248 of them.
    #[test]
    fn a_node_stays_small() {
        let size = std::mem::size_of::<Node>();
        assert!(size <= 344, "{size}");
    }
}
