//! Branches: `copy`, `export` and `import` of connections, devices,
//! folders and points, and the root and device imports.

use super::*;

/// `{name}` and nothing else (a `copy`).
fn copy_name(args: &Value) -> Result<String> {
    let (name, rest) = split_name(args)?;
    if let Some(k) = map_of(&rest).keys().next() {
        return Err(LinkError::invalid_parameter(format!(
            "{k}: unknown field (copy takes a name)"
        )));
    }
    Ok(name)
}

/// `path` with its prefix `from` replaced by `to`.
fn rebase(path: &[String], from: &[String], to: &[String]) -> Folder {
    let mut f = to.to_vec();
    f.extend_from_slice(&path[from.len()..]);
    f
}

/// `<id>_<n>` with the smallest `n` ≥ 2 that `taken` does not refuse.
fn fresh_id(id: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut n = 2u64;
    loop {
        let c = format!("{id}_{n}");
        if !taken(&c) {
            return c;
        }
        n += 1;
    }
}

/// A stand-in for a secret left out of an import, so that every other
/// param is still checked like `add_*` would.
fn stand_in(s: &ParamSpec) -> Value {
    match s.ty {
        TypeCode::Number => Value::Float(match (s.min, s.max) {
            (Some(lo), _) => lo,
            (None, Some(hi)) if hi < 0.0 => hi,
            _ => 0.0,
        }),
        TypeCode::Bool => Value::Bool(false),
        TypeCode::Enum => Value::Str(s.enum_values.first().copied().unwrap_or("").into()),
        _ => Value::Str("x".into()),
    }
}

/// The arguments of `import`: `{json, name?, overwrite?, start?}`.
struct Import {
    json: String,
    /// `None` when absent or empty: the exported name.
    name: Option<String>,
    overwrite: bool,
    /// Start the imported connection or device at once (default: it starts stopped). So one
    /// call brings a device up, with no `start` on a node that is not there before the import.
    start: bool,
}

impl Import {
    /// A name that is no field is refused: a typo must not pass.
    fn read(args: &Value) -> Result<Self> {
        let mut r = Record::of(map_of(args));
        let a = Self {
            json: r.req("json")?,
            name: r.opt::<String>("name")?.filter(|n| !n.is_empty()),
            overwrite: r.or("overwrite", false)?,
            start: r.or("start", false)?,
        };
        match r.rest().into_keys().next() {
            Some(k) => Err(LinkError::invalid_parameter(format!("{k}: unknown field"))),
            None => Ok(a),
        }
    }
}

/// An imported node's params at `at`, validated like `add_*`, without
/// secrets: every secret the text names, and every required one, is listed
/// in `reenter` as `<at>.<param>` (it is entered again with `edit`).
pub(super) fn import_params(
    lvl: &dyn Lvl,
    at: &str,
    params: &Map,
    reenter: &mut Vec<String>,
) -> Result<Value> {
    let bad = |e: LinkError| LinkError::invalid_parameter(format!("{at}: {}", e.message));
    let mut m = params.clone();
    let kind = take_kind(lvl, &mut m)
        .map_err(|e| LinkError::invalid_parameter(format!("{at}: {e}")))?
        .unwrap_or_default();
    let resolved = if kind.is_empty() {
        lvl.kinds().first().map(|k| k.id).unwrap_or("").to_owned()
    } else {
        kind
    };
    let schema = lvl.kind_schema(&resolved).map_err(bad)?;
    let mut check = m.clone();
    take_display(&mut check).map_err(bad)?;
    for s in schema.iter().filter(|s| s.secret) {
        let given = m.remove(s.name).is_some();
        check.remove(s.name);
        if given || s.default.is_none() {
            reenter.push(format!("{at}.{}", s.name));
        }
        if s.default.is_none() {
            check.insert(s.name.to_owned(), stand_in(s));
        }
    }
    lvl.parse(&resolved, &Value::Map(check))
        .map_err(|e| match e {
            Refused::Config(e) => bad(e),
            Refused::NoAnswer(e) => e,
        })?;
    if multi_kind(lvl) {
        m.insert("kind".into(), Value::Str(resolved));
    }
    Ok(Value::Map(m))
}

