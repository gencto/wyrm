//! Action schemas and forms of the framework (`add_*`, `edit`, `copy`,
//! `export`, `import`), the driver's actions and the reserved names.

use super::*;

wyrm_core::name_enum! {
    /// Actions of the framework; a driver action may not use these names.
    pub(super) enum FrameworkAction as "framework action" without codec {
        Edit => "edit",
        Remove => "remove",
        Restart => "restart",
        Start => "start",
        Stop => "stop",
        Export => "export",
        Rescan => "rescan",
        Copy => "copy",
        Import => "import",
    }
}

fn framework_action(name: &str) -> bool {
    name.starts_with("add_") || FrameworkAction::from_name(name).is_some()
}

/// The names a driver that names imported nodes (a root import) should
/// keep clear of, besides those starting with `add_`: the `status` and
/// `error` leaves, the diagnostics leaves and the framework's action names.
/// The add path refuses fewer (final review M7): `status` and `error`
/// everywhere, the diagnostics leaves for devices, points and folders, and
/// the action names (and `add_*`) for folders only. No key would clash
/// (actions live under `~act/`); the list is the widest set, so a name
/// taken from it fits any level.
pub fn reserved_names<D: Driver>() -> Vec<&'static str> {
    let mut v = vec![STATUS, ERROR];
    if D::DIAGNOSTICS {
        v.extend(diag::names(D::DIAG_EXTRA.names()));
    }
    v.extend(FrameworkAction::NAMES);
    v
}

/// [`Driver::actions`] (of a server connection and its devices:
/// [`Driver::server_actions`]) without names of the framework; level
/// `config` when the driver left it out.
pub(super) fn driver_actions(drv: Drv, server: bool, level: Level, kind: &str) -> Actions {
    let declared = if server {
        drv.server_actions(level, kind)
    } else {
        drv.actions(level, kind)
    };
    declared
        .into_iter()
        .filter(|(name, _)| {
            let ok = !framework_action(name);
            if !ok {
                warn!("driver action {name:?} has the name of a framework action; not declared");
            }
            ok
        })
        .map(|(name, mut meta)| {
            meta.level.get_or_insert(Perm::Config);
            (name, meta)
        })
        .collect()
}

/// [`Driver::root_imports`] without names of the framework; level `config`
/// and the bound of `import` when the driver left them out.
pub(super) fn root_imports(drv: Drv) -> Actions {
    drv.root_imports()
        .into_iter()
        .filter(|(name, _)| {
            let ok = !framework_action(name);
            if !ok {
                warn!("root import {name:?} has the name of a framework action; not declared");
            }
            ok
        })
        .map(|(name, mut meta)| {
            meta.level.get_or_insert(Perm::Config);
            meta.timeout_ms.get_or_insert(branch::ACTION_MS);
            (name, meta)
        })
        .collect()
}

/// [`Driver::device_imports`] (with [`Driver::FOLDERS`] only) without
/// names of the framework; level `config` and the bound of `import` when
/// the driver left them out.
pub(super) fn device_imports(drv: Drv) -> Actions {
    if !drv.folders() {
        return Vec::new();
    }
    drv.device_imports()
        .into_iter()
        .filter(|(name, _)| {
            let ok = !framework_action(name);
            if !ok {
                warn!("device import {name:?} has the name of a framework action; not declared");
            }
            ok
        })
        .map(|(name, mut meta)| {
            meta.level.get_or_insert(Perm::Config);
            meta.timeout_ms.get_or_insert(branch::ACTION_MS);
            (name, meta)
        })
        .collect()
}

/// [`Driver::point_actions`] without names of the framework; level
/// `config` when the driver left it out.
pub(super) fn point_actions(drv: Drv, point: &dyn Cfg) -> Actions {
    drv.point_actions(point)
        .into_iter()
        .filter(|(name, _)| {
            let ok = !framework_action(name);
            if !ok {
                warn!("point action {name:?} has the name of a framework action; not declared");
            }
            ok
        })
        .map(|(name, mut meta)| {
            meta.level.get_or_insert(Perm::Config);
            (name, meta)
        })
        .collect()
}

