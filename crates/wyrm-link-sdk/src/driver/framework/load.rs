//! The tree loaded from its saved form: connections, devices and branches.

use super::*;

impl<D: Driver> Framework<D> {
    /// What is wrong in the bootstrap params of a link, without starting it: one line per
    /// node, `<connection>[/<device>[/<point>]]: <why>`. The link runs with such a node (it
    /// loads as `Failed`). A tree that does not load at all is the one line that says so; the
    /// `Err` is params that are no tree.
    pub fn check_tree(params: &Value) -> Result<Vec<String>> {
        check_tree(erased::<D>(), params)
    }
}

/// The fields of the tree's root: `poll_unsubscribed` and the connections.
pub(super) fn root(params: &Value) -> Result<(bool, Map)> {
    let mut top = map_of(params);
    // Default: always poll; only an explicit `false` gates on subscribers.
    let poll_unsubscribed = on_unless_false(&mut top, "poll_unsubscribed");
    let conns = take(&mut top, "connections")
        .map(|v| map_of(&v))
        .unwrap_or_default();
    match top.keys().next() {
        Some(k) => Err(LinkError::invalid_parameter(format!(
            "params.{k}: unknown field"
        ))),
        None => Ok((poll_unsubscribed, conns)),
    }
}

/// The tree `params` checked against `drv` ([`Framework::check_tree`]).
pub(super) fn check_tree(drv: Drv, params: &Value) -> Result<Vec<String>> {
    let tree = Tree::from_params(params)?;
    let wrong = check(drv, &tree.0);
    Ok(wrong.unwrap_or_else(|e| vec![format!("the link does not start: {}", e.message)]))
}

fn check(drv: Drv, params: &Value) -> Result<Vec<String>> {
    let mut wrong = Vec::new();
    for (cn, cv) in root(params)?.1 {
        let conn = load_conn(drv, &cn, &cv)?;
        let mut note = |at: String, slot: &Slot| {
            if let Some(e) = &slot.error {
                wrong.push(format!("{at}: {e}"));
            }
        };
        note(cn.clone(), &conn.slot);
        for (dn, d) in &conn.devices {
            let dev = format!("{cn}/{dn}");
            note(dev.clone(), &d.slot);
            for (pn, p) in &d.points {
                note(format!("{}/{pn}", below(&dev, &p.folder)), &p.slot);
            }
        }
    }
    Ok(wrong)
}

/// A connection of `drv` has an address that is a grant when a person typed it.
pub(super) fn marks_address(drv: Drv) -> bool {
    let kinds = drv.conn().kinds();
    kinds
        .iter()
        .any(|k| k.schema.iter().any(|s| s.reach.is_some()))
}

/// A native driver has a param with the name of the mark, and keeps it: such a connection has no
/// mark. (A component may not have one.)
pub(super) fn own_imported(drv: Drv) -> bool {
    let kinds = drv.conn().kinds();
    kinds
        .iter()
        .any(|k| k.schema.iter().any(|s| s.name == IMPORTED))
}

/// The node an action or a set names.
pub(super) enum At<'a> {
    Root,
    Conn(&'a String),
    Dev(&'a String, &'a String),
    Folder(&'a String, &'a String, Folder),
    Point(&'a String, &'a String, &'a String),
}

/// A connection of the tree (`{..Conn, kind?, enabled?, devices?}`).
pub(super) fn load_conn(drv: Drv, cn: &str, cv: &Value) -> Result<ConnEntry> {
    valid_name(cn)?;
    let c = conn_fields(cv, own_imported(drv));
    let mut devices = BTreeMap::new();
    for (dn, dv) in c.devices {
        let entry = load_dev(drv, cn, &dn, &dv)?;
        devices.insert(dn, entry);
    }
    Ok(ConnEntry {
        slot: Slot::parse(drv.conn(), Value::Map(c.params))?,
        enabled: c.enabled,
        imported: c.imported,
        devices,
        run: None,
    })
}

/// A device of the tree (`{..Dev, kind?, enabled?, points, folders?}`).
pub(super) fn load_dev(drv: Drv, cn: &str, dn: &str, dv: &Value) -> Result<DevEntry> {
    valid_name(dn)?;
    let mut dm = map_of(dv);
    let enabled = is_enabled(&mut dm);
    let mut points = BTreeMap::new();
    let mut folders = BTreeSet::new();
    load_branch(
        drv,
        &format!("{cn}/{dn}"),
        &[],
        &mut dm,
        &mut points,
        &mut folders,
    )?;
    Ok(DevEntry {
        slot: Slot::parse(drv.dev(), Value::Map(dm))?,
        enabled,
        token: run_token(),
        points,
        folders,
    })
}

/// Ends a [`Lvl::prepare`] on every way out of the load.
struct Settle(&'static dyn Lvl);

impl Drop for Settle {
    fn drop(&mut self) {
        self.0.settle();
    }
}

/// Load `{points, folders?}` of `folder` from `m` (the device map, or a
/// folder's), taking those keys out: the points into `points` (an id twice
/// on a device is an error), folders only with [`Driver::FOLDERS`].
pub(super) fn load_branch(
    drv: Drv,
    dev: &str,
    folder: &[String],
    m: &mut Map,
    points: &mut BTreeMap<String, PointEntry>,
    folders: &mut BTreeSet<Folder>,
) -> Result<()> {
    let at = below(dev, folder);
    let pts = take(m, "points").map(|v| map_of(&v)).unwrap_or_default();
    drv.point().prepare(&mut pts.values());
    let _settle = Settle(drv.point());
    for (pn, pv) in pts {
        valid_name(&pn)?;
        if let Some(p) = points.get(&pn) {
            return Err(LinkError::invalid_parameter(format!(
                "{at}: point id {pn:?} is used twice on the device (also at {})",
                below(dev, &p.folder)
            )));
        }
        let entry = PointEntry {
            slot: Slot::parse(drv.point(), pv)?,
            folder: folder.to_vec(),
        };
        points.insert(pn, entry);
    }
    if !drv.folders() {
        return Ok(());
    }
    let subs = take(m, "folders").map(|v| map_of(&v)).unwrap_or_default();
    for (fname, fv) in subs {
        valid_name(&fname)?;
        let f = child(folder, &fname);
        if f.len() > MAX_FOLDER_DEPTH {
            return Err(LinkError::invalid_parameter(format!(
                "{at}/{fname}: folders nest at most {MAX_FOLDER_DEPTH} deep"
            )));
        }
        if points.get(&fname).is_some_and(|p| p.folder == folder) {
            return Err(LinkError::invalid_parameter(format!(
                "{at}/{fname}: a point and a folder of that name"
            )));
        }
        folders.insert(f.clone());
        let mut fm = map_of(&fv);
        load_branch(drv, dev, &f, &mut fm, points, folders)?;
        if let Some(k) = fm.keys().next() {
            return Err(LinkError::invalid_parameter(format!(
                "{at}/{fname}.{k}: unknown field (a folder has points and folders)"
            )));
        }
    }
    Ok(())
}