/// A connection node as a tree map (`load_conn`).
fn conn_tree(drv: Drv, n: &Node, at: &str, reenter: &mut Vec<String>) -> Result<Value> {
    let mut m = map_of(&import_params(drv.conn(), at, &n.params, reenter)?);
    m.insert("enabled".into(), Value::Bool(n.enabled));
    let mut devs = Map::new();
    for c in &n.children {
        let t = dev_tree(drv, c, &format!("{at}/{}", c.name), reenter)?;
        if devs.insert(c.name.clone(), t).is_some() {
            return Err(twice(at, &c.name));
        }
    }
    m.insert("devices".into(), Value::Map(devs));
    Ok(Value::Map(m))
}

/// A device node as a tree map (`load_dev`).
fn dev_tree(drv: Drv, n: &Node, at: &str, reenter: &mut Vec<String>) -> Result<Value> {
    let mut m = map_of(&import_params(drv.dev(), at, &n.params, reenter)?);
    m.insert("enabled".into(), Value::Bool(n.enabled));
    m.extend(folder_tree(drv, n, at, reenter)?);
    Ok(Value::Map(m))
}

/// The children of a device or folder node as `{points, folders?}`
/// (`load_branch`).
fn folder_tree(drv: Drv, n: &Node, at: &str, reenter: &mut Vec<String>) -> Result<Map> {
    let (mut points, mut folders) = (Map::new(), Map::new());
    for c in &n.children {
        let here = format!("{at}/{}", c.name);
        let (into, t) = match c.level {
            branch::Level::Point => (
                &mut points,
                import_params(drv.point(), &here, &c.params, reenter)?,
            ),
            _ => (
                &mut folders,
                Value::Map(folder_tree(drv, c, &here, reenter)?),
            ),
        };
        if into.insert(c.name.clone(), t).is_some() {
            return Err(twice(at, &c.name));
        }
    }
    let mut m = Map::new();
    m.insert("points".into(), Value::Map(points));
    if !folders.is_empty() {
        m.insert("folders".into(), Value::Map(folders));
    }
    Ok(m)
}

/// Ruling P17: an overwritten connection keeps its sealed secrets for the
/// imported one while the destination stays the same (the `keep_secrets`
/// rule of `edit`); the kept ones leave `reenter`.
fn keep_conn_secrets(
    old: &Slot,
    new: &mut Slot,
    at: &str,
    reenter: &mut Vec<String>,
) -> Result<()> {
    if old.kind != new.kind {
        return Ok(());
    }
    let schema = new.schema();
    let merged = map_of(&keep_secrets(&schema, &old.raw, &new.raw));
    let kept: Vec<String> = schema
        .iter()
        .filter(|s| s.secret && merged.get(s.name).is_some_and(|v| !blank(v)))
        .map(|s| format!("{at}.{}", s.name))
        .collect();
    if kept.is_empty() {
        return Ok(());
    }
    reenter.retain(|r| !kept.contains(r));
    let mut m = merged;
    if multi_kind(new.lvl) {
        m.insert("kind".into(), Value::Str(new.kind.clone()));
    }
    let display = new.display.take();
    *new = Slot::parse(new.lvl, Value::Map(m))?.named(display);
    Ok(())
}

/// An imported connection `node` named `name` as it will load, checked like
/// `add_*` (secrets left out, listed in `reenter`).
pub(super) fn new_conn(
    drv: Drv,
    node: &Node,
    name: &str,
    reenter: &mut Vec<String>,
) -> Result<ConnEntry> {
    let tree = conn_tree(drv, node, name, reenter)?;
    let entry = load_conn(drv, name, &tree)?;
    for (dn, d) in &entry.devices {
        diag_reserved(drv, dn)?;
        check_new(drv, d.points.keys(), &d.folders)?;
    }
    Ok(entry)
}

/// The keys of `n` (at `at`, its parent's key) and of every node below it.
fn node_keys(n: &Node, at: &str, out: &mut Vec<Value>) {
    let key = if at.is_empty() {
        n.name.clone()
    } else {
        format!("{at}/{}", n.name)
    };
    out.push(Value::Str(key.clone()));
    for c in &n.children {
        node_keys(c, &key, out);
    }
}

pub(super) fn twice(at: &str, name: &str) -> LinkError {
    LinkError::invalid_parameter(format!("{at}/{name}: twice in the branch"))
}

fn exists_err(name: &str) -> LinkError {
    LinkError::invalid_parameter(format!("{name} exists (overwrite: true replaces it)"))
}