/// What an action holds the action slot as: a `read` action lets a set
/// queue behind it, any other holds the connection (P32).
pub(super) fn slot_of(meta: &ActionMeta) -> u8 {
    if meta.level.is_some_and(|l| l > Perm::Read) {
        SLOT_HOLD
    } else {
        SLOT_READ
    }
}

/// The action that adds a folder ([`Driver::FOLDERS`]).
pub(super) const ADD_FOLDER: &str = "add_folder";

/// Names a new device, folder or point may not take: the diagnostics leaves.
pub(super) fn diag_reserved(drv: Drv, name: &str) -> Result<()> {
    if drv.diagnostics() && diag::names(drv.diag_extra()).contains(&name) {
        return Err(LinkError::invalid_parameter(format!(
            "{name:?} is reserved (diagnostics)"
        )));
    }
    Ok(())
}

/// A new folder's name: no diagnostics leaf, no action name of the framework.
pub(super) fn folder_name(drv: Drv, name: &str) -> Result<()> {
    diag_reserved(drv, name)?;
    if framework_action(name) {
        return Err(LinkError::invalid_parameter(format!(
            "{name:?} is reserved (action name)"
        )));
    }
    Ok(())
}

/// `name` may be the key of a node of the tree.
pub fn valid_name(name: &str) -> Result<()> {
    wyrm_core::keyspace::validate_segment(name)?;
    if name == STATUS || name == ERROR {
        return Err(LinkError::invalid_parameter(format!(
            "{name:?} is reserved"
        )));
    }
    Ok(())
}

/// `ip_connection` → `IP connection` (ADR 0042).
pub(super) fn title(id: &str) -> String {
    wyrm_core::display::humanize(id)
}

/// The add actions of a level: `(action, kind, name for people)`. One kind:
/// `add_<noun>`; several: `add_<kind id>`.
pub(super) fn adds(lvl: &dyn Lvl, noun: &str) -> Vec<(String, Kind)> {
    let kinds = lvl.kinds();
    if kinds.len() == 1 {
        return kinds
            .into_iter()
            .map(|k| (format!("add_{noun}"), k))
            .collect();
    }
    kinds
        .into_iter()
        .map(|k| (format!("add_{}", k.id), k))
        .collect()
}

/// The name for people of an add action.
pub(super) fn add_display(noun: &str, k: &Kind) -> String {
    if k.display.is_empty() {
        title(&format!(
            "add_{}",
            if k.id.is_empty() { noun } else { k.id }
        ))
    } else {
        wyrm_core::display::sentence(&format!("Add {}", k.display))
    }
}

/// A plain action of the framework (no params, `config`).
pub(super) fn plain(display: &str) -> ActionMeta {
    ActionMeta::new().level(Perm::Config).display(display)
}

pub(super) fn form(drv: Drv, schema: &[ParamSpec], prefill: Option<&Map>) -> ActionMeta {
    let mut a = ActionMeta::new().level(Perm::Config);
    for s in schema {
        let mut p = s.param_meta(prefill.and_then(|m| m.get(s.name)));
        if prefill.is_some() && s.secret {
            // `edit`: an empty secret keeps the stored one.
            p.required = Some(false);
        }
        let found = drv.choices(s.name);
        if let Some(first) = found.first() {
            p.placeholder = Some(first.clone());
            let list = format!("Found: {}", found.join(", "));
            p.description = Some(match p.description.take() {
                Some(d) => format!("{d}. {list}"),
                None => list,
            });
        }
        a = a.param(s.name, p);
    }
    a
}

