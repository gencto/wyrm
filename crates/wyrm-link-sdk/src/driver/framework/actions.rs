//! The `add_*`, `add_folder` and framework actions run on a node.

use super::*;

impl Core {
    /// Add device `name` of `cfg` (checked) to `conn` and declare it; the
    /// caller re-plans the connection (once for many: arrivals).
    pub(super) async fn insert_dev(
        &mut self,
        conn: &str,
        name: String,
        cfg: CfgRef,
        display: Option<String>,
    ) -> Result<()> {
        diag_reserved(self.drv, &name)?;
        let lvl = self.drv.dev();
        let c = self.conn_mut(conn)?;
        if c.devices.contains_key(&name) {
            return Err(LinkError::invalid_parameter(format!("{name} exists")));
        }
        c.devices.insert(
            name.clone(),
            DevEntry {
                slot: Slot::valid(lvl, cfg).named(display),
                enabled: true,
                token: run_token(),
                points: BTreeMap::new(),
                folders: BTreeSet::new(),
            },
        );
        self.declare_dev(conn, &name).await?;
        set_status(&self.ctx, &format!("{conn}/{name}"), NodeState::New, None).await;
        self.reset_diag(conn, &name);
        Ok(())
    }

    /// `add_*`: a connection (below the root), device (below a connection)
    /// or point (below a device or folder) of `kind`.
    pub(super) async fn add_child(&mut self, at: &At<'_>, kind: &str, args: &Value) -> Result<()> {
        let (name, params) = split_name(args)?;
        let mut params = map_of(&params);
        let display = take_display(&mut params)?.flatten();
        let params = Value::Map(params);
        match at {
            At::Root => {
                if self.conns.contains_key(&name) {
                    return Err(LinkError::invalid_parameter(format!("{name} exists")));
                }
                let lvl = self.drv.conn();
                let cfg = lvl.parse(kind, &params)?;
                self.conns.insert(
                    name.clone(),
                    ConnEntry {
                        slot: Slot::valid(lvl, cfg).named(display),
                        enabled: true,
                        imported: false,
                        devices: BTreeMap::new(),
                        run: None,
                    },
                );
                self.declare_conn(&name).await?;
                self.bring_up(&name).await;
            }
            At::Conn(conn) => {
                diag_reserved(self.drv, &name)?;
                let cfg = self.drv.dev().parse(kind, &params)?;
                self.insert_dev(conn, name, cfg, display).await?;
                self.replan(conn).await;
            }
            At::Dev(conn, dev) | At::Folder(conn, dev, _) => {
                let folder = match at {
                    At::Folder(_, _, f) => f.clone(),
                    _ => Folder::new(),
                };
                diag_reserved(self.drv, &name)?;
                let lvl = self.drv.point();
                let cfg = lvl.parse(kind, &params)?;
                let d = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                if let Some(p) = d.points.get(&name) {
                    // Ids are unique on the device: plans and writes go by id.
                    return Err(LinkError::invalid_parameter(if p.folder == folder {
                        format!("{name} exists")
                    } else {
                        format!("{name} exists on this device (at {})", d.rel(&name))
                    }));
                }
                if d.taken(&folder, &name) {
                    return Err(LinkError::invalid_parameter(format!(
                        "{name} exists (a folder)"
                    )));
                }
                let entry = PointEntry {
                    slot: Slot::valid(lvl, cfg).named(display),
                    folder,
                };
                d.points.insert(name.clone(), entry);
                self.declare_point(conn, dev, &name).await?;
                self.replan(conn).await;
            }
            At::Point(..) => return Err(LinkError::not_supported("add below a point")),
        }
        Ok(())
    }

    /// `add_folder {name}` below a device or folder.
    pub(super) async fn add_folder(
        &mut self,
        conn: &str,
        dev: &str,
        folder: Folder,
        args: &Value,
    ) -> Result<()> {
        let (name, rest) = split_name(args)?;
        if let Some(k) = map_of(&rest).keys().next() {
            return Err(LinkError::invalid_parameter(format!(
                "{k}: unknown field (a folder has a name only)"
            )));
        }
        folder_name(self.drv, &name)?;
        if folder.len() >= MAX_FOLDER_DEPTH {
            return Err(LinkError::invalid_parameter(format!(
                "folders nest at most {MAX_FOLDER_DEPTH} deep"
            )));
        }
        let d = self
            .conn_mut(conn)?
            .devices
            .get_mut(dev)
            .ok_or_else(|| LinkError::not_found(dev.to_owned()))?;
        if d.taken(&folder, &name) {
            return Err(LinkError::invalid_parameter(format!("{name} exists")));
        }
        let f = child(&folder, &name);
        d.folders.insert(f.clone());
        self.declare_folder(conn, dev, &f).await
    }