/// The names that `add_*` refuses but loading keeps (a stored tree with
/// them still loads): new points and devices may not take a diagnostics
/// leaf name, new folders no action name either.
fn check_new<'a>(
    drv: Drv,
    points: impl IntoIterator<Item = &'a String>,
    folders: impl IntoIterator<Item = &'a Folder>,
) -> Result<()> {
    for p in points {
        diag_reserved(drv, p)?;
    }
    for f in folders {
        if let Some(last) = f.last() {
            folder_name(drv, last)?;
        }
    }
    Ok(())
}

impl Core {
    pub(super) fn dev_mut(&mut self, conn: &str, dev: &str) -> Result<&mut DevEntry> {
        self.conn_mut(conn)?
            .devices
            .get_mut(dev)
            .ok_or_else(|| LinkError::not_found(format!("{conn}/{dev}")))
    }

    /// `export` of a connection, device or folder: `{json}`.
    pub(super) fn export_branch(&self, at: &At<'_>) -> Result<Value> {
        let not_found = |p: String| LinkError::not_found(p);
        let dev = |c: &str, d: &str| {
            self.conns
                .get(c)
                .and_then(|e| e.devices.get(d))
                .ok_or_else(|| not_found(format!("{c}/{d}")))
        };
        let node = match at {
            At::Conn(c) => self
                .conns
                .get(c.as_str())
                .ok_or_else(|| not_found((*c).clone()))?
                .node(c),
            At::Dev(c, d) => dev(c, d)?.node(d),
            At::Folder(c, d, f) => Node {
                level: branch::Level::Folder,
                name: f.last().cloned().unwrap_or_default(),
                params: Map::new(),
                enabled: true,
                children: dev(c, d)?.children(f),
            },
            At::Root | At::Point(..) => return Err(LinkError::not_supported("export")),
        };
        let mut m = Map::new();
        m.insert(
            "json".into(),
            Value::Str(branch::to_text(self.drv.name(), &node)?),
        );
        Ok(Value::Map(m))
    }

