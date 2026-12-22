//! `uplink-homeassistant`: live values to Home Assistant by MQTT discovery, with commands back
//! to writable points if asked (ADR 0070), on the uplink core (`wyrm-uplink`, ADR 0074). This
//! crate is the discovery configs, the entities and the commands ([`ha`], [`decode`]).
//!
//! It is the one uplink link that writes: with `commands` on, a command Home Assistant
//! publishes becomes a `set` on a point of this site's `downstream`, within the rights of the
//! upstream's author. The link holds no write key of its own: an operator grants it `write`
//! where commands should land (`sys/links/<id>/~act/grant`, ADR 0013).
//!
//! A driver of `wyrmd` (`Portable<HomeAssistantLink>`), a process (`--features process`) or a
//! WASM component (`--features wasm`).

pub mod decode;
pub mod ha;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use wyrm_core::{Sample, TypeCode, Value};
use wyrm_link_api::{AppError, Host, Level, ListChange, ReqId, SubId};
use wyrm_uplink::platform::{
    boolean, check_topic_part, f, text, whole_in, LoginError, Map, ParseError, MQTT_SESSION,
};
use wyrm_uplink::{
    mqtt, Ctx, Def, Field, Leaf, Login, Lost, Platform, Up, Uplink, Ups, Will, SENDS_PER_FLUSH,
    SEND_CHUNK,
};

/// The link's name.
pub const NAME: &str = "uplink-homeassistant";

/// The link's app.
pub type HomeAssistantLink = Uplink<HomeAssistant>;

/// One upstream's own state: its topics and its entities.
pub struct HomeAssistant {
    topics: ha::Topics,
    ha: ha::Ha,
}

/// What the link keeps for all its upstreams.
#[derive(Default)]
pub struct Shared {
    /// The folders listed for their points' meta, folder → list; list → folder; folders whose
    /// list was refused.
    lists: BTreeMap<String, SubId>,
    list_owner: HashMap<u64, String>,
    lists_refused: BTreeSet<String>,
    /// The meta of the points in the listed folders, by key.
    metas: ha::Metas,
    /// Commands in flight: request → `(upstream, key)`.
    inflight: HashMap<u64, (String, String)>,
}

pub const FIELDS: &[Field] = &[
    f(
        "discovery_prefix",
        TypeCode::String,
        false,
        "Discovery prefix",
        "Home Assistant's MQTT discovery prefix (default homeassistant).",
        "homeassistant",
    ),
    f(
        "topic_prefix",
        TypeCode::String,
        false,
        "Topic prefix",
        "Values go to <prefix>/<site>/<path>, commands come on <prefix>/~set/<site>/<path> (default wyrm).",
        "wyrm",
    ),
    f(
        "qos",
        TypeCode::Number,
        false,
        "QoS",
        "0 (default) or 1.",
        "0",
    ),
    f(
        "commands",
        TypeCode::Bool,
        false,
        "Commands",
        "Let Home Assistant set this site's writable points (writable: write, under downstream) as switches, numbers, selects and texts, within the rights of whoever adds or edits this upstream and the write grants of this link. Whoever may publish on <prefix>/~set/# on this broker can then set them. Default off: sensors only.",
        "",
    ),
];

const ENTITIES: &str = "entities";
const COMMANDS: &str = "commands";
const COMMANDS_REFUSED: &str = "commands_refused";

fn topics_of(def: &Def, ctx: Ctx<'_>) -> ha::Topics {
    ha::Topics::new(
        def.str("discovery_prefix"),
        def.str("topic_prefix"),
        ctx.own,
        ctx.site,
        &def.name,
    )
}

/// The value a command sets on `key`, or why it may not go.
fn command_for(
    up: &mut Up,
    ha: &ha::Ha,
    key: &str,
    payload: &[u8],
    metas: &ha::Metas,
    ctx: Ctx<'_>,
) -> Result<Value, String> {
    if !up.def.flag("commands", false) {
        return Err("commands are off".into());
    }
    let site = ctx.site.ok_or("this host does not know its site")?;
    let down = format!("wy/{site}/downstream/");
    let own_node = ctx
        .own
        .is_some_and(|o| key == o || key.strip_prefix(o).is_some_and(|r| r.starts_with('/')));
    if !key.starts_with(&down) || own_node {
        return Err("only points of this site's downstream take commands".into());
    }
    if !up.covers(key) || !up.may_send(key) {
        return Err("not a point this upstream sends".into());
    }
    if !up.may_write(key) {
        return Err("outside the write rights of the upstream's author".into());
    }
    let announced = ha
        .entities
        .get(key)
        .and_then(|e| e.announced.as_ref())
        .is_some_and(|a| a.component.commands());
    let meta = metas.get(key).filter(|m| m.writable && announced);
    let meta = meta.ok_or("not a writable entity")?;
    ha::command_value(meta, payload).map_err(|e| e.to_string())
}