    pub(super) async fn invoke_action(
        &mut self,
        parts: &[String],
        action: &str,
        args: Value,
        out: ReplySink,
    ) -> Result<()> {
        let path = parts.join("/");
        if let Some(found) = self.find_action(parts, action) {
            return self.run_action(found, action, args, out).await;
        }
        let at = self.resolve(parts)?;
        match (&at, action) {
            (At::Root, "export") => return out.reply(self.export()).await,
            (At::Conn(..) | At::Dev(..) | At::Folder(..), "export") => {
                return out.reply(self.export_branch(&at)?).await
            }
            (At::Root, "rescan") if self.drv.rescan().is_some() => {
                return out.reply(self.rescan().await?).await
            }
            (At::Dev(conn, dev), ADD_FOLDER) if self.drv.folders() => {
                self.add_folder(conn, dev, Folder::new(), &args).await?;
            }
            (At::Folder(conn, dev, f), ADD_FOLDER) => {
                self.add_folder(conn, dev, f.clone(), &args).await?;
            }
            _ if action.starts_with("add_") => {
                let Some(kind) = self.add_kind(&at, action) else {
                    return Err(LinkError::not_supported(format!("{path}/~act/{action}")));
                };
                self.add_child(&at, kind, &args).await?;
            }
            (At::Conn(conn), "edit") => {
                // Validate first; a rejected edit changes nothing.
                let slot = &self.conn_mut(conn)?.slot;
                let (old, kind, schema) = (slot.raw.clone(), slot.kind.clone(), slot.schema());
                // a new name alone says nothing of the address
                let entered = map_of(&args).keys().any(|k| k != DISPLAY);
                let (args, display) = edit_display(&args, &old, &slot.display)?;
                let lvl = self.drv.conn();
                let cfg = lvl.parse(&kind, &keep_secrets(&schema, &old, &args))?;
                let drv = self.drv;
                let c = self.conn_mut(conn)?;
                // the same address, entered by a person now: a driver that waited for it opens
                // the connection with it
                let imported = c.imported;
                c.imported &= !entered;
                let confirmed = imported && entered && drv.reads_imported() && marks_address(drv);
                if !confirmed && c.slot.cfg.as_ref().is_some_and(|c| c.same(&*cfg)) {
                    // A new name alone restarts nothing.
                    if c.slot.display != display {
                        c.slot.display = display;
                        self.declare_conn(conn).await?;
                    }
                    return Ok(());
                }
                self.tear_down(conn).await;
                self.conn_mut(conn)?.slot = Slot::valid(lvl, cfg).named(display);
                self.declare_conn(conn).await?;
                self.bring_up(conn).await;
            }
            (At::Dev(conn, dev), "edit") => {
                let (old, kind, schema, name) = self
                    .conn_mut(conn)?
                    .devices
                    .get(dev.as_str())
                    .map(|d| {
                        let s = &d.slot;
                        (s.raw.clone(), s.kind.clone(), s.schema(), s.display.clone())
                    })
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                let (args, display) = edit_display(&args, &old, &name)?;
                let lvl = self.drv.dev();
                let cfg = lvl.parse(&kind, &keep_secrets(&schema, &old, &args))?;
                let d = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                if d.slot.cfg.as_ref().is_some_and(|c| c.same(&*cfg)) {
                    if d.slot.display != display {
                        d.slot.display = display;
                        self.declare_dev(conn, dev).await?;
                    }
                    return Ok(());
                }
                d.slot = Slot::valid(lvl, cfg).named(display);
                d.token = run_token();
                self.declare_dev(conn, dev).await?;
                self.replan(conn).await;
            }
            (At::Point(conn, dev, pt), "edit") => {
                let (old, kind, schema, name) = self
                    .conn_mut(conn)?
                    .devices
                    .get(dev.as_str())
                    .and_then(|d| d.points.get(pt.as_str()))
                    .map(|p| {
                        let s = &p.slot;
                        (s.raw.clone(), s.kind.clone(), s.schema(), s.display.clone())
                    })
                    .ok_or_else(|| LinkError::not_found((*pt).clone()))?;
                let (args, display) = edit_display(&args, &old, &name)?;
                let lvl = self.drv.point();
                let cfg = lvl.parse(&kind, &keep_secrets(&schema, &old, &args))?;
                let p = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .and_then(|d| d.points.get_mut(pt.as_str()))
                    .ok_or_else(|| LinkError::not_found((*pt).clone()))?;
                if p.slot.cfg.as_ref().is_some_and(|c| c.same(&*cfg)) {
                    if p.slot.display != display {
                        p.slot.display = display;
                        self.declare_point(conn, dev, pt).await?;
                    }
                    return Ok(());
                }
                p.slot = Slot::valid(lvl, cfg).named(display);
                self.declare_point(conn, dev, pt).await?;
                self.replan(conn).await;
            }
            (At::Conn(conn), "remove") => {
                self.conn_mut(conn)?;
                self.tear_down(conn).await;
                self.conns.remove(conn.as_str());
                self.ctx.remove_node(conn).await?;
            }
            (At::Dev(conn, dev), "remove") => {
                self.conn_mut(conn)?
                    .devices
                    .remove(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                self.ctx.remove_node(&format!("{conn}/{dev}")).await?;
                if let Some(run) = self.conns.get(conn.as_str()).and_then(|c| c.run.as_ref()) {
                    diag::remove_dev(&run.book, dev);
                }
                self.replan(conn).await;
            }
            (At::Folder(conn, dev, folder), "remove") => {
                // The folder with everything in it; polling stops with the
                // new plan, the saved tree follows (`on_invoke`).
                let d = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                d.folders.retain(|f| !f.starts_with(folder));
                d.points.retain(|_, p| !p.folder.starts_with(folder));
                self.ctx
                    .remove_node(&below(&format!("{conn}/{dev}"), folder))
                    .await?;
                self.replan(conn).await;
            }
            (At::Point(conn, dev, pt), "remove") => {
                let d = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*pt).clone()))?;
                let rel = d.rel(pt);
                d.points
                    .remove(pt.as_str())
                    .ok_or_else(|| LinkError::not_found((*pt).clone()))?;
                self.ctx.remove_node(&format!("{conn}/{dev}/{rel}")).await?;
                self.replan(conn).await;
            }
            (At::Conn(conn), "restart") => {
                self.conn_mut(conn)?;
                self.tear_down(conn).await;
                self.bring_up(conn).await;
            }
            (At::Dev(conn, dev), "restart") => {
                self.dev_mut(conn, dev)?.token = run_token();
                self.reset_diag(conn, dev);
                self.replan(conn).await;
            }
            (At::Conn(conn), a @ ("start" | "stop")) => {
                let on = a == "start";
                if self.conn_mut(conn)?.enabled == on {
                    return Ok(());
                }
                self.tear_down(conn).await;
                self.conn_mut(conn)?.enabled = on;
                self.declare_run_toggle(conn, on).await?;
                self.bring_up(conn).await;
            }
            (At::Dev(conn, dev), a @ ("start" | "stop")) => {
                let on = a == "start";
                let d = self
                    .conn_mut(conn)?
                    .devices
                    .get_mut(dev.as_str())
                    .ok_or_else(|| LinkError::not_found((*dev).clone()))?;
                if d.enabled == on {
                    return Ok(());
                }
                d.enabled = on;
                if on {
                    d.token = run_token();
                }
                let base = format!("{conn}/{dev}");
                self.declare_run_toggle(&base, on).await?;
                if on {
                    // `New` first: the owner, on the new plan, starts from
                    // scratch for this device and publishes `Connected`.
                    set_status(&self.ctx, &base, NodeState::New, None).await;
                    self.reset_diag(conn, dev);
                    self.replan(conn).await;
                } else {
                    // The plan first: nothing of it publishes after the mark.
                    self.replan(conn).await;
                    set_status(&self.ctx, &base, NodeState::Stopped, None).await;
                    let paths = Self::point_paths(
                        conn,
                        dev,
                        &self.conns[conn.as_str()].devices[dev.as_str()],
                    );
                    mark(&self.ctx, paths, Quality::Bad, QUAL_DISCONNECTED).await;
                }
            }
            _ => return Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
        Ok(())
    }
}

/// `edit` args without `display`, and the node's name after the edit: an
/// edit that leaves `display` out keeps the current one, `null` or empty
/// text clears it. An edit of `display` alone is a rename: the params stay
/// `old` (the stored ones), so nothing goes back to a default.
fn edit_display(
    args: &Value,
    old: &Value,
    current: &Option<String>,
) -> Result<(Value, Option<String>)> {
    let mut m = map_of(args);
    let Some(given) = take_display(&mut m)? else {
        return Ok((Value::Map(m), current.clone()));
    };
    if m.is_empty() {
        return Ok((old.clone(), given));
    }
    Ok((Value::Map(m), given))
}