    /// `copy {name}`: a deep copy beside the node, under a new id. A copied
    /// connection or device starts stopped (it would poll the same
    /// equipment). The copy keeps the sealed secrets: same link, same
    /// destination (an `edit` of the destination drops them, `keep_secrets`).
    /// A folder's points get fresh ids (`<id>_<n>`: ids are unique on the
    /// device); the reply says which: `{name, renamed?: {old: new}}`.
    pub(super) async fn copy(&mut self, at: &At<'_>, args: &Value) -> Result<Value> {
        let name = copy_name(args)?;
        let mut reply = Map::new();
        match at {
            At::Root => return Err(LinkError::not_supported("copy of the root")),
            At::Conn(conn) => {
                let src = self
                    .conns
                    .get(conn.as_str())
                    .ok_or_else(|| LinkError::not_found((*conn).clone()))?;
                if self.conns.contains_key(&name) {
                    return Err(LinkError::invalid_parameter(format!("{name} exists")));
                }
                branch::check_copy(1 + src.devices.values().map(DevEntry::count).sum::<usize>())?;
                let entry = ConnEntry {
                    slot: src.slot.clone(),
                    enabled: false,
                    devices: src.devices.clone(),
                    run: None,
                };
                self.conns.insert(name.clone(), entry);
                self.save_or_undo(|fw| {
                    fw.conns.remove(&name);
                })?;
                self.declare_conn_tree(&name).await?;
                self.bring_up(&name).await;
            }
            At::Dev(conn, dev) => {
                diag_reserved(self.drv, &name)?;
                let c = self.conn_mut(conn)?;
                let src = c
                    .devices
                    .get(dev.as_str())
                    .ok_or_else(|| LinkError::not_found(format!("{conn}/{dev}")))?;
                if c.devices.contains_key(&name) {
                    return Err(LinkError::invalid_parameter(format!("{name} exists")));
                }
                branch::check_copy(src.count())?;
                let mut entry = src.clone();
                entry.enabled = false;
                c.devices.insert(name.clone(), entry);
                self.save_or_undo(|fw| {
                    if let Some(c) = fw.conns.get_mut(conn.as_str()) {
                        c.devices.remove(&name);
                    }
                })?;
                self.declare_branch(conn, &name).await?;
                set_status(
                    &self.ctx,
                    &format!("{conn}/{name}"),
                    NodeState::Stopped,
                    None,
                )
                .await;
                self.reset_diag(conn, &name);
            }
            At::Folder(conn, dev, folder) => {
                folder_name(self.drv, &name)?;
                let parent = &folder[..folder.len() - 1];
                let (drv, d) = (self.drv, self.dev_mut(conn, dev)?);
                if d.taken(parent, &name) {
                    return Err(LinkError::invalid_parameter(format!("{name} exists")));
                }
                let base = child(parent, &name);
                let inside = d.points.values().filter(|p| p.folder.starts_with(folder));
                branch::check_copy(
                    inside.count() + d.folders.iter().filter(|f| f.starts_with(folder)).count(),
                )?;
                let subs: Vec<Folder> = d
                    .folders
                    .iter()
                    .filter(|f| f.starts_with(folder))
                    .map(|f| rebase(f, folder, &base))
                    .collect();
                let mut renamed = Map::new();
                let mut new_points = Vec::new();
                let mut used: BTreeSet<String> = d.points.keys().cloned().collect();
                for (id, p) in d
                    .points
                    .iter()
                    .filter(|(_, p)| p.folder.starts_with(folder))
                {
                    let f = rebase(&p.folder, folder, &base);
                    let new_id = fresh_id(id, |c| {
                        used.contains(c)
                            || subs.contains(&child(&f, c))
                            || diag_reserved(drv, c).is_err()
                    });
                    used.insert(new_id.clone());
                    renamed.insert(id.clone(), Value::Str(new_id.clone()));
                    let entry = PointEntry {
                        slot: p.slot.clone(),
                        folder: f,
                    };
                    new_points.push((new_id, entry));
                }
                d.folders.extend(subs.iter().cloned());
                let ids: Vec<String> = new_points.iter().map(|(n, _)| n.clone()).collect();
                d.points.extend(new_points);
                // The folders and ids are new: the undo removes them.
                self.save_or_undo(|fw| {
                    if let Ok(d) = fw.dev_mut(conn, dev) {
                        for f in &subs {
                            d.folders.remove(f);
                        }
                        for id in &ids {
                            d.points.remove(id);
                        }
                    }
                })?;
                for f in &subs {
                    self.declare_folder(conn, dev, f).await?;
                }
                for id in &ids {
                    self.declare_point(conn, dev, id).await?;
                }
                self.replan(conn).await;
                reply.insert("renamed".into(), Value::Map(renamed));
            }
            At::Point(conn, dev, pt) => {
                diag_reserved(self.drv, &name)?;
                let d = self.dev_mut(conn, dev)?;
                let src = d
                    .points
                    .get(pt.as_str())
                    .ok_or_else(|| LinkError::not_found(format!("{conn}/{dev}/{pt}")))?;
                let entry = src.clone();
                if d.points.contains_key(&name) {
                    // Ids are unique on the device: plans and writes go by id.
                    return Err(LinkError::invalid_parameter(format!(
                        "{name} exists on this device (at {})",
                        d.rel(&name)
                    )));
                }
                if d.taken(&entry.folder, &name) {
                    return Err(LinkError::invalid_parameter(format!(
                        "{name} exists (a folder)"
                    )));
                }
                d.points.insert(name.clone(), entry);
                self.save_or_undo(|fw| {
                    if let Ok(d) = fw.dev_mut(conn, dev) {
                        d.points.remove(&name);
                    }
                })?;
                self.declare_point(conn, dev, &name).await?;
                self.replan(conn).await;
            }
        }
        reply.insert("name".into(), Value::Str(name));
        Ok(Value::Map(reply))
    }

    /// `import {json, name?, overwrite?, start?}`: a connection at the root, a
    /// device into a connection, a folder into a device or folder. `start` is for a
    /// connection or a device; a folder has no run of its own.
    pub(super) async fn import(&mut self, at: &At<'_>, args: &Value) -> Result<Value> {
        let Import {
            json: text,
            name,
            overwrite,
            start,
        } = Import::read(args)?;
        if start && !matches!(at, At::Root | At::Conn(_)) {
            return Err(LinkError::invalid_parameter(
                "start: only a connection or a device starts",
            ));
        }
        let top = match at {
            At::Root => branch::Level::Connection,
            At::Conn(_) => branch::Level::Device,
            At::Dev(..) | At::Folder(..) if self.drv.folders() => branch::Level::Folder,
            _ => return Err(LinkError::not_supported("import here")),
        };
        let node = branch::parse(&text, self.drv.name(), self.drv.folders(), &[top])?;
        self.import_node(at, node, name, overwrite, start).await
    }

