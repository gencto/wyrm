//! The tree loaded from its saved form: connections, devices and branches.

use super::*;

/// The node an action or a set names.
pub(super) enum At<'a> {
    Root,
    Conn(&'a String),
    Dev(&'a String, &'a String),
    Folder(&'a String, &'a String, Folder),
    Point(&'a String, &'a String, &'a String),
}

/// A connection of the tree (`{..Conn, kind?, enabled?, devices?}`).
pub(super) fn load_conn<D: Driver>(cn: &str, cv: &Value) -> Result<ConnEntry<D>> {
    valid_name(cn)?;
    let mut cm = map_of(cv);
    let enabled = is_enabled(&mut cm);
    let devs_raw = take(&mut cm, "devices")
        .map(|v| map_of(&v))
        .unwrap_or_default();
    let mut devices = BTreeMap::new();
    for (dn, dv) in devs_raw {
        let entry = load_dev::<D>(cn, &dn, &dv)?;
        devices.insert(dn, entry);
    }
    Ok(ConnEntry {
        slot: Slot::parse(Value::Map(cm)),
        enabled,
        devices,
        run: None,
    })
}

/// A device of the tree (`{..Dev, kind?, enabled?, points, folders?}`).
pub(super) fn load_dev<D: Driver>(cn: &str, dn: &str, dv: &Value) -> Result<DevEntry<D>> {
    valid_name(dn)?;
    let mut dm = map_of(dv);
    let enabled = is_enabled(&mut dm);
    let mut points = BTreeMap::new();
    let mut folders = BTreeSet::new();
    load_branch::<D>(
        &format!("{cn}/{dn}"),
        &[],
        &mut dm,
        &mut points,
        &mut folders,
    )?;
    Ok(DevEntry {
        slot: Slot::parse(Value::Map(dm)),
        enabled,
        token: run_token(),
        points,
        folders,
    })
}

/// Load `{points, folders?}` of `folder` from `m` (the device map, or a
/// folder's), taking those keys out: the points into `points` (an id twice
/// on a device is an error), folders only with [`Driver::FOLDERS`].
pub(super) fn load_branch<D: Driver>(
    dev: &str,
    folder: &[String],
    m: &mut Map,
    points: &mut BTreeMap<String, PointEntry<D::Point>>,
    folders: &mut BTreeSet<Folder>,
) -> Result<()> {
    let at = below(dev, folder);
    let pts = take(m, "points").map(|v| map_of(&v)).unwrap_or_default();
    for (pn, pv) in pts {
        valid_name(&pn)?;
        if let Some(p) = points.get(&pn) {
            return Err(LinkError::invalid_parameter(format!(
                "{at}: point id {pn:?} is used twice on the device (also at {})",
                below(dev, &p.folder)
            )));
        }
        let entry = PointEntry {
            slot: Slot::parse(pv),
            folder: folder.to_vec(),
        };
        points.insert(pn, entry);
    }
    if !D::FOLDERS {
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
        load_branch::<D>(dev, &f, &mut fm, points, folders)?;
        if let Some(k) = fm.keys().next() {
            return Err(LinkError::invalid_parameter(format!(
                "{at}/{fname}.{k}: unknown field (a folder has points and folders)"
            )));
        }
    }
    Ok(())
}