impl Shared {
    /// The list of `key`'s folder, for its meta, unless it is there already.
    fn ensure_list(&mut self, host: &mut dyn Host, key: &str) {
        let Some((folder, _)) = key.rsplit_once('/') else {
            return;
        };
        if self.lists.contains_key(folder) || self.lists_refused.contains(folder) {
            return;
        }
        if self.lists.len() >= ha::MAX_LISTS {
            // one warning: a folder over the bound stays without entities
            if self.lists_refused.insert(String::new()) {
                host.log(
                    Level::Warn,
                    &format!(
                        "uplink: at most {} folders listed for Home Assistant: points of further ones get no entity",
                        ha::MAX_LISTS
                    ),
                );
            }
            return;
        }
        match host.list(folder, true) {
            Ok(id) => {
                self.lists.insert(folder.to_owned(), id);
                self.list_owner.insert(id.0, folder.to_owned());
            }
            Err(e) => {
                host.log(
                    Level::Warn,
                    &format!(
                        "uplink: list {folder}: {} (its points get no entity)",
                        e.msg
                    ),
                );
                self.lists_refused.insert(folder.to_owned());
            }
        }
    }

    /// Ends the lists of folders no upstream selects now, and forgets their meta.
    fn prune_lists(&mut self, ups: &Ups<HomeAssistant>, host: &mut dyn Host) {
        let selects: Vec<String> = ups
            .values()
            .flat_map(|u| u.up.def.select.iter().cloned())
            .collect();
        let used = |folder: &str| {
            selects.iter().any(|p| {
                folder == p
                    || folder
                        .strip_prefix(p.as_str())
                        .is_some_and(|r| r.starts_with('/'))
                    || p.rsplit_once('/')
                        .is_some_and(|(parent, _)| parent == folder)
            })
        };
        let idle: Vec<String> = self.lists.keys().filter(|f| !used(f)).cloned().collect();
        for folder in idle {
            if let Some(id) = self.lists.remove(&folder) {
                host.unsubscribe(id);
                self.list_owner.remove(&id.0);
            }
            self.metas
                .retain(|k, _| k.rsplit_once('/').is_none_or(|(f, _)| f != folder));
        }
        self.lists_refused.clear();
    }

    /// A point's meta came, changed or went: every upstream that has an entity for it
    /// announces it again or clears it.
    fn meta_of(&mut self, ups: &mut Ups<HomeAssistant>, key: String, meta: Option<ha::PointMeta>) {
        let changed = match meta {
            Some(m) => {
                let same = self.metas.get(&key) == Some(&m);
                self.metas.insert(key.clone(), m);
                !same
            }
            None => self.metas.remove(&key).is_some(),
        };
        if !changed {
            return;
        }
        let present = self.metas.contains_key(&key);
        for up in ups.values_mut() {
            if present {
                up.p.ha.meta_changed(&key);
            } else {
                up.p.ha.gone(&key);
            }
        }
    }
}

impl HomeAssistant {
    /// A message on a topic the upstream subscribed to: Home Assistant's birth, or a command,
    /// kept for [`Self::run_commands`]. A retained command is old (it was left on the broker):
    /// it is never replayed onto a point.
    fn heard(&mut self, def: &Def, topic: &str, payload: &[u8], retain: bool) {
        if topic == self.topics.birth() {
            if payload == ha::BIRTH_ONLINE {
                self.ha.announce_all = true;
                self.ha.online_sent = false;
            }
            return;
        }
        let Some(key) = self.topics.command_key(topic) else {
            return;
        };
        if retain || !def.flag("commands", false) || self.ha.pending.len() >= ha::MAX_PENDING {
            self.ha.commands_refused += 1;
            return;
        }
        self.ha.pending.push_back((key, payload.to_vec()));
    }