    /// A root import ([`Driver::convert`]): every connection is checked
    /// before the first is imported, so a refusal changes nothing.
    pub(super) async fn root_import(&mut self, action: &str, args: &Value) -> Result<Value> {
        let Converted {
            connections,
            mut report,
        } = self.drv.convert(action, args)?;
        if let Some(k) = ReportKey::NAMES.iter().find(|k| report.contains_key(**k)) {
            return Err(LinkError::internal(format!(
                "{action}: the driver's report uses {k:?}, a key of the framework"
            )));
        }
        let total: usize = connections.iter().map(Node::count).sum();
        if total > branch::MAX_NODES {
            return Err(LinkError::invalid_parameter(format!(
                "{action}: {total} nodes, more than {}",
                branch::MAX_NODES
            )));
        }
        let mut nodes = Vec::with_capacity(connections.len());
        let mut names = BTreeSet::new();
        for n in connections {
            // The checks of `import` text: levels, nesting and bounds.
            let (name, folders) = (self.drv.name(), self.drv.folders());
            let text = branch::to_text(name, &n)?;
            let n = branch::parse(&text, name, folders, &[branch::Level::Connection])?;
            valid_name(&n.name)?;
            if self.conns.contains_key(&n.name) {
                return Err(LinkError::invalid_parameter(format!(
                    "{}: a connection of that name exists",
                    n.name
                )));
            }
            if !names.insert(n.name.clone()) {
                return Err(twice(action, &n.name));
            }
            new_conn(self.drv, &n, &n.name, &mut Vec::new())?;
            nodes.push(n);
        }
        let (mut created, mut reenter) = (Vec::new(), Vec::new());
        for n in nodes {
            node_keys(&n, "", &mut created);
            let reply = self.import_node(&At::Root, n, None, false, false).await?;
            // the reply of `import_node`: `{name, reenter}`
            reenter.extend(Record::new(reply)?.list(ReportKey::Reenter.name(), |_, v| Ok(v))?);
        }
        report.insert(ReportKey::Created.name().into(), Value::Array(created));
        report.insert(ReportKey::Reenter.name().into(), Value::Array(reenter));
        Ok(Value::Map(report))
    }

    /// A device import ([`Driver::convert_folder`]): one folder of points
    /// into the device at `parts`, like `import` of a folder there. Replies
    /// the driver's report with `name` (the folder) and `created` (the key
    /// of every new node).
    pub(super) async fn device_import(
        &mut self,
        parts: &[String],
        action: &str,
        args: &Value,
    ) -> Result<Value> {
        let at = self.resolve(parts)?;
        let At::Dev(conn, dev) = &at else {
            return Err(LinkError::not_supported(format!("{action} here")));
        };
        // what is not there is `not_found`, whatever the arguments are
        self.dev_mut(conn, dev)?;
        let FolderImport {
            folder,
            overwrite,
            merge,
            mut report,
        } = self.drv.convert_folder(action, args)?;
        // The checks of `import` text: levels, nesting and bounds.
        let (driver, folders) = (self.drv.name(), self.drv.folders());
        let text = branch::to_text(driver, &folder)?;
        let mut node = branch::parse(&text, driver, folders, &[branch::Level::Folder])?;
        let name = node.name.clone();
        let mut created = Vec::new();
        if merge && !overwrite {
            // Fill (ADR 0059): what the device has stays as it is.
            let d = self.dev_mut(conn, dev)?;
            let mut skipped = Vec::new();
            drop_known(&mut node, &|id| d.points.contains_key(id), &mut skipped);
            report.insert(
                "skipped".into(),
                Value::Array(skipped.into_iter().map(Value::Str).collect()),
            );
            let into: Folder = vec![name.clone()];
            if d.folders.contains(&into) {
                self.fill_folder(conn, dev, into, node, &mut created)
                    .await?;
                report.insert("name".into(), Value::Str(name));
                report.insert("created".into(), Value::Array(created));
                return Ok(Value::Map(report));
            }
        }
        node_keys(&node, &parts.join("/"), &mut created);
        self.import_node(&at, node, None, overwrite, false).await?;
        report.insert("name".into(), Value::Str(name));
        report.insert("created".into(), Value::Array(created));
        Ok(Value::Map(report))
    }

