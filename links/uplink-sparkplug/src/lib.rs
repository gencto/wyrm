//! `uplink-sparkplug`: live values to a Sparkplug B 3.0 host (ADR 0035), on the uplink core
//! (`wyrm-uplink`, ADR 0074). This crate is the births, the sequence numbers, the rebirth
//! commands and the payload ([`payload`], a protobuf writer of its own).
//!
//! The site is an edge node (`spBv1.0/<group>/…/<edge_node>`); a link under `downstream` is a
//! device (`dataflows` and `storage` are devices of their own, another site's link is
//! `<site>.<link>`). A session opens with a new `bdSeq` kept in the link's store, its will is
//! the NDEATH; NBIRTH, a DBIRTH per device with every metric it has shown, then DDATA.
//!
//! A driver of `wyrmd` (`Portable<SparkplugLink>`), a process (`--features process`) or a WASM
//! component (`--features wasm`).

pub mod payload;

use std::collections::{BTreeMap, BTreeSet};

use wyrm_core::{Sample, TypeCode, Value};
use wyrm_link_api::{AppError, Host, Level};
use wyrm_uplink::platform::{
    check_id, device_and_metric, f, text, LoginError, Map, ParseError, MQTT_SESSION,
};
use wyrm_uplink::{
    store, Ctx, Def, Field, Login, Lost, Platform, Up, Uplink, Will, SENDS_PER_FLUSH, SEND_CHUNK,
};

use payload::{DataType, Metric};

/// The link's app.
pub type SparkplugLink = Uplink<Sparkplug>;

/// The slot of the link's store that keeps an upstream's birth/death sequence.
const BDSEQ: &str = "bdseq";

/// A metric a device has shown: the type it was born with, the last value and time.
struct Known {
    ty: Option<DataType>,
    v: Value,
    t_ms: u64,
}

/// One upstream's own state: the edge node's session.
#[derive(Default)]
pub struct Sparkplug {
    bd_seq: u64,
    seq: u64,
    /// Device → metric → what was last seen (the BIRTH set).
    known: BTreeMap<String, BTreeMap<String, Known>>,
    born: BTreeSet<String>,
    node_born: bool,
}

pub const FIELDS: &[Field] = &[
    f(
        "group_id",
        TypeCode::String,
        false,
        "Group ID",
        "spBv1.0/<group>/… (default wyrm).",
        "wyrm",
    ),
    f(
        "edge_node_id",
        TypeCode::String,
        false,
        "Edge node ID",
        "Default: the site's name.",
        "",
    ),
];

/// The next `bdSeq` of an upstream (0 the first time), kept so a new session's NBIRTH never
/// repeats the last one's. `Err`: it is not kept, and the session must not open with it (a
/// restart would send the same `bdSeq` again, and the host application would take the next
/// NDEATH for the wrong session).
pub fn next_bdseq(host: &mut dyn Host, name: &str) -> Result<u64, AppError> {
    let last =
        store::slot_get(host, BDSEQ, name).and_then(|b| b.try_into().ok().map(u64::from_le_bytes));
    let next = last.map_or(0, |l| (l + 1) % 256);
    store::slot_put(host, BDSEQ, name, &next.to_le_bytes())?;
    Ok(next)
}

fn topic(def: &Def, kind: &str, device: Option<&str>) -> String {
    let (g, n) = (def.str("group_id"), def.str("edge_node_id"));
    match device {
        Some(d) => format!("{}/{g}/{kind}/{n}/{d}", payload::NAMESPACE),
        None => format!("{}/{g}/{kind}/{n}", payload::NAMESPACE),
    }
}

impl Sparkplug {
    fn next_seq(&mut self) -> u64 {
        let s = self.seq;
        self.seq = (self.seq + 1) % 256;
        s
    }
}