    /// Clears, on the live session, the configs of the entities `keep` lets go (all of them:
    /// `keep` false), so Home Assistant drops them; `offline` when all go. Best effort: an
    /// upstream not connected leaves them on its broker.
    fn retire(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        keep: &dyn Fn(&Up, &str) -> bool,
    ) {
        let gone: Vec<String> = self
            .ha
            .entities
            .keys()
            .filter(|k| !keep(up, k))
            .cloned()
            .collect();
        let all = gone.len() == self.ha.entities.len();
        let mut frames = Vec::new();
        for k in gone {
            if let Some(a) = self.ha.entities.remove(&k).and_then(|e| e.announced) {
                frames.extend(mqtt::publish(&a.topic, b"", 0, true, None));
            }
        }
        if all {
            frames.extend(mqtt::publish(
                &self.topics.availability,
                ha::OFFLINE.as_bytes(),
                0,
                true,
                None,
            ));
        }
        if up.session_up() {
            for chunk in frames.chunks(SEND_CHUNK) {
                if up.send(host, now, chunk).is_err() {
                    break;
                }
            }
        }
    }

    /// Sends the commands the upstream received (at most [`ha::COMMANDS_PER_FLUSH`] at a
    /// time), each only if it may go: commands on, a point of this site's `downstream` the
    /// upstream selects and announced as an entity Home Assistant sets, writable at `write`,
    /// within its author's `write`, and a value of the point's type. The point's link answers
    /// the `set`.
    fn run_commands(&mut self, up: &mut Up, link: &mut Shared, host: &mut dyn Host, ctx: Ctx<'_>) {
        for _ in 0..ha::COMMANDS_PER_FLUSH {
            let Some((key, payload)) = self.ha.pending.pop_front() else {
                return;
            };
            let checked =
                command_for(up, &self.ha, &key, &payload, &link.metas, ctx).and_then(|v| {
                    if link.inflight.len() >= ha::MAX_INFLIGHT {
                        return Err("too many commands in flight".into());
                    }
                    host.set(&key, v).map_err(|e| e.msg)
                });
            match checked {
                Ok(req) => {
                    link.inflight.insert(req.0, (up.def.name.clone(), key));
                }
                Err(why) => {
                    self.ha.commands_refused += 1;
                    host.log(
                        Level::Warn,
                        &format!("uplink {}: a command to {key} refused: {why}", up.def.name),
                    );
                }
            }
        }
    }
}