    /// Add the points of `node` into the device's `folder`, which is there
    /// (a merge, ADR 0059): all checked first, then saved, declared and
    /// planned once. Points only: a folder below is refused.
    async fn fill_folder(
        &mut self,
        conn: &str,
        dev: &str,
        folder: Folder,
        node: Node,
        created: &mut Vec<Value>,
    ) -> Result<()> {
        let drv = self.drv;
        {
            // Names first, without a copy of any: none twice, none taken.
            let d = &*self.dev_mut(conn, dev)?;
            let mut seen: std::collections::HashSet<&str> = d.subfolders(&folder).collect();
            for c in &node.children {
                if c.level != branch::Level::Point {
                    return Err(LinkError::invalid_parameter(format!(
                        "{}: a merge into a folder that is there takes points only",
                        c.name
                    )));
                }
                valid_name(&c.name)?;
                diag_reserved(drv, &c.name)?;
                let in_folder = d.points.get(&c.name).is_some_and(|p| p.folder == folder);
                if in_folder || !seen.insert(c.name.as_str()) {
                    return Err(exists_err(&c.name));
                }
            }
        }
        let mut names = Vec::with_capacity(node.children.len());
        let mut new = Vec::with_capacity(node.children.len());
        for c in node.children {
            // Checked like an imported point (secrets never taken).
            let here = format!("{conn}/{dev}/{}", c.name);
            let tree = import_params(drv.point(), &here, &c.params, &mut Vec::new())?;
            let slot = Slot::parse(drv.point(), tree)?;
            if slot.cfg.is_none() {
                return Err(LinkError::invalid_parameter(format!(
                    "{here}: {}",
                    slot.error.unwrap_or_default()
                )));
            }
            names.push(c.name);
            new.push(slot);
        }
        if new.is_empty() {
            return Ok(());
        }
        let base = below(&format!("{conn}/{dev}"), &folder);
        // Each point keeps its folder: the last one takes it.
        let folders =
            std::iter::repeat_n(folder.clone(), new.len() - 1).chain(std::iter::once(folder));
        let d = self.dev_mut(conn, dev)?;
        for ((n, slot), folder) in names.iter().zip(new).zip(folders) {
            d.points.insert(n.clone(), PointEntry { slot, folder });
        }
        let undo = &names;
        self.save_or_undo(|fw| {
            if let Some(d) = fw.conns.get_mut(conn).and_then(|c| c.devices.get_mut(dev)) {
                for n in undo {
                    d.points.remove(n);
                }
            }
        })?;
        for n in &names {
            self.declare_point(conn, dev, n).await?;
            created.push(Value::Str(format!("{base}/{n}")));
        }
        self.replan(conn).await;
        Ok(())
    }