impl Platform for Sparkplug {
    const NAME: &'static str = "uplink-sparkplug";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const KIND: &'static str = "sparkplug";
    const DISPLAY: &'static str = "Sparkplug B";
    const SECRET_ABOUT: &'static str =
        "The MQTT password (with `username`), if the broker asks for one.";
    const FIELDS: &'static [&'static [Field]] = &[FIELDS, MQTT_SESSION];
    const SLOT: Option<&'static str> = Some(BDSEQ);
    type Link = ();

    fn parse(
        m: &Map,
        site: Option<&str>,
        extra: &mut Map,
        _url: &mut Option<String>,
    ) -> Result<(), ParseError> {
        let group = text(m, "group_id")?.unwrap_or_else(|| "wyrm".into());
        check_id(&group, "group_id")?;
        extra.insert("group_id".into(), Value::Str(group));
        let node = match text(m, "edge_node_id")? {
            Some(n) => n,
            None => site
                .ok_or(ParseError::NeedsSite("edge_node_id"))?
                .to_owned(),
        };
        check_id(&node, "edge_node_id")?;
        extra.insert("edge_node_id".into(), Value::Str(node));
        Ok(())
    }

    fn new(_def: &Def, _ctx: Ctx<'_>) -> Self {
        Sparkplug::default()
    }

    fn open(&mut self, def: &Def, host: &mut dyn Host) -> Result<(), Lost> {
        match next_bdseq(host, &def.name) {
            Ok(b) => self.bd_seq = b,
            // no session with a bdSeq that is not kept; tried again after the backoff
            Err(e) => return Err(Lost::Reconnect(format!("bdSeq not kept: {e}"))),
        }
        self.seq = 0;
        Ok(())
    }

    fn login(
        &self,
        def: &Def,
        now: u64,
        _ctx: Ctx<'_>,
        secret: Option<&str>,
    ) -> Result<Login, LoginError> {
        Ok(Login {
            will: Some(Will {
                topic: topic(def, "NDEATH", None),
                payload: payload::payload(now / 1000, None, Some(self.bd_seq), &[]),
                retain: false,
            }),
            ..Login::plain(def, secret)
        })
    }

    fn session_up(&mut self, def: &Def) -> Vec<(String, u8)> {
        vec![
            (topic(def, "NCMD", None), 0),
            (topic(def, "DCMD", Some("+")), 0),
        ]
    }

    fn message(
        &mut self,
        def: &Def,
        host: &mut dyn Host,
        topic: &str,
        payload: &[u8],
        _retain: bool,
    ) {
        if !topic.contains("CMD/") {
            return;
        }
        let rebirth = payload::command_metrics(payload)
            .unwrap_or_default()
            .into_iter()
            .any(|(n, on)| on && (n == payload::REBIRTH || n == payload::DEVICE_REBIRTH));
        if rebirth {
            host.log(
                Level::Info,
                &format!("uplink {}: rebirth requested", def.name),
            );
            self.node_born = false;
            self.born.clear();
        }
    }

    /// Remembers the metric for the device's BIRTH; a type change means a new BIRTH.
    fn take(&mut self, _link: &mut (), _host: &mut dyn Host, key: &str, s: &Sample, ctx: Ctx<'_>) {
        let Some((device, metric)) = device_and_metric(key, ctx.site) else {
            return;
        };
        let ty = DataType::of(&s.v);
        let dev = self.known.entry(device.clone()).or_default();
        match dev.get_mut(metric) {
            Some(k) => {
                if ty.is_some() && k.ty.is_some() && ty != k.ty {
                    k.ty = ty;
                    self.born.remove(&device);
                } else if k.ty.is_none() {
                    k.ty = ty;
                }
                k.v = s.v.clone();
                k.t_ms = s.t / 1000;
            }
            None => {
                dev.insert(
                    metric.to_owned(),
                    Known {
                        ty,
                        v: s.v.clone(),
                        t_ms: s.t / 1000,
                    },
                );
                self.born.remove(&device);
            }
        }
    }

    fn closed(&mut self) {
        self.node_born = false;
        self.born.clear();
    }

    fn edited(
        &mut self,
        _up: &mut Up,
        _host: &mut dyn Host,
        _now: u64,
        _old: &Def,
        _moved: bool,
        _ctx: Ctx<'_>,
    ) {
        // the new subscriptions bring the current values of what is selected now
        self.known.clear();
    }

    fn flush(
        &mut self,
        up: &mut Up,
        host: &mut dyn Host,
        now: u64,
        ctx: Ctx<'_>,
        _link: &(),
    ) -> Result<(), Lost> {
        let now_ms = now / 1000;
        let mut frames = Vec::new();
        if !self.node_born {
            // NBIRTH: bdSeq and the required Node Control/Rebirth, seq 0
            self.seq = 0;
            let rebirth = Value::Bool(false);
            let m = [Metric {
                name: payload::REBIRTH,
                t_ms: now_ms,
                value: &rebirth,
                datatype: None,
                with_type: true,
            }];
            let seq = self.next_seq();
            let p = payload::payload(now_ms, Some(seq), Some(self.bd_seq), &m);
            if let Some(f) = up.publish_frame(now, &topic(&up.def, "NBIRTH", None), &p, 0, false) {
                frames.extend(f);
            }
            self.node_born = true;
            self.born.clear();
        }
        // births of devices with metrics the host has not seen
        let unborn: Vec<String> = self
            .known
            .keys()
            .filter(|d| !self.born.contains(*d))
            .cloned()
            .collect();
        let mut born_now: BTreeSet<String> = BTreeSet::new();
        for device in unborn {
            born_now.insert(device.clone());
            let metrics: Vec<(String, Value, u64, Option<DataType>)> = self.known[&device]
                .iter()
                .map(|(n, k)| (n.clone(), k.v.clone(), k.t_ms, k.ty))
                .collect();
            let ms: Vec<Metric<'_>> = metrics
                .iter()
                .map(|(n, v, t, ty)| Metric {
                    name: n,
                    t_ms: *t,
                    value: v,
                    datatype: *ty,
                    with_type: true,
                })
                .collect();
            let seq = self.next_seq();
            let p = payload::payload(now_ms, Some(seq), None, &ms);
            let t = topic(&up.def, "DBIRTH", Some(&device));
            if let Some(f) = up.publish_frame(now, &t, &p, 0, false) {
                frames.extend(f);
            }
            self.born.insert(device);
            if frames.len() >= SEND_CHUNK {
                up.send(host, now, &std::mem::take(&mut frames))?;
            }
        }
        // DDATA: the queued values, one payload per device per flush
        let mut per_device: BTreeMap<String, Vec<(String, Sample)>> = BTreeMap::new();
        let mut n = 0u64;
        let mut budget = SENDS_PER_FLUSH * SEND_CHUNK;
        while let Some(front) = up.queue.front() {
            if budget < 64 {
                break;
            }
            let dm = device_and_metric(&front.key, ctx.site).map(|(d, m)| (d, m.to_owned()));
            let Some(item) = up.queue.pop_front() else {
                break;
            };
            let Some((device, metric)) = dm else { continue };
            n += 1;
            if born_now.contains(&device) {
                // its BIRTH of this flush carries the latest value already
                continue;
            }
            budget = budget.saturating_sub(metric.len() + 32);
            per_device.entry(device).or_default().push((metric, item.s));
        }
        for (device, samples) in per_device {
            let ms: Vec<Metric<'_>> = samples
                .iter()
                .map(|(name, s)| Metric {
                    name,
                    t_ms: s.t / 1000,
                    value: &s.v,
                    datatype: None,
                    with_type: false,
                })
                .collect();
            let seq = self.next_seq();
            let p = payload::payload(now_ms, Some(seq), None, &ms);
            let t = topic(&up.def, "DDATA", Some(&device));
            if let Some(f) = up.publish_frame(now, &t, &p, 0, false) {
                frames.extend(f);
            }
            if frames.len() >= SEND_CHUNK {
                up.send(host, now, &std::mem::take(&mut frames))?;
            }
        }
        if !frames.is_empty() {
            up.send(host, now, &frames)?;
        }
        if n > 0 {
            up.published += n;
            up.last_publish = now;
        }
        Ok(())
    }
}

// Only on wasm32: natively the exports would be bare global symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export!(SparkplugLink);