impl Platform for HomeAssistant {
    const NAME: &'static str = NAME;
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "homeassistant";
    const DISPLAY: &'static str = "Home Assistant";
    const SECRET_ABOUT: &'static str =
        "The MQTT password (with `username`), if the broker asks for one.";
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, MQTT_SESSION];
    const LEAVES: &'static [Leaf] = &[
        Leaf {
            name: ENTITIES,
            about: "Points announced to Home Assistant now.",
        },
        Leaf {
            name: COMMANDS,
            about: "Commands from Home Assistant the points' links took.",
        },
        Leaf {
            name: COMMANDS_REFUSED,
            about: "Commands not sent (off, retained, not a writable entity, outside the \
                    author's rights, a bad payload) or refused by the point's link; the log \
                    says why.",
        },
    ];
    type Link = Shared;

    fn parse(
        m: &Map,
        _site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        for (k, default) in [
            ("discovery_prefix", "homeassistant"),
            ("topic_prefix", "wyrm"),
        ] {
            let v = text(m, k)?.unwrap_or_else(|| default.into());
            check_topic_part(&v, k)?;
            extra.insert(k.into(), Value::Str(v));
        }
        let qos: u64 = whole_in(m, "qos", 0, 0, 1)?;
        extra.insert("qos".into(), Value::UInt(qos));
        extra.insert(
            "commands".into(),
            Value::Bool(boolean(m, "commands", false)?),
        );
        Ok(())
    }

    fn new(def: &Def, ctx: Ctx<'_>) -> Self {
        HomeAssistant {
            topics: topics_of(def, ctx),
            ha: ha::Ha::default(),
        }
    }

    fn login(
        &self,
        def: &Def,
        _now: u64,
        _ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<Login, LoginError> {
        Ok(Login {
            will: Some(Will {
                topic: self.topics.availability.clone(),
                payload: ha::OFFLINE.as_bytes().to_vec(),
                // Home Assistant reads the availability topic when it starts
                retain: true,
            }),
            ..Login::plain(def, secret)
        })
    }

    fn session_up(&mut self, def: &Def) -> Vec<(String, u8)> {
        // its birth asks for every config again; commands only when they are on
        let mut filters = vec![(self.topics.birth(), 0)];
        if def.flag("commands", false) {
            filters.push((self.topics.commands_filter(), 0));
        }
        self.ha.announce_all = true;
        self.ha.online_sent = false;
        filters
    }

    fn message(
        &mut self,
        def: &Def,
        _host: &mut dyn Host,
        topic: &str,
        payload: &[u8],
        retain: bool,
    ) {
        self.heard(def, topic, payload, retain);
    }

    fn take(
        &mut self,
        link: &mut Shared,
        host: &mut dyn Host,
        key: &str,
        s: &Sample,
        _ctx: Ctx<'_>,
    ) {
        if self.ha.saw(key, s) {
            link.ensure_list(host, key);
        } else {
            self.ha.full = true;
        }
    }

    /// `online`, the configs that are due (cleared ones as empty retained messages), then the
    /// queued values, retained, as `{"v", "q", "t"}`.
    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        ctx: Ctx<'_>,
        link: &Shared,
    ) -> Result<(), Lost> {
        let metas = &link.metas;
        let qos = u8::from(up.def.uint("qos", 0) == 1);
        let commands = up.def.flag("commands", false);
        if self.ha.full {
            self.ha.full = false;
            host.log(
                Level::Warn,
                &format!(
                    "uplink {}: at most {} entities: further points are sent without one",
                    up.def.name,
                    ha::MAX_ENTITIES
                ),
            );
        }
        let mut frames = Vec::new();
        let mut sends = 0;
        if !self.ha.online_sent {
            let topic = self.topics.availability.clone();
            if let Some(f) = up.publish_frame(now, &topic, ha::ONLINE.as_bytes(), qos, true) {
                frames.extend(f);
                self.ha.online_sent = true;
            }
        }
        if std::mem::take(&mut self.ha.announce_all) {
            for e in self.ha.entities.values_mut() {
                e.dirty = true;
            }
        }
        let due: Vec<String> = self
            .ha
            .entities
            .iter()
            .filter(|(_, e)| e.dirty)
            .map(|(k, _)| k.clone())
            .collect();
        for key in due {
            if frames.len() >= SEND_CHUNK {
                up.send(host, now, &std::mem::take(&mut frames))?;
                sends += 1;
                if sends >= SENDS_PER_FLUSH {
                    return Ok(());
                }
            }
            let Some(e) = self.ha.entities.get_mut(&key) else {
                continue;
            };
            if e.gone {
                if let Some(old) = e.announced.take() {
                    frames.extend(mqtt::publish(&old.topic, b"", 0, true, None));
                }
                self.ha.entities.remove(&key);
                continue;
            }
            // without its meta it waits: the list of its folder brings it
            let Some(meta) = metas.get(&key) else {
                continue;
            };
            let next = ha::announce(&self.topics, &key, meta, commands, qos, ctx.site);
            let old = e.announced.take();
            let first = old.is_none();
            if let Some(old) = &old {
                if next.as_ref().is_none_or(|n| n.topic != old.topic) {
                    frames.extend(mqtt::publish(&old.topic, b"", 0, true, None));
                }
            }
            let Some(next) = next else {
                // a type that makes no entity
                e.dirty = false;
                continue;
            };
            let last = e.last.clone();
            let Some(f) = up.publish_frame(now, &next.topic, next.config.as_bytes(), qos, true)
            else {
                // the QoS 1 window is full: on a later flush
                if let Some(e) = self.ha.entities.get_mut(&key) {
                    e.announced = old;
                }
                break;
            };
            frames.extend(f);
            if let Some(e) = self.ha.entities.get_mut(&key) {
                e.announced = Some(next);
                e.dirty = false;
            }
            // a value sent before the meta came has an enum's index, not its name
            if let (true, Some(s)) = (first, last) {
                let p = ha::state_payload(Some(meta), &s);
                if let Some(f) =
                    up.publish_frame(now, &self.topics.state(&key), p.as_bytes(), qos, true)
                {
                    frames.extend(f);
                }
            }
        }
        while !up.queue.is_empty() {
            if frames.len() >= SEND_CHUNK {
                up.send(host, now, &std::mem::take(&mut frames))?;
                sends += 1;
                if sends >= SENDS_PER_FLUSH {
                    return Ok(());
                }
            }
            let Some(item) = up.queue.front() else {
                break;
            };
            let topic = self.topics.state(&item.key);
            let payload = ha::state_payload(metas.get(&item.key), &item.s);
            let Some(f) = up.publish_frame(now, &topic, payload.as_bytes(), qos, true) else {
                break;
            };
            frames.extend(f);
            up.queue.pop_front();
            up.published += 1;
            up.last_publish = now;
        }
        up.send(host, now, &frames)
    }

    fn after_tick(&mut self, up: &mut Up, link: &mut Shared, host: &mut dyn Host, ctx: Ctx<'_>) {
        if !self.ha.pending.is_empty() {
            self.run_commands(up, link, host, ctx);
        }
    }

    fn closed(&mut self) {
        self.ha.online_sent = false;
        self.ha.pending.clear();
    }

    fn edited(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        old: &Def,
        moved: bool,
        ctx: Ctx<'_>,
    ) {
        let moved = moved
            || old.str("discovery_prefix") != up.def.str("discovery_prefix")
            || old.str("topic_prefix") != up.def.str("topic_prefix");
        // entities the edit lets go are cleared on the old session (all of them when the
        // broker or the topics move: the new place gets them anew)
        self.retire(up, host, now, &|u, k| {
            !moved && u.covers(k) && u.may_send_now(k)
        });
        self.topics = topics_of(&up.def, ctx);
    }

    fn removed(&mut self, up: &mut Up, host: &mut dyn Host, now: u64) {
        self.retire(up, host, now, &|_, _| false);
    }

    fn changed(link: &mut Shared, ups: &mut Ups<Self>, host: &mut dyn Host) {
        link.inflight.retain(|_, (n, _)| ups.contains_key(n));
        link.prune_lists(ups, host);
    }

    fn leaf(&self, name: &str) -> u64 {
        match name {
            ENTITIES => self.ha.announced(),
            COMMANDS => self.ha.commands_ok,
            _ => self.ha.commands_refused,
        }
    }

    fn on_reply(
        link: &mut Shared,
        ups: &mut Ups<Self>,
        host: &mut dyn Host,
        req: ReqId,
        result: Result<Value, AppError>,
    ) {
        let Some((name, key)) = link.inflight.remove(&req.0) else {
            return;
        };
        let Some(up) = ups.get_mut(&name) else {
            return;
        };
        match result {
            Ok(_) => up.p.ha.commands_ok += 1,
            Err(e) => {
                up.p.ha.commands_refused += 1;
                host.log(
                    Level::Warn,
                    &format!("uplink {name}: a command to {key}: {}", e.msg),
                );
            }
        }
    }

    fn on_list(
        link: &mut Shared,
        ups: &mut Ups<Self>,
        _host: &mut dyn Host,
        sub: SubId,
        change: ListChange,
    ) {
        let Some(folder) = link.list_owner.get(&sub.0).cloned() else {
            return;
        };
        let key = |n: &str| format!("{folder}/{n}");
        match change {
            ListChange::Refreshed(children) => {
                let now: BTreeMap<String, Option<ha::PointMeta>> = children
                    .iter()
                    .map(|(n, m)| (key(n), ha::point_meta(m)))
                    .collect();
                let before: Vec<String> = link
                    .metas
                    .keys()
                    .filter(|k| k.rsplit_once('/').is_some_and(|(f, _)| f == folder))
                    .filter(|k| !now.contains_key(*k))
                    .cloned()
                    .collect();
                for k in before {
                    link.meta_of(ups, k, None);
                }
                for (k, m) in now {
                    link.meta_of(ups, k, m);
                }
            }
            ListChange::Added(n, m) | ListChange::Changed(n, m) => {
                link.meta_of(ups, key(&n), ha::point_meta(&m));
            }
            ListChange::Removed(n) => link.meta_of(ups, key(&n), None),
            // the link is gone: its entities stay, unavailable by quality and time
            ListChange::Disconnected => {}
        }
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(HomeAssistantLink);