    /// Import `node` (its kind already fits `at`) under `name` (default:
    /// its own). Everything is checked before anything changes; an
    /// imported connection or device starts stopped, like a copy, unless
    /// `start` asks for its run. Replies `{name, reenter: ["<node>.<secret>"]}`.
    async fn import_node(
        &mut self,
        at: &At<'_>,
        mut node: Node,
        name: Option<String>,
        overwrite: bool,
        start: bool,
    ) -> Result<Value> {
        if let Some(n) = name {
            node.name = n;
        }
        let name = node.name.clone();
        valid_name(&name)?;
        let mut reenter = Vec::new();
        match at {
            At::Root => {
                let mut entry = new_conn(self.drv, &node, &name, &mut reenter)?;
                if let Some(old) = self.conns.get(&name) {
                    if !overwrite {
                        return Err(exists_err(&name));
                    }
                    keep_conn_secrets(&old.slot, &mut entry.slot, &name, &mut reenter)?;
                }
                entry.enabled = start;
                entry.slot.note_reenter(&name, &reenter);
                for (dn, d) in entry.devices.iter_mut() {
                    d.note_reenter(&format!("{name}/{dn}"), &reenter);
                }
                // The tree changes in one step and is saved; the nodes follow.
                // A failed save puts the old connection back, its run too.
                let mut old = self.conns.insert(name.clone(), entry);
                self.save_or_undo(|fw| match old.take() {
                    Some(o) => {
                        fw.conns.insert(name.clone(), o);
                    }
                    None => {
                        fw.conns.remove(&name);
                    }
                })?;
                if let Some(mut old) = old {
                    if let Some(run) = old.run.take() {
                        self.joined.stop(run).await;
                    }
                    self.ctx.remove_node(&name).await?;
                }
                self.declare_conn_tree(&name).await?;
                self.bring_up(&name).await;
            }
            At::Conn(conn) => {
                self.conn_mut(conn)?;
                let path = format!("{conn}/{name}");
                diag_reserved(self.drv, &name)?;
                let tree = dev_tree(self.drv, &node, &path, &mut reenter)?;
                let mut entry = load_dev(self.drv, conn, &name, &tree)?;
                check_new(self.drv, entry.points.keys(), &entry.folders)?;
                let old = self.conn_mut(conn)?.devices.contains_key(&name);
                if old && !overwrite {
                    return Err(exists_err(&name));
                }
                entry.enabled = start;
                if start {
                    entry.token = run_token();
                }
                entry.note_reenter(&path, &reenter);
                // The tree changes in one step and is saved; the nodes follow.
                let mut prev = self.conn_mut(conn)?.devices.insert(name.clone(), entry);
                self.save_or_undo(|fw| {
                    if let Some(c) = fw.conns.get_mut(conn.as_str()) {
                        match prev.take() {
                            Some(p) => c.devices.insert(name.clone(), p),
                            None => c.devices.remove(&name),
                        };
                    }
                })?;
                if old {
                    if let Some(run) = self.conns.get(conn.as_str()).and_then(|c| c.run.as_ref()) {
                        diag::remove_dev(&run.book, &name);
                    }
                    // The old device's plan ends before its nodes go: the new device stays
                    // out of that plan, or the owner would poll it into nodes on their way out
                    // and its `Connected` would come before the `New` below.
                    self.dev_mut(conn, &name)?.enabled = false;
                    self.replan(conn).await;
                    self.ctx.remove_node(&path).await?;
                    let d = self.dev_mut(conn, &name)?;
                    d.enabled = start;
                    if start {
                        d.token = run_token();
                    }
                }
                self.declare_branch(conn, &name).await?;
                // as the device's `start`: `New`, and the owner takes it from the new plan;
                // a device that cannot run says why, as a connection brought up does
                let (state, error) = {
                    let c = self.conn_mut(conn)?;
                    let running = c.run.is_some();
                    let slot = &self.dev_mut(conn, &name)?.slot;
                    if !start {
                        (NodeState::Stopped, None)
                    } else if slot.cfg.is_none() {
                        (NodeState::Failed, slot.error.clone())
                    } else if !running {
                        (NodeState::StoppedByParent, None)
                    } else {
                        (NodeState::New, None)
                    }
                };
                set_status(&self.ctx, &path, state, error.as_deref()).await;
                self.reset_diag(conn, &name);
                self.replan(conn).await;
            }
            At::Dev(conn, dev) | At::Folder(conn, dev, _) => {
                let parent = match at {
                    At::Folder(_, _, f) => f.clone(),
                    _ => Folder::new(),
                };
                folder_name(self.drv, &name)?;
                let drv = self.drv;
                let base = child(&parent, &name);
                if base.len() > MAX_FOLDER_DEPTH {
                    return Err(LinkError::invalid_parameter(format!(
                        "{name}: folders nest at most {MAX_FOLDER_DEPTH} deep"
                    )));
                }
                let devpath = format!("{conn}/{dev}");
                let d = self.dev_mut(conn, dev)?;
                if d.points.get(&name).is_some_and(|p| p.folder == parent) {
                    return Err(LinkError::invalid_parameter(format!(
                        "{name} exists (a point)"
                    )));
                }
                let old = d.folders.contains(&base);
                if old && !overwrite {
                    return Err(exists_err(&name));
                }
                // The device as it will be: without the folder it replaces,
                // with the imported one (`load_branch` refuses an id twice).
                let mut points: BTreeMap<String, PointEntry> = d
                    .points
                    .iter()
                    .filter(|(_, p)| !p.folder.starts_with(&base))
                    .map(|(n, p)| (n.clone(), p.clone()))
                    .collect();
                let mut folders: BTreeSet<Folder> = d
                    .folders
                    .iter()
                    .filter(|f| !f.starts_with(&base))
                    .cloned()
                    .collect();
                let kept: BTreeSet<String> = points.keys().cloned().collect();
                let at_base = below(&devpath, &base);
                let mut fm = folder_tree(drv, &node, &at_base, &mut reenter)?;
                folders.insert(base.clone());
                load_branch(drv, &devpath, &base, &mut fm, &mut points, &mut folders)?;
                let new_ids: Vec<String> = points
                    .keys()
                    .filter(|id| !kept.contains(*id))
                    .cloned()
                    .collect();
                let new_folders: Vec<Folder> = folders
                    .iter()
                    .filter(|f| f.starts_with(&base))
                    .cloned()
                    .collect();
                check_new(drv, &new_ids, &new_folders)?;
                for id in &new_ids {
                    // every new id was loaded into `points` above
                    let Some(p) = points.get_mut(id) else {
                        error!(point = %id, "import: a new point is not among the loaded ones");
                        continue;
                    };
                    let at = format!("{devpath}/{}", child(&p.folder, id).join("/"));
                    p.slot.note_reenter(&at, &reenter);
                }
                // The tree changes in one step and is saved; the nodes follow.
                let d = self.dev_mut(conn, dev)?;
                let mut before = Some((
                    std::mem::replace(&mut d.points, points),
                    std::mem::replace(&mut d.folders, folders),
                ));
                self.save_or_undo(|fw| {
                    if let (Ok(d), Some((p, f))) = (fw.dev_mut(conn, dev), before.take()) {
                        (d.points, d.folders) = (p, f);
                    }
                })?;
                if old {
                    // The old points' plan ends before their nodes go: no
                    // value read with old params lands on a new node.
                    self.replan(conn).await;
                    self.ctx.remove_node(&at_base).await?;
                }
                for f in &new_folders {
                    self.declare_folder(conn, dev, f).await?;
                }
                for id in &new_ids {
                    self.declare_point(conn, dev, id).await?;
                }
                self.replan(conn).await;
            }
            At::Point(..) => return Err(LinkError::not_supported("import into a point")),
        }
        let mut m = Map::new();
        m.insert("name".into(), Value::Str(name));
        m.insert(
            "reenter".into(),
            Value::Array(reenter.into_iter().map(Value::Str).collect()),
        );
        Ok(Value::Map(m))
    }
}