/// `edit` args with the stored secrets of `old` filled in where `new`
/// leaves them out or empty, but only while the destination (the `dest`
/// fields, or every field when none is marked) stays the same: a caller
/// with `config` must not point a stored password at another host.
pub(super) fn keep_secrets(schema: &[ParamSpec], old: &Value, new: &Value) -> Value {
    let missing = |m: &Map, n: &str| wyrm_core::decode::borrowed::left_out(m.get(n));
    let old_m = map_of(old);
    let mut cand = map_of(new);
    let mut kept = Vec::new();
    for s in schema.iter().filter(|s| s.secret) {
        if missing(&cand, s.name) {
            cand.remove(s.name);
            if !missing(&old_m, s.name) {
                cand.insert(s.name.to_owned(), old_m[s.name].clone());
                kept.push(s.name);
            }
        }
    }
    if kept.is_empty() {
        return Value::Map(cand);
    }
    let any_dest = schema.iter().any(|s| s.dest);
    let same = match (
        normalize(schema, old),
        normalize(schema, &Value::Map(cand.clone())),
    ) {
        (Ok(o), Ok(n)) => schema
            .iter()
            .filter(|s| !s.secret && (s.dest || !any_dest))
            .all(|s| o.get(s.name) == n.get(s.name)),
        _ => false,
    };
    if !same {
        for k in kept {
            cand.remove(k);
        }
    }
    Value::Map(cand)
}

pub(super) fn add_form(drv: Drv, schema: &[ParamSpec], display: String) -> ActionMeta {
    form(drv, schema, None)
        .param(
            "name",
            wyrm_core::meta::ParamMeta::of(TypeCode::String)
                .required(true)
                .display("Name")
                .description("The node's key: letters, digits, `_`, `-`, `.`"),
        )
        .param(DISPLAY, display_param(None))
        .display(display)
        .group(GROUP_NEW)
}

/// The optional name for people of a new or edited node (ADR 0042).
pub(super) fn display_param(current: Option<&str>) -> ParamMeta {
    let mut p = ParamMeta::of(TypeCode::String)
        .required(false)
        .display("Display name")
        .description("Shown instead of the key; the key stays the path")
        .placeholder("Supply temperature");
    p.default = current.map(|d| Value::Str(d.to_owned()));
    p
}

/// `copy {name}`: the node with everything below it, beside it.
pub(super) fn copy_form() -> ActionMeta {
    ActionMeta::new()
        .level(Perm::Config)
        .param(
            "name",
            ParamMeta::of(TypeCode::String)
                .required(true)
                .display("Name"),
        )
        .display("Copy")
        .group(GROUP_EDIT)
        .timeout_ms(branch::ACTION_MS)
        .result(ActionResult::Type(TypeCode::Map))
}

/// `export` of a branch: `{json}`.
pub(super) fn export_form() -> ActionMeta {
    plain("Export").result(ActionResult::Type(TypeCode::Map))
}

/// `import {json, name?, overwrite?, start?}`: `{name, reenter}`.
pub(super) fn import_form() -> ActionMeta {
    let mut overwrite = ParamMeta::of(TypeCode::Bool)
        .required(false)
        .display("Overwrite")
        .description("Replace a node of that name");
    overwrite.default = Some(Value::Bool(false));
    let mut start = ParamMeta::of(TypeCode::Bool)
        .required(false)
        .display("Start")
        .description("Start the imported connection or device at once");
    start.default = Some(Value::Bool(false));
    plain("Import")
        .param(
            "json",
            ParamMeta::of(TypeCode::String)
                .required(true)
                .display("JSON")
                .editor(Editor::Textarea)
                .description("A branch from Export (secrets are entered again with Edit)"),
        )
        .param(
            "name",
            ParamMeta::of(TypeCode::String)
                .required(false)
                .display("Name")
                .description("Default: the exported name"),
        )
        .param("overwrite", overwrite)
        .param("start", start)
        .timeout_ms(branch::ACTION_MS)
        .result(ActionResult::Type(TypeCode::Map))
}

/// Split `{name, ..params}` action args.
pub(super) fn split_name(args: &Value) -> Result<(String, Value)> {
    let mut r = Record::of(map_of(args));
    let name: String = r.req("name")?;
    valid_name(&name)?;
    Ok((name, Value::Map(r.rest())))
}

/// Remove structural keys from a node config map.
pub(super) fn take(m: &mut Map, key: &str) -> Option<Value> {
    m.remove(key)
}

pub(super) fn is_enabled(m: &mut Map) -> bool {
    on_unless_false(m, "enabled")
}
