//! Profiles (`pub/<profile>/~meta`): put, remove and the queryable that
//! answers them.

use super::*;

/// Queries waiting per admin queryable (profiles, signing keys,
/// replication): as many as Zenoh's default FIFO held. One more blocked the
/// querier's thread there; here it finds the queue full and is dropped, so
/// a Zenoh thread never waits for the admin (docs/backlog.md §14).
pub(crate) const ADMIN_QUERY_QUEUE: usize = 256;

fn profile_key(site: &str, name: &str) -> String {
    format!("wy/{site}/pub/{name}/~meta")
}

/// `wy/<site>/pub/**` (spec 01/02): `<name>/~meta` answers the CBOR
/// `ProfileDef`; with `?expand=true` the profile with its `extends` chain
/// folded in (no `extends` left). A wildcard `get` answers every match.
pub(super) async fn serve_profiles(ctl: Arc<Control>, session: Session) {
    let key = format!("wy/{}/pub/**", ctl.cfg.site);
    // a handler that never blocks the querier's thread (docs/backlog.md §14)
    let declared = wyrm_client::queryable::bounded(&key, ADMIN_QUERY_QUEUE)
        .complete(true)
        .declare(&session)
        .await;
    let (_q, mut rx) = match declared {
        Ok(d) => d,
        Err(e) => {
            warn!("profiles queryable: {e}");
            return;
        }
    };
    while let Some(query) = rx.recv().await {
        answer_profiles(&ctl, &query).await;
    }
}

async fn answer_profiles(ctl: &Control, q: &zenoh::query::Query) {
    use wyrm_core::profile::{self, ProfileDef};
    let reg = ctl.registry();
    let site = &ctl.cfg.site;
    let expand = q
        .parameters()
        .as_str()
        .split('&')
        .any(|kv| kv == "expand=true");
    let names: Vec<String> = profile::builtins()
        .into_iter()
        .map(|(n, _)| n.to_owned())
        .chain(reg.profiles.keys().cloned())
        .collect();
    let qk = q.key_expr();
    let mut found = false;
    for name in names {
        let k = profile_key(site, &name);
        if !zenoh::key_expr::keyexpr::new(&k).is_ok_and(|k| k.intersects(qk)) {
            continue;
        }
        let Some(p) = reg.profile(&name) else {
            continue;
        };
        let out = if expand {
            let start = NodeMeta {
                is: p.extends.clone().map(Profile::Name),
                ..p.meta.clone()
            };
            let mut meta = profile::expand(&start, |n| reg.profile(n));
            meta.is = None;
            ProfileDef {
                meta,
                extends: None,
            }
        } else {
            p
        };
        let ok = wyrm_core::codec::to_vec(&wyrm_core::Attachment::with_status(Status::Ok));
        if let (Ok(bytes), Ok(ok)) = (wyrm_core::codec::to_vec(&out), ok) {
            if let Err(e) = q.reply(&k, bytes).attachment(ok).await {
                debug!("reply {k}: {e}");
            }
            found = true;
        }
    }
    if !found && !qk.as_str().contains('*') {
        let att = wyrm_core::Attachment::with_status(Status::NotFound);
        if let Ok(a) = wyrm_core::codec::to_vec(&att) {
            let _ = q
                .reply(q.key_expr().clone(), Vec::<u8>::new())
                .attachment(a)
                .await;
        }
    }
}

impl Admin {
    /// `profiles/~act/put {name, profile: CBOR ProfileDef}`; publishes the
    /// new profile on `pub/<name>/~meta` for subscribers.
    pub(super) async fn put_profile(&self, a: PutProfile, sub: &str) -> wyrm_link_sdk::Result<()> {
        let (name, cbor) = (a.name, a.profile);
        self.ctl
            .apply(Op::PutProfile {
                name: name.clone(),
                cbor: cbor.clone(),
            })
            .map_err(rejected)?;
        self.ctl
            .record(sub, AuditOp::ProfilePut, &name, Status::Ok, "");
        let key = profile_key(&self.ctl.cfg.site, &name);
        if let Err(e) = self.ctx.client().put(&key, cbor).await {
            debug!("publish {key}: {e}");
        }
        Ok(())
    }

    pub(super) async fn remove_profile(
        &self,
        a: RemoveProfile,
        sub: &str,
    ) -> wyrm_link_sdk::Result<()> {
        let name = a.name;
        self.ctl
            .apply(Op::RemoveProfile(name.clone()))
            .map_err(rejected)?;
        self.ctl
            .record(sub, AuditOp::ProfileRemove, &name, Status::Ok, "");
        let key = profile_key(&self.ctl.cfg.site, &name);
        if let Err(e) = self.ctx.client().delete(&key).await {
            debug!("delete {key}: {e}");
        }
        Ok(())
    }
}