impl DevEntry {
    /// [`Slot::note_reenter`] for the device and its points (`at`: its key).
    pub(super) fn note_reenter(&mut self, at: &str, reenter: &[String]) {
        self.slot.note_reenter(at, reenter);
        let rels: Vec<(String, String)> = self
            .points
            .keys()
            .map(|id| (id.clone(), self.rel(id)))
            .collect();
        for (id, rel) in rels {
            if let Some(p) = self.points.get_mut(&id) {
                p.slot.note_reenter(&format!("{at}/{rel}"), reenter);
            }
        }
    }
}

/// Take out of `node` (a folder of an import) every point whose id `known`
/// says the device has, at any depth, and name them in `skipped`.
fn drop_known(node: &mut Node, known: &dyn Fn(&str) -> bool, skipped: &mut Vec<String>) {
    node.children.retain_mut(|c| {
        if c.level == branch::Level::Point {
            if known(&c.name) {
                skipped.push(c.name.clone());
                return false;
            }
            return true;
        }
        drop_known(c, known, skipped);
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level of a component that does not answer.
    struct Silent;

    impl Lvl for Silent {
        fn kinds(&self) -> Vec<Kind> {
            Vec::new()
        }
        fn kind_schema(&self, _: &str) -> Result<Vec<ParamSpec>> {
            Ok(Vec::new())
        }
        fn parse(&self, _: &str, _: &Value) -> std::result::Result<CfgRef, Refused> {
            Err(Refused::NoAnswer(LinkError::new(Status::Busy, "silent")))
        }
        fn all_secret_names(&self) -> Vec<&'static str> {
            Vec::new()
        }
    }

    #[test]
    fn no_answer_is_not_a_wrong_config() {
        let e = import_params(&Silent, "c", &Map::new(), &mut Vec::new()).unwrap_err();
        assert_eq!((e.status, e.message.as_str()), (Status::Busy, "silent"));
        let raw = Value::Map(Map::new());
        assert!(Slot::parse(&Silent, raw).is_err_and(|e| e.status == Status::Busy));
    }
}
