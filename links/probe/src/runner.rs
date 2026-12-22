//! Run a [`Scenario`] on one gateway connection and report every step.

use crate::scenario::{
    kind_of, render, same, set_value, target, to_value, unset, Expect, Kind, Scenario, Step,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wyrm_core::Value;
use wyrm_gateway_client::{Conn, Event};

/// Whole milliseconds of `d`; past `u64::MAX` (585 million years) it saturates.
fn ms_of(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

type Log = Arc<Mutex<Vec<(Instant, Event)>>>;

/// An open `list` or `subscribe` stream and what it delivered.
struct Feed {
    id: u64,
    log: Log,
    task: tokio::task::JoinHandle<()>,
}

/// One step's outcome.
#[derive(Debug, Clone)]
pub struct Row {
    pub step: usize,
    /// `None`: a step of no kind (a scenario that was not parsed).
    pub kind: Option<Kind>,
    pub target: String,
    /// `None`: skipped after an earlier failure.
    pub ok: Option<bool>,
    /// The callback's delay after the last action, or the step's time.
    pub ms: Option<u64>,
    pub detail: String,
}

impl Row {
    /// The kind's name; `?` for a step of no kind.
    pub fn kind_text(&self) -> &'static str {
        self.kind.map_or("?", Kind::name)
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub name: String,
    pub rows: Vec<Row>,
    pub ms: u64,
}

impl Report {
    pub fn count(&self, ok: Option<bool>) -> usize {
        self.rows.iter().filter(|r| r.ok == ok).count()
    }

    pub fn passed(&self) -> bool {
        self.count(Some(false)) == 0
    }

    /// One record per step (the explorer shows it as a table).
    pub fn rows_value(&self) -> Value {
        Value::Array(
            self.rows
                .iter()
                .map(|r| {
                    let mut m = BTreeMap::from([
                        ("step".to_owned(), Value::UInt(r.step as u64)),
                        ("kind".to_owned(), Value::from(r.kind_text())),
                        ("target".to_owned(), Value::from(r.target.as_str())),
                        (
                            "result".to_owned(),
                            Value::from(match r.ok {
                                Some(true) => "ok",
                                Some(false) => "FAIL",
                                None => "skip",
                            }),
                        ),
                        ("detail".to_owned(), Value::from(r.detail.as_str())),
                    ]);
                    if let Some(ms) = r.ms {
                        m.insert("ms".into(), Value::UInt(ms));
                    }
                    Value::Map(m)
                })
                .collect(),
        )
    }

    /// Lines for a terminal.
    pub fn text(&self) -> String {
        let mut out = format!(
            "{}: {} ok, {} failed, {} skipped, {} ms\n",
            self.name,
            self.count(Some(true)),
            self.count(Some(false)),
            self.count(None),
            self.ms
        );
        for r in &self.rows {
            let mark = match r.ok {
                Some(true) => "ok  ",
                Some(false) => "FAIL",
                None => "skip",
            };
            let ms = r.ms.map(|m| format!(" {m} ms")).unwrap_or_default();
            out.push_str(&format!(
                "{:>3} {mark} {:<8} {}{ms}  {}\n",
                r.step,
                r.kind_text(),
                r.target,
                r.detail
            ));
        }
        out
    }
}

wyrm_core::name_enum! {
    /// The words that make a field's name look like a secret's.
    enum SecretWord as "secret word" without codec {
        Token => "token",
        Password => "password",
        Secret => "secret",
        Key => "key",
    }
}

/// `v` with the values of secret-looking fields (`token`, `password`,
/// `secret`, `key`) hidden: a report is shown to whoever runs the probe.
fn redact(v: &Value) -> Value {
    match v {
        Value::Map(m) => Value::Map(
            m.iter()
                .map(|(k, x)| {
                    let hide = SecretWord::NAMES
                        .iter()
                        .any(|s| k.to_ascii_lowercase().contains(s));
                    (k.clone(), if hide { Value::from("***") } else { redact(x) })
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(redact).collect()),
        other => other.clone(),
    }
}

fn short(v: &Value) -> String {
    let s = format!("{:?}", redact(v));
    if s.chars().count() > 120 {
        format!("{}…", s.chars().take(120).collect::<String>())
    } else {
        s
    }
}

/// What `save_as` keeps of a result: a text as it is, any other value in
/// short; with `field`, that text (or whole number) field of a map result
/// (whole: `export`'s `json` for a later `import`, a record id).
fn kept_text(v: &Value, field: Option<&str>) -> Result<String, String> {
    match (field, v) {
        (None, Value::Str(s)) => Ok(s.clone()),
        (None, other) => Ok(short(other)),
        (Some(f), Value::Map(m)) => match m.get(f) {
            Some(Value::Str(s)) => Ok(s.clone()),
            // an id (a record of the alarm link): its decimal text
            Some(Value::UInt(n)) => Ok(n.to_string()),
            Some(Value::Int(n)) => Ok(n.to_string()),
            Some(_) => Err(format!("field {f} of the result is not a text or a number")),
            None => Err(format!("no field {f} in the result")),
        },
        (Some(f), _) => Err(format!("field {f}: the result is not a map")),
    }
}

async fn open(conn: &Conn, op: &str, key: &str) -> Result<Feed, String> {
    let mut s = conn.stream(op, key).await.map_err(|e| e.to_string())?;
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    let id = s.id;
    let task = tokio::spawn(async move {
        while let Some(ev) = s.next().await {
            let closed = ev == Event::Closed;
            sink.lock()
                .unwrap_or_else(|p| p.into_inner())
                .push((Instant::now(), ev));
            if closed {
                return;
            }
        }
    });
    Ok(Feed { id, log, task })
}

/// Wait until `log` has an event after `since` that `hit` accepts; its
/// delay after `since`.
async fn expect(
    log: &Log,
    since: Instant,
    wait: Duration,
    hit: impl Fn(&Event) -> Option<String>,
) -> Result<(u64, String), String> {
    let deadline = Instant::now() + wait;
    loop {
        {
            let l = log.lock().unwrap_or_else(|p| p.into_inner());
            for (t, ev) in l.iter().filter(|(t, _)| *t >= since) {
                if let Some(d) = hit(ev) {
                    return Ok((ms_of(*t - since), d));
                }
            }
            if l.iter().any(|(t, ev)| *t >= since && *ev == Event::Closed) {
                return Err("the stream closed".into());
            }
        }
        if Instant::now() >= deadline {
            let seen: Vec<String> = log
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .filter(|(t, _)| *t >= since)
                .map(|(_, ev)| match ev {
                    Event::Added(n, _) => format!("added {n}"),
                    Event::Changed(n, _) => format!("changed {n}"),
                    Event::Removed(n) => format!("removed {n}"),
                    Event::Sample { key, v, .. } => format!("{key} = {}", short(v)),
                    other => format!("{other:?}").chars().take(40).collect(),
                })
                .take(8)
                .collect();
            return Err(format!(
                "nothing in {} ms; since the action: [{}]",
                wait.as_millis(),
                seen.join(", ")
            ));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Run `sc`. `vars` start with `site` (and anything else the caller
/// gives); `run` is added if missing.
pub async fn run(conn: &Conn, sc: &Scenario, mut vars: BTreeMap<String, String>) -> Report {
    let started = Instant::now();
    vars.entry("run".into()).or_insert_with(|| {
        let n = wyrm_core::clock::now_ms();
        format!("{}", n % 100_000_000)
    });
    let mut watches: BTreeMap<String, Feed> = BTreeMap::new();
    let mut subs: Vec<Feed> = Vec::new();
    let mut mark = Instant::now();
    let mut failed = false;
    // a `require` found nothing: the rest does not apply
    let mut not_here = false;
    let saved: Vec<String> = sc
        .steps
        .iter()
        .filter_map(|s| Step::of(s).ok()?.save_as)
        .collect();
    let mut rows = Vec::new();
    for (i, raw) in sc.steps.iter().enumerate() {
        let step = render(raw, &vars);
        let kind = kind_of(&step);
        let target = kind.map(|k| target(&step, k)).unwrap_or_default();
        let mut row = Row {
            step: i + 1,
            kind,
            target: target.clone(),
            ok: None,
            ms: None,
            detail: String::new(),
        };
        // the step's fields; `Scenario::parse` checked them, so a step that does not read
        // here was put into `steps` by hand
        let fields = Step::of(&step);
        let cleanup = fields.as_ref().is_ok_and(|f| f.cleanup);
        if not_here {
            row.detail = "not on this site".into();
            rows.push(row);
            continue;
        }
        if failed && !cleanup {
            row.detail = "after a failure".into();
            rows.push(row);
            continue;
        }
        if let Some(var) = unset(&step, &saved) {
            row.detail = format!("{{{var}}} was not saved");
            rows.push(row);
            continue;
        }
        let t0 = Instant::now();
        let r: Result<(Option<u64>, String), String> = match (kind, fields) {
            (None, _) => Err("unknown step".into()),
            (_, Err(e)) => Err(format!("step: {e}")),
            (Some(kind), Ok(f)) => match kind {
                Kind::Require => match conn.meta(&target).await {
                    Ok(_) => Ok((None, "present".into())),
                    Err(e) if e.is(wyrm_core::Status::NotFound) => {
                        not_here = true;
                        Ok((None, "absent: the scenario does not apply here".into()))
                    }
                    Err(e) => Err(e.to_string()),
                },
                Kind::Watch if watches.contains_key(&target) => {
                    Ok((None, "already watched".into()))
                }
                Kind::Watch => match open(conn, "list", &target).await {
                    Ok(feed) => {
                        let log = feed.log.clone();
                        watches.insert(target.clone(), feed);
                        expect(&log, t0, Duration::from_secs(5), |e| match e {
                            Event::Refreshed(k) => Some(format!("{} children", k.len())),
                            _ => None,
                        })
                        .await
                        .map(|(_, d)| (None, d))
                    }
                    Err(e) => Err(e),
                },
                Kind::Unwatch => match watches.remove(&target) {
                    Some(feed) => {
                        feed.task.abort();
                        conn.unsubscribe(feed.id)
                            .await
                            .map(|_| (None, String::new()))
                            .map_err(|e| e.to_string())
                    }
                    None => Err("not watched".into()),
                },
                Kind::Sub => match open(conn, "subscribe", &target).await {
                    Ok(feed) => {
                        subs.push(feed);
                        Ok((None, String::new()))
                    }
                    Err(e) => Err(e),
                },
                Kind::Invoke | Kind::Set => {
                    mark = Instant::now();
                    let res = if kind == Kind::Invoke {
                        let action = f.action.as_deref().unwrap_or_default();
                        let args = f
                            .args
                            .as_ref()
                            .map(to_value)
                            .unwrap_or(Value::Map(BTreeMap::new()));
                        conn.invoke(&target, action, args).await
                    } else {
                        conn.set(&target, set_value(&step)).await.map(|_| None)
                    };
                    match (res, f.expect) {
                        (Ok(v), Expect::Ok) => match (f.save_as.as_deref(), &v) {
                            (Some(name), Some(v)) => kept_text(v, f.field.as_deref()).map(|s| {
                                vars.insert(name.to_owned(), s);
                                (None, short(v))
                            }),
                            _ => Ok((None, v.as_ref().map(short).unwrap_or_default())),
                        },
                        (Ok(_), Expect::Error) => Err("succeeded, an error was expected".into()),
                        (Err(e), Expect::Error) => match f.error.as_deref() {
                            Some(want) if !e.to_string().contains(want) => {
                                Err(format!("error {e}, expected one with {want:?}"))
                            }
                            _ => Ok((None, format!("refused as expected: {e}"))),
                        },
                        (Err(e), Expect::Ok) => Err(e.to_string()),
                    }
                }
                Kind::Added | Kind::Changed | Kind::Removed => match watches.get(&target) {
                    None => Err(format!("{target} is not watched (add a watch step first)")),
                    Some(feed) => {
                        let want = f.name.as_deref().unwrap_or("*").to_owned();
                        let matches = |n: &str| want == "*" || n == want;
                        let r = expect(&feed.log, mark, f.within(), |e| match (kind, e) {
                            (Kind::Added, Event::Added(n, _))
                            | (Kind::Changed, Event::Changed(n, _))
                            | (Kind::Removed, Event::Removed(n))
                                if matches(n) =>
                            {
                                Some(n.clone())
                            }
                            _ => None,
                        })
                        .await;
                        if let (Ok((_, n)), Some(var)) = (&r, f.save_as.as_deref()) {
                            vars.insert(var.to_owned(), n.clone());
                        }
                        r.map(|(ms, n)| (Some(ms), n))
                    }
                },
                Kind::Value => {
                    let equals = f.equals.as_ref().map(to_value);
                    let mut out = Err(format!("{target} is not subscribed (add a sub step first)"));
                    for feed in &subs {
                        out = expect(&feed.log, mark, f.within(), |e| match e {
                            Event::Sample { key, v, .. }
                                if *key == target && equals.as_ref().is_none_or(|w| same(w, v)) =>
                            {
                                Some(short(v))
                            }
                            _ => None,
                        })
                        .await
                        .map(|(ms, d)| (Some(ms), d));
                        if out.is_ok() {
                            break;
                        }
                    }
                    out
                }
                Kind::Meta => match conn.meta(&target).await {
                    Err(e) => Err(e.to_string()),
                    Ok(m) => {
                        let actions: Vec<String> = m
                            .actions
                            .as_ref()
                            .map(|a| a.keys().cloned().collect())
                            .unwrap_or_default();
                        let kids = m.children.clone().unwrap_or_default();
                        let mut bad = Vec::new();
                        for a in f.has_action.list() {
                            if !actions.contains(a) {
                                bad.push(format!("no action {a}"));
                            }
                        }
                        for a in f.lacks_action.list() {
                            if actions.contains(a) {
                                bad.push(format!("action {a}"));
                            }
                        }
                        for c in f.has_child.list() {
                            if !kids.contains(c) {
                                bad.push(format!("no child {c}"));
                            }
                        }
                        for c in f.lacks_child.list() {
                            if kids.contains(c) {
                                bad.push(format!("child {c}"));
                            }
                        }
                        if let Some(t) = f.ty.as_deref() {
                            let has = m.ty.map(|t| t.name()).unwrap_or("none");
                            if has != t {
                                bad.push(format!("type {has}, not {t}"));
                            }
                        }
                        if bad.is_empty() {
                            Ok((
                                None,
                                format!("{} actions, {} children", actions.len(), kids.len()),
                            ))
                        } else {
                            Err(bad.join("; "))
                        }
                    }
                },
                Kind::Children => match conn.children(&target).await {
                    Err(e) => Err(e.to_string()),
                    Ok(kids) => {
                        let names: Vec<String> = kids.into_iter().map(|(n, _)| n).collect();
                        let missing: Vec<&String> = f
                            .contains
                            .list()
                            .iter()
                            .filter(|c| !names.contains(c))
                            .collect();
                        let extra: Vec<&String> = f
                            .lacks
                            .list()
                            .iter()
                            .filter(|c| names.contains(c))
                            .collect();
                        if missing.is_empty() && extra.is_empty() {
                            Ok((None, format!("{} children", names.len())))
                        } else {
                            Err(format!("missing {missing:?}, present {extra:?}"))
                        }
                    }
                },
                Kind::SleepMs => {
                    let ms = f.sleep_ms.unwrap_or(0).min(60_000);
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    Ok((None, String::new()))
                }
            },
        };
        match r {
            Ok((ms, d)) => {
                row.ok = Some(true);
                row.ms = Some(ms.unwrap_or(ms_of(t0.elapsed())));
                row.detail = d;
            }
            Err(e) => {
                row.ok = Some(false);
                row.ms = Some(ms_of(t0.elapsed()));
                row.detail = e;
                failed = true;
            }
        }
        rows.push(row);
    }
    for (_, f) in watches
        .into_iter()
        .chain(subs.into_iter().map(|f| (String::new(), f)))
    {
        f.task.abort();
        if let Err(e) = conn.unsubscribe(f.id).await {
            tracing::debug!("probe: unsubscribe {}: {e}", f.id);
        }
    }
    Report {
        name: sc.name.clone(),
        rows,
        ms: ms_of(started.elapsed()),
    }
}

#[cfg(test)]
mod tests {
    use super::kept_text;
    use std::collections::BTreeMap;
    use wyrm_core::Value;

    #[test]
    fn save_as_keeps_a_text_or_a_field_of_a_map() {
        let long = "x".repeat(500);
        assert_eq!(kept_text(&Value::from("abc"), None), Ok("abc".into()));
        assert_eq!(kept_text(&Value::UInt(7), None), Ok("UInt(7)".into()));
        let m = Value::Map(BTreeMap::from([
            ("json".to_owned(), Value::Str(long.clone())),
            ("n".to_owned(), Value::UInt(1)),
        ]));
        assert_eq!(kept_text(&m, Some("json")), Ok(long), "whole, not cut");
        // a whole number (a record id of the alarm link) as its decimal text
        assert_eq!(kept_text(&m, Some("n")), Ok("1".into()));
        let f = Value::Map(BTreeMap::from([("f".to_owned(), Value::Float(1.5))]));
        assert!(kept_text(&f, Some("f")).is_err());
        assert!(kept_text(&m, Some("other")).is_err());
        assert!(kept_text(&Value::from("abc"), Some("json")).is_err());
    }
}
