//! End-to-end tests: embedded_apps.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_client::{SigningTokens, ValEvent, WyrmClient};
use wyrm_core::Value;
use wyrmd::Config;

/// The embedded scheduler (ADR 0022) at `downstream/scheduler` writes a
/// process link's point with its own key: the link's `hello` reply carried
/// that key, its responder audits the write under `link:scheduler`. Targets
/// are config (ruling 6): a user with `write` on the scheduler alone (or the
/// built-in `operator`, `write` on all devices) adds schedules and events,
/// never targets or imports; an `engineer` (`config`) adds targets.
/// The id is reserved for new links.
#[tokio::test(flavor = "multi_thread")]
async fn embedded_scheduler_drives_a_process_link() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let port = free_port();
    let env_lock = GATEWAY_ENV.lock().await;
    std::env::set_var(
        wyrmd::GATEWAY_ADMIN_PASSWORD_ENV,
        "correct-horse-battery-staple",
    );
    let env = Env::start(
        "scheduler",
        &format!(
            r#"links: {{ pm: {{ driver: "mock", mode: "process", params: {{ points: 2, rate_hz: 1, depth: 1, fanout: 1 }} }} }},
            gateway: {{ listen: "127.0.0.1:{port}", admin_user: "root" }},"#
        ),
    )
    .await;
    drop(env_lock);
    let gw = env.gateway.clone().expect("gateway configured");
    // CI's debug build is slow on the first calls
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let state = format!("wy/{SITE}/sys/links/pm/state");
    eventually("pm connected", 60, || async {
        (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    let sched = format!("wy/{SITE}/downstream/scheduler");
    eventually("scheduler up", 60, || async { c.meta(&sched).await.ok() }).await;

    // a schedule whose event holds 1 now
    // local wall-clock minutes in `tz`
    let minute = |tz: &str, offset: i64| {
        (jiff::Timestamp::now() + jiff::SignedDuration::from_mins(offset))
            .to_zoned(jiff::tz::TimeZone::get(tz).unwrap())
            .strftime("%Y-%m-%dT%H:%M")
            .to_string()
    };
    c.invoke_one(
        &sched,
        "add_schedule",
        m(&[
            ("id", Value::from("s1")),
            ("tz", Value::from("UTC")),
            ("default", Value::UInt(0)),
        ]),
    )
    .await
    .expect("add_schedule");
    let s1 = format!("{sched}/s1");
    c.invoke_one(
        &s1,
        "add_event",
        m(&[
            ("value", Value::UInt(1)),
            ("start", Value::from(minute("UTC", -1))),
            ("end", Value::from(minute("UTC", 60))),
        ]),
    )
    .await
    .expect("add_event");
    let current = format!("{s1}/current");
    eventually("s1 current is 1", 15, || async {
        last_val(&c, &current)
            .await
            .filter(|v| v.as_f64() == Some(1.0))
    })
    .await;
    let point = format!("wy/{SITE}/downstream/pm/g0/p0");
    let added = c
        .invoke_one(
            &s1,
            "add_target",
            m(&[
                ("point", Value::from(point.as_str())),
                // enum `read_back | feedback | ack`, by index
                ("confirm", Value::UInt(0)),
            ]),
        )
        .await
        .expect("add_target");
    assert!(
        matches!(&added, Some(Value::Map(r)) if r.get("id") == Some(&Value::from("t1"))),
        "{added:?}"
    );
    eventually("the point is written", 15, || async {
        last_val(&c, &point)
            .await
            .filter(|v| v.as_f64() == Some(1.0))
    })
    .await;
    let t1 = format!("{s1}/targets/t1");
    eventually("t1 confirmed", 15, || async {
        last_val(&c, &t1)
            .await
            .filter(|v| *v == Value::from("confirmed"))
    })
    .await;
    // ruling 2: the target link's responder audits the write
    let audited = |status: wyrm_core::Status| {
        env.ctl.audit_tail(1000).iter().any(|r| {
            r.op.name() == "set"
                && r.sub == "claimed:link:scheduler"
                && r.key.starts_with(&point)
                && r.status == status.code()
                && r.detail.starts_with("link:pm ")
        })
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while !audited(wyrm_core::Status::Ok) {
        if tokio::time::Instant::now() > deadline {
            let seen: Vec<_> = env
                .ctl
                .audit_tail(1000)
                .into_iter()
                .filter(|r| r.key.contains("/pm/") || r.detail.starts_with("link:pm "))
                .map(|r| {
                    format!(
                        "{} {} {} {} {}",
                        r.sub,
                        r.op.name(),
                        r.key,
                        r.status,
                        r.detail
                    )
                })
                .collect();
            panic!("no audit record of the write; pm records: {seen:#?}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // users through the gateway: their grants decide
    let mut body = BTreeMap::new();
    body.insert("user".to_owned(), Value::from("root"));
    body.insert(
        "password".to_owned(),
        Value::from("correct-horse-battery-staple"),
    );
    let body = wyrm_core::codec::to_vec(&Value::Map(body)).unwrap();
    let req = format!(
        "POST /api/login HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let mut s = tokio::net::TcpStream::connect(gw.local_addr().await)
        .await
        .unwrap();
    s.write_all(req.as_bytes()).await.unwrap();
    s.write_all(&body).await.unwrap();
    let mut resp = Vec::new();
    tokio::time::timeout(Duration::from_secs(30), s.read_to_end(&mut resp))
        .await
        .unwrap()
        .unwrap();
    assert!(resp.starts_with(b"HTTP/1.1 200"), "login ok");
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let Value::Map(lm) = wyrm_core::codec::from_slice::<Value>(&resp[split + 4..]).unwrap() else {
        panic!("login body is a map")
    };
    let Some(Value::Str(session)) = lm.get("session") else {
        panic!("session token")
    };
    let p = gw.authenticate(session).expect("session verifies");
    c.invoke_one(
        &format!("wy/{SITE}/sys"),
        "update_permissions",
        m(&[
            ("role", Value::from("sched")),
            ("path", Value::from("wy/{site}/downstream/scheduler/**")),
            ("level", Value::from("write")),
        ]),
    )
    .await
    .expect("a role with write on the scheduler alone");
    let user = |name: &str, grants: wyrm_gateway::Grants| {
        let mut q = p.clone();
        q.name = name.to_owned();
        q.rights = grants.into();
        q
    };
    let writer = user("sched-user", gw.grants_of(&["sched".to_owned()]));
    let cw = WyrmClient::new(env.session().await)
        .with_tokens(Arc::new(gw.tokens_for(&writer)))
        .with_timeout(Duration::from_secs(60));
    cw.invoke_one(
        &sched,
        "add_schedule",
        m(&[("id", Value::from("s2")), ("default", Value::UInt(0))]),
    )
    .await
    .expect("write adds a schedule");
    let s2 = format!("{sched}/s2");
    // ruling 3: without `tz` the schedule has the system zone
    let zone = c
        .meta(&s2)
        .await
        .unwrap()
        .attr_value("tz")
        .cloned()
        .unwrap();
    // as wyrmd picks it: the system's IANA name if known, else UTC
    let want = jiff::tz::TimeZone::system()
        .iana_name()
        .filter(|n| jiff::tz::TimeZone::get(n).is_ok())
        .unwrap_or("UTC")
        .to_owned();
    assert_eq!(zone, Value::from(want.as_str()), "the system zone");
    cw.invoke_one(
        &s2,
        "add_event",
        m(&[
            ("value", Value::UInt(1)),
            ("start", Value::from(minute(&want, -1))),
            ("end", Value::from(minute(&want, 60))),
        ]),
    )
    .await
    .expect("write adds an event");
    let p1 = format!("wy/{SITE}/downstream/pm/g0/p1");
    let target = m(&[
        ("point", Value::from(p1.as_str())),
        ("confirm", Value::UInt(0)),
    ]);
    let e = cw
        .invoke_one(&s2, "add_target", target.clone())
        .await
        .expect_err("targets are config");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "add_target: {e}");
    let e = cw
        .invoke_one(&sched, "import", m(&[("json", Value::from("{}"))]))
        .await
        .expect_err("import carries targets: config");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "import: {e}");
    // a target's edit is config too (M4); `t1` stays as it was
    let e = cw
        .invoke_one(
            &t1,
            "edit",
            m(&[(
                "point",
                Value::from(format!("wy/{SITE}/downstream/pm/g0/p1").as_str()),
            )]),
        )
        .await
        .expect_err("a target edit is config");
    assert!(
        e.is(wyrm_core::Status::PermissionDenied),
        "target edit: {e}"
    );
    let e = cw
        .invoke_one(&t1, "disable", Value::Map(BTreeMap::new()))
        .await
        .expect_err("a target disable is config");
    assert!(
        e.is(wyrm_core::Status::PermissionDenied),
        "target disable: {e}"
    );
    assert_eq!(
        c.meta(&t1).await.unwrap().attr_value("point"),
        Some(&Value::from(point.as_str())),
        "the target is unchanged"
    );
    // the built-in roles: `operator` has write on downstream/**, `engineer`
    // config
    let env_ref = &env;
    let role_client = |role: &str| {
        let u = user(
            &format!("{role}-user"),
            wyrm_gateway::RoleTable::default().grants(SITE, &[role.to_owned()]),
        );
        let tokens = Arc::new(gw.tokens_for(&u));
        async move {
            WyrmClient::new(env_ref.session().await)
                .with_tokens(tokens)
                .with_timeout(Duration::from_secs(60))
        }
    };
    let e = role_client("operator")
        .await
        .invoke_one(&s2, "add_target", target.clone())
        .await
        .expect_err("write on downstream/** is not config");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "operator: {e}");
    role_client("engineer")
        .await
        .invoke_one(&s2, "add_target", target)
        .await
        .expect("config on downstream/** adds a target");
    eventually("the engineer's target writes", 15, || async {
        last_val(&c, &p1).await.filter(|v| v.as_f64() == Some(1.0))
    })
    .await;

    // reserved for new links
    let e = c
        .invoke_one(
            &format!("wy/{SITE}/sys/links"),
            "install",
            m(&[
                ("id", Value::from("scheduler")),
                ("driver", Value::from("mock")),
                ("mode", Value::from("embedded")),
            ]),
        )
        .await
        .expect_err("the id is the broker's");
    assert!(e.to_string().contains("reserved"), "{e}");
    env.stop().await;
}

/// ADR 0013 grants reach every link (ruling R13): the rebuild after `grant` starts embedded
/// links again with the new grants; a running process link takes its grants and requester key
/// only in its first `hello`, so the grant restarts it (not when it repeats a grant the link
/// has); a stopped one is not started by it.
#[tokio::test(flavor = "multi_thread")]
async fn grant_restarts_a_running_process_link() {
    let mock = |mode: &str| {
        format!(
            r#"{{ driver: "mock", mode: "{mode}", params: {{ points: 1, rate_hz: 0, depth: 0 }} }}"#
        )
    };
    let env = Env::start(
        "grantrestart",
        &format!(
            "links: {{ pm: {}, ps: {}, em: {} }},",
            mock("process"),
            mock("process"),
            mock("embedded")
        ),
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let state = |id: &str| format!("wy/{SITE}/sys/links/{id}/state");
    for id in ["pm", "ps"] {
        eventually(&format!("{id} connected"), 60, || async {
            (last_val(&c, &state(id)).await == Some(Value::UInt(2))).then_some(())
        })
        .await;
    }
    c.invoke_one(
        &format!("wy/{SITE}/sys/links/ps"),
        "stop",
        Value::Map(BTreeMap::new()),
    )
    .await
    .expect("stop ps");
    eventually("ps stopped", 30, || async {
        last_val(&c, &state("ps"))
            .await
            .filter(|v| *v != Value::UInt(2))
    })
    .await;
    // `stop`/`start` records of link `id` after its `link_grant` record
    let restarted = |id: &str| {
        let tail = env.ctl.audit_tail(1000);
        let Some(at) = tail
            .iter()
            .position(|r| r.op.name() == "link_grant" && r.key == id)
        else {
            return Vec::new();
        };
        tail[at..]
            .iter()
            .filter(|r| r.key == id && (r.op.name() == "stop" || r.op.name() == "start"))
            .map(|r| r.op.name().to_owned())
            .collect::<Vec<_>>()
    };
    // `ps` first: the rebuild after any grant starts every process link of the registry again;
    // `pm` twice: the same grant again changes nothing
    for id in ["ps", "pm", "em", "pm"] {
        let watch = BrokerWatch::new(&env).await;
        slow_client(&env)
            .await
            .invoke_one(
                &format!("wy/{SITE}/sys/links/{id}"),
                "grant",
                args_map(&[
                    ("path", Value::from("wy/{site}/downstream/em")),
                    ("level", Value::from("read")),
                ]),
            )
            .await
            .unwrap_or_else(|e| panic!("grant {id}: {e}"));
        watch
            .rebuilt(&format!("the rebuild after the grant to {id}"))
            .await;
    }
    assert_eq!(
        restarted("pm"),
        ["stop", "start"],
        "the running process link, once"
    );
    assert_eq!(
        env.ctl
            .audit_tail(1000)
            .iter()
            .filter(|r| r.op.name() == "link_grant" && r.key == "pm")
            .count(),
        2,
        "pm got the grant twice"
    );
    assert!(restarted("ps").is_empty(), "the stopped process link");
    assert!(
        restarted("em").is_empty(),
        "the embedded link: the rebuild starts it"
    );
    let c = slow_client(&env).await;
    eventually("pm connected again", 60, || async {
        (last_val(&c, &state("pm")).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    eventually("em connected again", 60, || async {
        (last_val(&c, &state("em")).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    env.stop().await;
}

/// What one mode of the scheduler shows in the scenario of `scheduler_three_modes`.
#[derive(Debug, PartialEq)]
struct SchedRun {
    /// `s1/targets/t1` once written: `confirmed`.
    state: Value,
    /// The target point's value then: the event's.
    point: Option<f64>,
    /// Rows of `get_events` for the next 24 h, without their instants (they follow the clock).
    rows: Vec<EventRow>,
    /// The export imported under a new id gives the same rows.
    same_rows: bool,
    /// After `sys/links/<id>` stop and start (a package link; the embedded one has no such node):
    /// the target's state, the writes of its point the audit saw meanwhile, and whether the
    /// point's sample stayed the one from before (the static mock publishes only when written).
    restart: Option<(Value, usize, bool)>,
}

/// A `get_events` row as the modes must agree on it: the window's length, not its instants.
#[derive(Debug, PartialEq)]
struct EventRow {
    event: Value,
    value: Value,
    priority: Value,
    special: Value,
    length: jiff::SignedDuration,
}

impl EventRow {
    fn of(row: &Value) -> Self {
        let Value::Map(m) = row else {
            panic!("a get_events row: {row:?}")
        };
        let field = |k: &str| m.get(k).cloned().unwrap_or(Value::Null);
        let instant = |k: &str| match m.get(k) {
            Some(Value::Str(t)) => t
                .parse::<jiff::Timestamp>()
                .unwrap_or_else(|e| panic!("{k} {t:?}: {e}")),
            other => panic!("{k}: {other:?}"),
        };
        EventRow {
            event: field("event"),
            value: field("value"),
            priority: field("priority"),
            special: field("special"),
            length: instant("end").duration_since(instant("start")),
        }
    }
}

/// Local wall-clock minutes in UTC, `offset` minutes from now.
fn utc_minute(offset: i64) -> String {
    (jiff::Timestamp::now() + jiff::SignedDuration::from_mins(offset))
        .to_zoned(jiff::tz::TimeZone::UTC)
        .strftime("%Y-%m-%dT%H:%M")
        .to_string()
}

/// `set` records of the audit for `point` (its own key, not `…/p1` for `…/p10`), any caller.
fn point_writes(env: &Env, point: &str) -> usize {
    let below = format!("{point}/");
    env.ctl
        .audit_tail(10_000)
        .iter()
        .filter(|r| r.op.name() == "set" && (r.key == point || r.key.starts_with(&below)))
        .count()
}

/// A package link without a grant on the mock: `add_target` is refused `permission_denied`
/// (the host refuses the probe `subscribe` of the point).
async fn refused_without_grant(env: &Env, id: &str, point: &str) {
    let root = format!("wy/{SITE}/downstream/{id}");
    let c = slow_client(env).await;
    eventually(&format!("{id}: add_schedule ng"), 60, || async {
        let r = client_now(env)
            .await?
            .with_timeout(Duration::from_secs(60))
            .invoke_one(
                &root,
                "add_schedule",
                args_map(&[("id", Value::from("ng")), ("default", Value::UInt(0))]),
            )
            .await;
        match r {
            Ok(_) => Some(()),
            // an earlier try that timed out on the caller's side
            Err(e) if e.to_string().contains("exists") => Some(()),
            Err(_) => None,
        }
    })
    .await;
    let e = c
        .invoke_one(
            &format!("{root}/ng"),
            "add_target",
            args_map(&[("point", Value::from(point)), ("confirm", Value::UInt(0))]),
        )
        .await
        .expect_err("no grant on the mock");
    // the responder sends no message with `permission_denied` (`wyrm-link-sdk` `err_att`)
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{id}: {e}");
}

/// The first action of a scenario on link `id`. A process link whose broker has just come
/// back (the rebuild after its grant) answers `busy` until its `hello` gave it the keys
/// again: it judges no token meanwhile, so the refused call did nothing and is made again.
/// Any other refusal is the scenario's.
async fn first_invoke(
    c: &wyrm_client::WyrmClient,
    id: &str,
    node: &str,
    action: &str,
    args: Value,
) -> wyrm_client::Result<Option<Value>> {
    eventually(&format!("{id}: the link has its keys"), 60, || async {
        match c.invoke_one(node, action, args.clone()).await {
            Err(e) if e.is(wyrm_core::Status::Busy) => None,
            r => Some(r),
        }
    })
    .await
}

/// On scheduler link `id`: a schedule `s1` with an event active now and a `read_back` target on
/// `point`; `get_events`; export and import as `s1copy` (without its target: one writer per
/// point); with `restart`, `sys/links/<id>` stop and start.
async fn sched_scenario(env: &Env, id: &str, point: &str, restart: bool) -> SchedRun {
    let root = format!("wy/{SITE}/downstream/{id}");
    let c = slow_client(env).await;
    first_invoke(
        &c,
        id,
        &root,
        "add_schedule",
        args_map(&[
            ("id", Value::from("s1")),
            ("tz", Value::from("UTC")),
            ("default", Value::UInt(0)),
        ]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_schedule: {e}"));
    let s1 = format!("{root}/s1");
    c.invoke_one(
        &s1,
        "add_event",
        args_map(&[
            ("value", Value::UInt(1)),
            ("start", Value::from(utc_minute(-1))),
            ("end", Value::from(utc_minute(60))),
        ]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_event: {e}"));
    c.invoke_one(
        &s1,
        "add_target",
        // enum `read_back | feedback | ack`, by index
        args_map(&[("point", Value::from(point)), ("confirm", Value::UInt(0))]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_target: {e}"));
    let t1 = format!("{s1}/targets/t1");
    let state = eventually(&format!("{id}: t1 confirmed"), 30, || async {
        last_val(&c, &t1)
            .await
            .filter(|v| *v == Value::from("confirmed"))
    })
    .await;
    let point_v = last_val(&c, point).await.and_then(|v| v.as_f64());
    // the target link's responder audits the write (ruling 2); the record is a put of its
    // own, so it may land after the reply
    eventually(&format!("{id}: the write audited"), 30, || async {
        (point_writes(env, point) > 0).then_some(())
    })
    .await;

    let day = format!(
        "{}/{}",
        jiff::Timestamp::now(),
        jiff::Timestamp::now() + jiff::SignedDuration::from_hours(24)
    );
    let events = |node: String| {
        let (c, day) = (&c, &day);
        async move {
            match c
                .invoke_one(
                    &node,
                    "get_events",
                    args_map(&[("timerange", Value::from(day.as_str()))]),
                )
                .await
                .unwrap_or_else(|e| panic!("get_events on {node}: {e}"))
            {
                Some(Value::Array(rows)) => rows,
                other => panic!("get_events on {node}: {other:?}"),
            }
        }
    };
    let rows = events(s1.clone()).await;
    let exported = c
        .invoke_one(&s1, "export", Value::Map(BTreeMap::new()))
        .await
        .unwrap_or_else(|e| panic!("{id}: export: {e}"));
    let Some(Value::Map(x)) = exported else {
        panic!("{id}: export result: {exported:?}")
    };
    let Some(Value::Str(json)) = x.get("json") else {
        panic!("{id}: export json: {x:?}")
    };
    // the target stays with s1: its point has one writer
    let mut def: serde_json::Value = serde_json::from_str(json).unwrap();
    def.as_object_mut().unwrap().remove("targets");
    c.invoke_one(
        &root,
        "import",
        args_map(&[
            ("json", Value::from(def.to_string().as_str())),
            ("id", Value::from("s1copy")),
        ]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: import: {e}"));
    let same_rows = events(format!("{root}/s1copy")).await == rows;

    let restart = if restart {
        let before = point_writes(env, point);
        let sample = eventually(&format!("{id}: the point's sample"), 10, || async {
            last_sample(env, point).await
        })
        .await;
        let link = format!("wy/{SITE}/sys/links/{id}");
        let restarted = wyrm_link_sdk::now_us();
        invoke_retry(env, &link, "stop", Value::Map(BTreeMap::new())).await;
        invoke_retry(env, &link, "start", Value::Map(BTreeMap::new())).await;
        let state = eventually(&format!("{id}: t1 after the restart"), 60, || async {
            let s = last_sample(env, &t1).await?;
            (s.t > restarted && s.q == wyrm_core::Quality::Good).then_some(s.v)
        })
        .await;
        // the first-sample wait at start, then time for a write that should not come
        tokio::time::sleep(Duration::from_secs(5)).await;
        let now = eventually(&format!("{id}: the point's sample again"), 10, || async {
            last_sample(env, point).await
        })
        .await;
        let unchanged = now == sample;
        Some((
            state,
            point_writes(env, point).saturating_sub(before),
            unchanged,
        ))
    } else {
        None
    };
    SchedRun {
        state,
        point: point_v,
        rows: rows.iter().map(EventRow::of).collect(),
        same_rows,
        restart,
    }
}

/// The store at the planned size (brief step 6): 200 schedules × 10 events × 1 target in the
/// WASM link `sw`; a stop and start keeps it `running` (`start` and each batch within `call_ms`
/// and the fuel bound, never restarting) and brings every schedule back within 60 s (a loaded
/// CI runner; the demo measures 1.7 s).
async fn wasm_store_at_size(env: &Env) {
    const N: usize = 200;
    let root = format!("wy/{SITE}/downstream/sw");
    let c = slow_client(env).await;
    let point = |i: usize| format!("wy/{SITE}/downstream/m/p{}", 10 + i);
    c.invoke_one(
        &root,
        "add_schedule",
        args_map(&[
            ("id", Value::from("b0")),
            ("tz", Value::from("UTC")),
            ("default", Value::UInt(0)),
        ]),
    )
    .await
    .expect("add_schedule b0");
    let b0 = format!("{root}/b0");
    // ten daily windows that began a month ago
    let day = (jiff::Timestamp::now() - jiff::SignedDuration::from_hours(30 * 24))
        .to_zoned(jiff::tz::TimeZone::UTC)
        .date();
    for h in 0..10 {
        c.invoke_one(
            &b0,
            "add_event",
            args_map(&[
                ("value", Value::UInt(h + 1)),
                (
                    "start",
                    Value::from(format!("{day}T{:02}:00", 2 * h).as_str()),
                ),
                (
                    "end",
                    Value::from(format!("{day}T{:02}:30", 2 * h).as_str()),
                ),
                ("recurrence", Value::from("FREQ=DAILY")),
            ]),
        )
        .await
        .expect("add_event");
    }
    c.invoke_one(
        &b0,
        "add_target",
        args_map(&[
            ("point", Value::from(point(0).as_str())),
            ("confirm", Value::UInt(0)),
        ]),
    )
    .await
    .expect("add_target b0");
    let Some(Value::Map(x)) = c
        .invoke_one(&b0, "export", Value::Map(BTreeMap::new()))
        .await
        .expect("export b0")
    else {
        panic!("export result")
    };
    let Some(Value::Str(json)) = x.get("json") else {
        panic!("export json")
    };
    let mut def: serde_json::Value = serde_json::from_str(json).unwrap();
    let t = std::time::Instant::now();
    for i in 1..N {
        def["targets"][0]["point"] = serde_json::Value::from(point(i));
        c.invoke_one(
            &root,
            "import",
            args_map(&[
                ("json", Value::from(def.to_string().as_str())),
                ("id", Value::from(format!("b{i}").as_str())),
            ]),
        )
        .await
        .unwrap_or_else(|e| panic!("import b{i}: {e}"));
    }
    eprintln!("sw: {N} schedules added in {:?}", t.elapsed());
    eventually("every b target confirmed", 120, || async {
        for i in 0..N {
            let v = last_val(&c, &format!("{root}/b{i}/targets/t1")).await?;
            if v != Value::from("confirmed") {
                return None;
            }
        }
        Some(())
    })
    .await;

    let link = format!("wy/{SITE}/sys/links/sw");
    let log = || async {
        let lines = c
            .invoke_one(&link, "get_log", args_map(&[("lines", Value::UInt(40))]))
            .await;
        format!("{lines:#?}")
    };
    let schedules = || async {
        c.children(&root).await.ok().map(|ch| {
            ch.iter()
                .filter(|k| k.name.starts_with('b') && k.name[1..].parse::<usize>().is_ok())
                .count()
        })
    };
    let status = || async {
        c.meta(&root)
            .await
            .ok()
            .and_then(|m| m.attr_value("status").cloned())
    };
    c.invoke_one(&link, "stop", Value::Map(BTreeMap::new()))
        .await
        .expect("stop sw");
    let t = std::time::Instant::now();
    c.invoke_one(&link, "start", Value::Map(BTreeMap::new()))
        .await
        .expect("start sw");
    let started = t.elapsed();
    let mut back = None;
    let mut seen = Vec::new();
    while t.elapsed() < Duration::from_secs(60) {
        let s = status().await;
        if let Some(Value::Str(s)) = &s {
            if seen.last() != Some(s) {
                seen.push(s.clone());
            }
            assert_eq!(
                s,
                "running",
                "sw after {:?} (start answered after {started:?}); log: {}",
                t.elapsed(),
                log().await
            );
        }
        if back.is_none() && schedules().await == Some(N) {
            back = Some(t.elapsed());
        }
        // a few more seconds of `running` once every schedule is back
        if back.is_some_and(|b| t.elapsed() > b + Duration::from_secs(5)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    let Some(back) = back else {
        panic!(
            "sw: {:?} of {N} schedules back within 60 s (statuses {seen:?}); log: {}",
            schedules().await,
            log().await
        )
    };
    eprintln!("sw: start answered after {started:?}, {N} schedules back after {back:?}, statuses {seen:?}");
}

/// ADR 0022 run modes: the scheduler embedded in `wyrmd`, as a WASM package (`sw`) and as a
/// process package (`sp`) answer the same scenario with the same results. A package carries
/// no grants: until an operator grants `write` on the target link (ADR 0013, ruling 10) its
/// `add_target` is refused.
#[tokio::test(flavor = "multi_thread")]
async fn scheduler_three_modes() {
    use wyrm_link_sdk::package::{self, Capabilities, Manifest, PackFile};
    // static points: `p0`–`p2` the scenario's (one writer each), `p3`/`p4` the refusals,
    // `p10`–`p209` the WASM store at size
    let env = Env::start(
        "schedmodes",
        r#"links: { m: { driver: "mock", params: { points: 210, rate_hz: 0, depth: 0 } } },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let point = |k: usize| format!("wy/{SITE}/downstream/m/p{k}");
    eventually("mock up", 60, || async {
        last_sample(&env, &point(209)).await
    })
    .await;
    eventually("scheduler up", 60, || async {
        c.meta(&format!("wy/{SITE}/downstream/scheduler"))
            .await
            .ok()
    })
    .await;
    let grant = |id: &str| {
        let env = &env;
        let id = id.to_owned();
        async move {
            let watch = BrokerWatch::new(env).await;
            slow_client(env)
                .await
                .invoke_one(
                    &format!("wy/{SITE}/sys/links/{id}"),
                    "grant",
                    args_map(&[
                        ("path", Value::from("wy/{site}/downstream/m")),
                        ("level", Value::from("write")),
                    ]),
                )
                .await
                .unwrap_or_else(|e| panic!("grant {id}: {e}"));
            watch
                .rebuilt(&format!("the rebuild after the grant to {id}"))
                .await;
        }
    };

    // the WASM package: an embedded link, no router rebuild
    let mut runs = vec![("scheduler", point(0), false)];
    let wasm = portable_component("wyrm-link-scheduler");
    match &wasm {
        Some(component) => {
            let m = Manifest {
                host: None,
                state: None,
                reads_state: None,
                name: "scheduler".into(),
                version: "1.0.0".into(),
                description: "the scheduler as a component".into(),
                wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
                kind: wyrm_link_sdk::package::PackageForm::Wasm,
                entries: Default::default(),
                args: Vec::new(),
                entry: Some("scheduler.wasm".into()),
                requester: Vec::new(),
                world: Some(wyrm_link_sdk::package::PackageWorld::App),
                capabilities: Some(Capabilities {
                    store_mb: Some(16),
                    ..Capabilities::default()
                }),
            };
            let files = [PackFile {
                path: "scheduler.wasm".into(),
                data: component.clone(),
                mode: 0o644,
            }];
            let (ok, msg) = install_zip(&c, "sw", package::pack(&m, &files).unwrap()).await;
            assert!(ok, "install sw: {msg}");
            refused_without_grant(&env, "sw", &point(3)).await;
            grant("sw").await;
            runs.push(("sw", point(1), true));
        }
        None => eprintln!(
            "SKIP scheduler_three_modes (WASM mode): target wasm32-unknown-unknown is not \
             installed (rustup target add wasm32-unknown-unknown)"
        ),
    }
    // the process package last: its install rebuilds the router
    let zip = driver_package_with(
        "scheduler-process",
        "1.0.0",
        "the scheduler as a process",
        "scheduler",
        Some(serde_json::json!({ "store_mb": 16 })),
    );
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&slow_client(&env).await, "sp", zip).await;
    assert!(ok, "install sp: {msg}");
    assert!(msg.contains("store 16 MiB"), "{msg}");
    watch.rebuilt("the rebuild after the install of sp").await;
    refused_without_grant(&env, "sp", &point(4)).await;
    // the grant restarts the running process link: it takes grants in its first `hello`
    grant("sp").await;
    runs.push(("sp", point(2), true));
    let reg = env.ctl.registry();
    assert_eq!(reg.links["sp"].mode, wyrm_admin::Mode::Process);
    if wasm.is_some() {
        assert_eq!(reg.links["sw"].driver, "pkg:scheduler");
        assert_eq!(reg.links["sw"].mode, wyrm_admin::Mode::Embedded);
    }

    let mut seen: Vec<(&str, SchedRun)> = Vec::new();
    for (id, point, restart) in runs {
        let run = sched_scenario(&env, id, &point, restart).await;
        // the modes agree with each other row for row …
        if let Some((first, r)) = seen.first() {
            assert_eq!(run.rows, r.rows, "get_events of {id} and of {first}");
        }
        // … and with the scenario
        let want = SchedRun {
            state: Value::from("confirmed"),
            point: Some(1.0),
            // the event of the scenario: now − 1 min … now + 60 min, whole minutes
            rows: vec![EventRow {
                event: Value::from("e1"),
                value: Value::UInt(1),
                priority: Value::UInt(0),
                special: Value::Bool(false),
                length: jiff::SignedDuration::from_mins(61),
            }],
            same_rows: true,
            restart: restart.then(|| (Value::from("confirmed"), 0, true)),
        };
        assert_eq!(run, want, "mode of {id}");
        seen.push((id, run));
    }
    if wasm.is_some() {
        wasm_store_at_size(&env).await;
    }
    env.stop().await;
}

/// The `rows` of a DQL query's `get_table`, by `path`.
async fn dql_rows(c: &WyrmClient, q: &str) -> Option<BTreeMap<String, BTreeMap<String, Value>>> {
    let t = c
        .invoke_one(
            &format!("wy/{SITE}/downstream/dql/{q}"),
            "get_table",
            Value::Map(BTreeMap::new()),
        )
        .await
        .ok()??;
    let Value::Map(m) = t else { return None };
    let Some(Value::Array(rows)) = m.get("rows") else {
        return None;
    };
    Some(
        rows.iter()
            .filter_map(|r| match r {
                Value::Map(r) => match r.get("path") {
                    Some(Value::Str(p)) => Some((p.clone(), r.clone())),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
    )
}

/// ADR 0025: the embedded DQL link lists a link through the router, keeps its table live,
/// publishes it as a value, and a sink query (config) writes a point only on a change.
#[tokio::test(flavor = "multi_thread")]
async fn dql_embedded_queries_the_tree() {
    let env = Env::start(
        "dql",
        r#"links: { m: { driver: "mock", params: { points: 5, rate_hz: 0, depth: 0 } } },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(30));
    let dql = format!("wy/{SITE}/downstream/dql");
    let point = |k: usize| format!("wy/{SITE}/downstream/m/p{k}");
    eventually("mock up", 60, || async {
        last_sample(&env, &point(4)).await
    })
    .await;
    eventually("dql up", 60, || async { c.meta(&dql).await.ok() }).await;

    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("pts")),
            (
                "text",
                Value::from(format!(
                    "list wy/{SITE}/downstream/m | where type == 'number' | subscribe value :name"
                )),
            ),
            ("publish_ms", Value::UInt(100)),
            ("publish", Value::Bool(true)),
        ]),
    )
    .await
    .expect("add_query");
    let rows = eventually("5 rows with values", 30, || async {
        dql_rows(&c, "pts").await.filter(|r| {
            r.len() == 5
                && r.values()
                    .all(|r| r.get("value").is_some_and(|v| *v != Value::Null))
        })
    })
    .await;
    assert_eq!(rows[&point(0)][":name"], Value::from("p0"));
    // the table follows a write, and it is a value readers subscribe to
    c.set(&point(2), Value::Float(7.5)).await.expect("set p2");
    eventually("the table shows the write", 30, || async {
        dql_rows(&c, "pts")
            .await
            .filter(|r| r[&point(2)]["value"] == Value::Float(7.5))
    })
    .await;
    eventually("the table published as a value", 30, || async {
        last_sample(&env, &format!("{dql}/pts/table"))
            .await
            .filter(|t| matches!(&t.v, Value::Array(a) if a.len() == 5))
    })
    .await;

    // a sink: p1 follows p0 doubled, only after a change of p0 (D5)
    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("follow")),
            (
                "text",
                Value::from(format!(
                    "path wy/{SITE}/downstream/m/p0 | subscribe | set ../p1 = value * 2.0"
                )),
            ),
        ]),
    )
    .await
    .expect("add a sink query as admin");
    eventually("the sink query is ready", 30, || async {
        c.meta(&format!("{dql}/follow")).await.ok().filter(|m| {
            m.attr.as_ref().and_then(|a| a.get("status")) == Some(&Value::from("ready"))
        })
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = last_sample(&env, &point(1)).await.map(|s| s.v);
    assert_ne!(before, Some(Value::Float(42.0)));
    c.set(&point(0), Value::Float(21.0)).await.expect("set p0");
    eventually("p1 = 2 × p0", 30, || async {
        last_sample(&env, &point(1))
            .await
            .filter(|s| s.v == Value::Float(42.0))
    })
    .await;
    env.stop().await;
}

/// ADR 0025 item 4 (owner decision 2026-10-31): a query reads and writes with its author's
/// rights, carried by the token's `auth` (spec 04 0.2.10) through a real router: an operator who
/// may read `p0` alone sees one row, and a sink of an engineer limited to `p1` writes nowhere else.
#[tokio::test(flavor = "multi_thread")]
async fn dql_queries_run_with_their_authors_rights() {
    let env = Env::start(
        "dqlauth",
        r#"links: { m: { driver: "mock", params: { points: 3, rate_hz: 0, depth: 0 } } },"#,
    )
    .await;
    let admin = env.client().await.with_timeout(Duration::from_secs(30));
    let dql = format!("wy/{SITE}/downstream/dql");
    let point = |k: usize| format!("wy/{SITE}/downstream/m/p{k}");
    eventually("mock up", 60, || async {
        last_sample(&env, &point(2)).await
    })
    .await;
    eventually("dql up", 60, || async { admin.meta(&dql).await.ok() }).await;
    let as_user = |sub: &str, grants: Vec<(String, wyrm_core::Perm)>| {
        let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
        let grants = grants
            .into_iter()
            .map(|(k, p)| wyrm_core::ptok::Grant { k, p })
            .collect();
        SigningTokens::new(key, SITE).subject(sub).grants(grants)
    };
    let session = env.session().await;
    let op = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(as_user(
            "user:op",
            vec![
                (format!("{dql}/**"), wyrm_core::Perm::Write),
                (format!("{}/**", point(0)), wyrm_core::Perm::Read),
            ],
        )))
        .with_timeout(Duration::from_secs(30));
    let text = format!("list wy/{SITE}/downstream/m | where type == 'number' | subscribe");
    let add = |c: &WyrmClient, id: &str, text: String| {
        let c = c.clone();
        let (dql, id) = (dql.clone(), id.to_owned());
        async move {
            c.invoke_one(
                &dql,
                "add_query",
                args_map(&[
                    ("id", Value::from(id.as_str())),
                    ("text", Value::from(text)),
                    ("publish_ms", Value::UInt(100)),
                ]),
            )
            .await
        }
    };
    add(&op, "mine", text.clone()).await.expect("add as op");
    add(&admin, "all", text.clone())
        .await
        .expect("add as admin");
    eventually("the admin's query has 3 rows", 30, || async {
        dql_rows(&admin, "all").await.filter(|r| r.len() == 3)
    })
    .await;
    let mine = eventually("the operator's query is ready", 30, || async {
        let m = admin.meta(&format!("{dql}/mine")).await.ok()?;
        (m.attr?.get("status")? == &Value::from("ready")).then_some(())?;
        dql_rows(&admin, "mine").await
    })
    .await;
    assert_eq!(mine.keys().collect::<Vec<_>>(), [&point(0)], "{mine:?}");

    // an engineer who may write p1 only: a sink on p2 is refused when it would fire
    let eng = WyrmClient::new(session)
        .with_tokens(Arc::new(as_user(
            "user:eng",
            vec![
                (format!("{dql}/**"), wyrm_core::Perm::Config),
                (format!("{}/**", point(0)), wyrm_core::Perm::Read),
                (format!("{}/**", point(1)), wyrm_core::Perm::Write),
            ],
        )))
        .with_timeout(Duration::from_secs(30));
    add(
        &eng,
        "sink",
        format!(
            "path {} | subscribe | set ../p1 = value * 2.0 | set ../p2 = value * 3.0",
            point(0)
        ),
    )
    .await
    .expect("add a sink query as the engineer");
    eventually("the sink query is ready", 30, || async {
        admin.meta(&format!("{dql}/sink")).await.ok().filter(|m| {
            m.attr.as_ref().and_then(|a| a.get("status")) == Some(&Value::from("ready"))
        })
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let p2_before = last_sample(&env, &point(2)).await.map(|s| s.v);
    admin
        .set(&point(0), Value::Float(5.0))
        .await
        .expect("set p0");
    eventually("p1 = 2 × p0", 30, || async {
        last_sample(&env, &point(1))
            .await
            .filter(|s| s.v == Value::Float(10.0))
    })
    .await;
    let err = eventually("the p2 sink is refused", 30, || async {
        let a = admin.meta(&format!("{dql}/sink")).await.ok()?.attr?;
        match a.get("error")? {
            Value::Str(e) if e.contains("outside the rights") => Some(e.clone()),
            _ => None,
        }
    })
    .await;
    assert!(err.contains(&point(2)), "{err}");
    assert_eq!(last_sample(&env, &point(2)).await.map(|s| s.v), p2_before);
    env.stop().await;
}

/// What one mode of the DQL link shows in the scenario of `dql_three_modes`.
#[derive(Debug, PartialEq)]
struct DqlRun {
    /// Rows of the query over the mock, each with a value.
    rows: usize,
    /// The sink wrote `2 × source` after a change of the source.
    followed: bool,
    /// After a stop and start: the stored query is back with its rows, and the sink wrote
    /// nothing on start (D5). `None`: not restarted (the embedded link).
    restart: Option<(usize, bool)>,
}

/// `attr.<a>` of a DQL query node.
async fn dql_attr(env: &Env, node: &str, a: &str) -> Option<Value> {
    client_now(env)
        .await?
        .meta(node)
        .await
        .ok()?
        .attr?
        .get(a)
        .cloned()
}

/// On DQL link `id`: a query `pts` over the mock with values; a sink query `follow` that
/// writes `2 × p<src>` to `p<dst>` on a change; with `restart`, `sys/links/<id>` stop and start.
async fn dql_scenario(env: &Env, id: &str, src: usize, dst: usize, restart: bool) -> DqlRun {
    let root = format!("wy/{SITE}/downstream/{id}");
    let point = |k: usize| format!("wy/{SITE}/downstream/m/p{k}");
    let c = slow_client(env).await;
    let add = |qid: &str, text: String| {
        let (c, root) = (c.clone(), root.clone());
        let qid = qid.to_owned();
        async move {
            first_invoke(
                &c,
                id,
                &root,
                "add_query",
                args_map(&[
                    ("id", Value::from(qid.as_str())),
                    ("text", Value::from(text)),
                    ("publish_ms", Value::UInt(100)),
                ]),
            )
            .await
            .unwrap_or_else(|e| panic!("{id}: add_query {qid}: {e}"));
        }
    };
    let rows_with_values = |want: usize| {
        let root = root.clone();
        async move {
            let c = client_now(env).await?;
            let t = c
                .invoke_one(
                    &format!("{root}/pts"),
                    "get_table",
                    Value::Map(BTreeMap::new()),
                )
                .await
                .ok()??;
            let Value::Map(m) = t else { return None };
            let Some(Value::Array(rows)) = m.get("rows") else {
                return None;
            };
            let n = rows
                .iter()
                .filter(|r| matches!(r, Value::Map(r) if r.get("value").is_some_and(|v| *v != Value::Null)))
                .count();
            (n == want).then_some(n)
        }
    };
    add(
        "pts",
        format!("list wy/{SITE}/downstream/m | where type == 'number' | subscribe value"),
    )
    .await;
    let rows = eventually(&format!("{id}: 9 rows with values"), 60, || {
        rows_with_values(9)
    })
    .await;

    add(
        "follow",
        format!(
            "path {} | subscribe | set ../p{dst} = value * 2.0",
            point(src)
        ),
    )
    .await;
    eventually(&format!("{id}: follow ready"), 60, || async {
        dql_attr(env, &format!("{root}/follow"), "status")
            .await
            .filter(|s| *s == Value::from("ready"))
    })
    .await;
    // the first value is the baseline: nothing goes out until it changes
    tokio::time::sleep(Duration::from_millis(500)).await;
    c.set(&point(dst), Value::Float(0.0))
        .await
        .expect("reset dst");
    c.set(&point(src), Value::Float(21.0))
        .await
        .expect("set src");
    let followed = eventually(&format!("{id}: p{dst} = 2 × p{src}"), 30, || async {
        last_sample(env, &point(dst))
            .await
            .filter(|s| s.v == Value::Float(42.0))
            .map(|_| true)
    })
    .await;

    let restart = if restart {
        // a hand-written value the sink must not overwrite on start
        c.set(&point(dst), Value::Float(7.0))
            .await
            .expect("hand-write dst");
        let link = format!("wy/{SITE}/sys/links/{id}");
        invoke_retry(env, &link, "stop", Value::Map(BTreeMap::new())).await;
        invoke_retry(env, &link, "start", Value::Map(BTreeMap::new())).await;
        let rows = eventually(&format!("{id}: pts back after the restart"), 60, || {
            rows_with_values(9)
        })
        .await;
        eventually(&format!("{id}: follow back"), 60, || async {
            dql_attr(env, &format!("{root}/follow"), "status")
                .await
                .filter(|s| *s == Value::from("ready"))
        })
        .await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let kept = last_sample(env, &point(dst))
            .await
            .is_some_and(|s| s.v == Value::Float(7.0));
        Some((rows, kept))
    } else {
        None
    };
    DqlRun {
        rows,
        followed,
        restart,
    }
}

/// ADR 0025 run modes: the DQL link embedded in `wyrmd`, as a WASM package (`dw`) and as a
/// process package (`dp`) answer the same scenario alike. A package carries no grants: until
/// an operator grants it the mock, its queries over it are `ready` with a refused list.
#[tokio::test(flavor = "multi_thread")]
async fn dql_three_modes() {
    use wyrm_link_sdk::package::{self, Capabilities, Manifest, PackFile};
    let env = Env::start(
        "dqlmodes",
        r#"links: { m: { driver: "mock", params: { points: 9, rate_hz: 0, depth: 0 } } },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    eventually("mock up", 60, || async {
        last_sample(&env, &format!("wy/{SITE}/downstream/m/p8")).await
    })
    .await;
    eventually("dql up", 60, || async {
        c.meta(&format!("wy/{SITE}/downstream/dql")).await.ok()
    })
    .await;
    let grant = |id: &str| {
        let env = &env;
        let id = id.to_owned();
        async move {
            let watch = BrokerWatch::new(env).await;
            slow_client(env)
                .await
                .invoke_one(
                    &format!("wy/{SITE}/sys/links/{id}"),
                    "grant",
                    args_map(&[
                        ("path", Value::from("wy/{site}/downstream/m")),
                        ("level", Value::from("write")),
                    ]),
                )
                .await
                .unwrap_or_else(|e| panic!("grant {id}: {e}"));
            watch
                .rebuilt(&format!("the rebuild after the grant to {id}"))
                .await;
        }
    };
    // without a grant the list is refused: the query is ready, empty, and says why
    let refused = |id: &str| {
        let env = &env;
        let root = format!("wy/{SITE}/downstream/{id}");
        async move {
            eventually(&format!("{root}: add_query ng"), 60, || async {
                let r = client_now(env)
                    .await?
                    .with_timeout(Duration::from_secs(60))
                    .invoke_one(
                        &root,
                        "add_query",
                        args_map(&[
                            ("id", Value::from("ng")),
                            ("text", Value::from(format!("list wy/{SITE}/downstream/m"))),
                        ]),
                    )
                    .await;
                match r {
                    Ok(_) => Some(()),
                    Err(e) if e.to_string().contains("exists") => Some(()),
                    Err(_) => None,
                }
            })
            .await;
            let err = eventually(&format!("{root}/ng: an error"), 60, || async {
                match dql_attr(env, &format!("{root}/ng"), "error").await {
                    Some(Value::Str(e)) => Some(e),
                    _ => None,
                }
            })
            .await;
            assert!(err.contains("permission_denied"), "{root}/ng: {err}");
            assert_eq!(
                dql_attr(env, &format!("{root}/ng"), "rows").await,
                Some(Value::UInt(0))
            );
            slow_client(env)
                .await
                .invoke_one(&format!("{root}/ng"), "remove", Value::Map(BTreeMap::new()))
                .await
                .expect("remove ng");
        }
    };

    let mut runs = vec![("dql", 0, 1, false)];
    let wasm = portable_component("wyrm-link-dql");
    match &wasm {
        Some(component) => {
            let m = Manifest {
                host: None,
                state: None,
                reads_state: None,
                name: "dql".into(),
                version: "1.0.0".into(),
                description: "the DQL link as a component".into(),
                wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
                kind: wyrm_link_sdk::package::PackageForm::Wasm,
                entries: Default::default(),
                args: Vec::new(),
                entry: Some("dql.wasm".into()),
                requester: Vec::new(),
                world: Some(wyrm_link_sdk::package::PackageWorld::App),
                capabilities: Some(Capabilities {
                    store_mb: Some(4),
                    ..Capabilities::default()
                }),
            };
            let files = [PackFile {
                path: "dql.wasm".into(),
                data: component.clone(),
                mode: 0o644,
            }];
            let (ok, msg) = install_zip(&c, "dw", package::pack(&m, &files).unwrap()).await;
            assert!(ok, "install dw: {msg}");
            refused("dw").await;
            grant("dw").await;
            runs.push(("dw", 2, 3, true));
        }
        None => eprintln!(
            "SKIP dql_three_modes (WASM mode): target wasm32-unknown-unknown is not installed \
             (rustup target add wasm32-unknown-unknown)"
        ),
    }
    // the process package last: its install rebuilds the router
    let zip = driver_package_with(
        "dql-process",
        "1.0.0",
        "the DQL link as a process",
        "dql",
        Some(serde_json::json!({ "store_mb": 4 })),
    );
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&slow_client(&env).await, "dp", zip).await;
    assert!(ok, "install dp: {msg}");
    watch.rebuilt("the rebuild after the install of dp").await;
    refused("dp").await;
    grant("dp").await;
    runs.push(("dp", 4, 5, true));
    let reg = env.ctl.registry();
    assert_eq!(reg.links["dp"].mode, wyrm_admin::Mode::Process);
    if wasm.is_some() {
        assert_eq!(reg.links["dw"].driver, "pkg:dql");
        assert_eq!(reg.links["dw"].mode, wyrm_admin::Mode::Embedded);
    }

    for (id, src, dst, restart) in runs {
        let run = dql_scenario(&env, id, src, dst, restart).await;
        let want = DqlRun {
            rows: 9,
            followed: true,
            restart: restart.then_some((9, true)),
        };
        assert_eq!(run, want, "mode of {id}");
    }
    env.stop().await;
}

/// What one mode of the alarm link shows in the scenario of `alarm_three_modes`.
#[derive(Debug, PartialEq)]
struct AlarmRun {
    /// The watch's state once its point went out of range, and the record's state then.
    raised: (Value, Value),
    /// After the point came back and the record was acknowledged: the record's state.
    closed: Value,
    /// A manual record raised: its state.
    manual: Value,
    /// A person's `next` on a sink is refused.
    next_refused: bool,
    /// After a stop and start (a package link): the open records back (the manual one), and
    /// the point out of range again makes a new record.
    restart: Option<(usize, Value)>,
    /// The watch's `min` and `max` after an `edit` that set `min` and sent `max: null`.
    limits: (Value, Value),
}

/// `get_alarms` rows on alarm link `root`.
async fn alarm_rows(env: &Env, root: &str, args: Value) -> Option<Vec<BTreeMap<String, Value>>> {
    let c = client_now(env).await?;
    let r = c.invoke_one(root, "get_alarms", args).await.ok()??;
    let Value::Map(m) = r else { return None };
    let Some(Value::Array(rows)) = m.get("rows") else {
        return None;
    };
    Some(
        rows.iter()
            .filter_map(|r| match r {
                Value::Map(m) => Some(m.clone()),
                _ => None,
            })
            .collect(),
    )
}

/// On alarm link `id`: a class `c` with an `out_of_range` watch on `point`; the point out of
/// range raises a record, back in range and acknowledged closes it; a manual record; a sink
/// whose `next` a person may not run; with `restart`, `sys/links/<id>` stop and start.
async fn alarm_scenario(env: &Env, id: &str, point: &str, restart: bool) -> AlarmRun {
    let root = format!("wy/{SITE}/downstream/{id}");
    let c = slow_client(env).await;
    c.set(point, Value::Float(0.0))
        .await
        .expect("reset the point");
    first_invoke(
        &c,
        id,
        &root,
        "add_class",
        args_map(&[("id", Value::from("c"))]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_class: {e}"));
    let watch = format!("{root}/c/watches/w1");
    c.invoke_one(
        &format!("{root}/c"),
        "add_watch",
        args_map(&[
            ("source", Value::from(point)),
            // enums by index: `out_of_range`, `fault`
            ("algorithm", Value::UInt(1)),
            ("max", Value::Float(0.5)),
            ("type", Value::UInt(2)),
        ]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_watch: {e}"));
    eventually(&format!("{id}: w1 normal"), 30, || async {
        last_val(&c, &watch)
            .await
            .filter(|v| *v == Value::from("normal"))
    })
    .await;
    c.set(point, Value::Float(1.0))
        .await
        .expect("set the point");
    let state = eventually(&format!("{id}: w1 alarm"), 30, || async {
        last_val(&c, &watch)
            .await
            .filter(|v| *v == Value::from("alarm"))
    })
    .await;
    let active = args_map(&[("class", Value::from("c")), ("state", Value::UInt(1))]);
    let rows = eventually(&format!("{id}: one active record"), 30, || async {
        alarm_rows(env, &root, active.clone())
            .await
            .filter(|r| r.len() == 1)
    })
    .await;
    let raised = (state, rows[0]["state"].clone());
    let Value::UInt(rid) = rows[0]["id"] else {
        panic!("{id}: record id: {:?}", rows[0])
    };
    c.invoke_one(
        &root,
        "acknowledge",
        args_map(&[("id", Value::UInt(rid)), ("note", Value::from("e2e"))]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: acknowledge: {e}"));
    c.set(point, Value::Float(0.0))
        .await
        .expect("reset the point");
    let closed = eventually(&format!("{id}: record {rid} closed"), 30, || async {
        let r = client_now(env)
            .await?
            .invoke_one(&root, "get_alarm", args_map(&[("id", Value::UInt(rid))]))
            .await
            .ok()??;
        let Value::Map(m) = r else { return None };
        m.get("state")
            .cloned()
            .filter(|s| *s == Value::from("closed"))
    })
    .await;
    let manual = c
        .invoke_one(
            &root,
            "raise",
            args_map(&[
                ("class", Value::from("c")),
                (
                    "source",
                    Value::from(format!("wy/{SITE}/downstream/m/manual")),
                ),
                ("message", Value::from("by hand")),
            ]),
        )
        .await
        .unwrap_or_else(|e| panic!("{id}: raise: {e}"));
    let Some(Value::Map(m)) = manual else {
        panic!("{id}: raise: {manual:?}")
    };
    let Value::UInt(mid) = m["id"] else { panic!() };
    let r = c
        .invoke_one(&root, "get_alarm", args_map(&[("id", Value::UInt(mid))]))
        .await
        .unwrap();
    let Some(Value::Map(m)) = r else { panic!() };
    let manual = m["state"].clone();
    c.invoke_one(
        &root,
        "add_sink",
        args_map(&[("name", Value::from("s")), ("link", Value::from("nobody"))]),
    )
    .await
    .unwrap_or_else(|e| panic!("{id}: add_sink: {e}"));
    let next_refused = c
        .invoke_one(
            &format!("{root}/sinks/s"),
            "next",
            Value::Map(BTreeMap::new()),
        )
        .await
        .is_err_and(|e| e.is(wyrm_core::Status::PermissionDenied));

    let restart = if restart {
        let link = format!("wy/{SITE}/sys/links/{id}");
        invoke_retry(env, &link, "stop", Value::Map(BTreeMap::new())).await;
        invoke_retry(env, &link, "start", Value::Map(BTreeMap::new())).await;
        let open = eventually(&format!("{id}: the manual record back"), 60, || async {
            alarm_rows(env, &root, args_map(&[("class", Value::from("c"))]))
                .await
                .filter(|r| r.len() == 1 && r[0]["id"] == Value::UInt(mid))
                .map(|r| r.len())
        })
        .await;
        eventually(&format!("{id}: w1 back, normal"), 60, || async {
            last_val(&client_now(env).await?, &watch)
                .await
                .filter(|v| *v == Value::from("normal"))
        })
        .await;
        slow_client(env)
            .await
            .set(point, Value::Float(1.0))
            .await
            .expect("set the point again");
        let rows = eventually(
            &format!("{id}: a new record after the restart"),
            30,
            || async {
                alarm_rows(env, &root, active.clone())
                    .await
                    .filter(|r| r.iter().any(|x| x["id"] != Value::UInt(mid)))
            },
        )
        .await;
        let again = rows
            .iter()
            .find(|x| x["id"] != Value::UInt(mid))
            .map(|x| x["state"].clone())
            .unwrap_or(Value::Null);
        Some((open, again))
    } else {
        None
    };
    // spec 05 0.2.38 (ADR 0029): through the real responder, an `edit` of the watch sets
    // `min` and takes `max` away with `null`
    let limits = {
        let c = slow_client(env).await;
        c.invoke_one(
            &watch,
            "edit",
            args_map(&[("min", Value::Float(-1.0)), ("max", Value::Null)]),
        )
        .await
        .unwrap_or_else(|e| panic!("{id}: edit w1 with max null: {e}"));
        eventually(&format!("{id}: w1 without max"), 30, || async {
            let m = client_now(env).await?.meta(&watch).await.ok()?;
            let Some(Value::Map(p)) = m.attr_value("params") else {
                return None;
            };
            Some((p.get("min")?.clone(), p.get("max")?.clone()))
                .filter(|(_, max)| *max == Value::Null)
        })
        .await
    };
    AlarmRun {
        raised,
        closed,
        manual,
        next_refused,
        restart,
        limits,
    }
}

/// ADR 0034 run modes: the alarm link embedded in `wyrmd`, as a WASM package (`aw`) and as a
/// process package (`ap`) answer the same scenario alike. A package carries no grants: until an
/// operator grants it `read` on the mock, a watch on it shows `error`.
#[tokio::test(flavor = "multi_thread")]
async fn alarm_three_modes() {
    use wyrm_link_sdk::package::{self, Capabilities, Manifest, PackFile};
    let env = Env::start(
        "alarmmodes",
        r#"links: { m: { driver: "mock", params: { points: 9, rate_hz: 0, depth: 0 } } },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let point = |k: usize| format!("wy/{SITE}/downstream/m/p{k}");
    eventually("mock up", 60, || async {
        last_sample(&env, &point(8)).await
    })
    .await;
    eventually("alarm up", 60, || async {
        c.meta(&format!("wy/{SITE}/downstream/alarm")).await.ok()
    })
    .await;
    let grant = |id: &str| {
        let env = &env;
        let id = id.to_owned();
        async move {
            let watch = BrokerWatch::new(env).await;
            slow_client(env)
                .await
                .invoke_one(
                    &format!("wy/{SITE}/sys/links/{id}"),
                    "grant",
                    args_map(&[
                        ("path", Value::from("wy/{site}/downstream/m")),
                        ("level", Value::from("read")),
                    ]),
                )
                .await
                .unwrap_or_else(|e| panic!("grant {id}: {e}"));
            watch
                .rebuilt(&format!("the rebuild after the grant to {id}"))
                .await;
        }
    };
    // without a grant the subscription is refused: the watch shows the error
    let refused = |id: &str, point: String| {
        let env = &env;
        let root = format!("wy/{SITE}/downstream/{id}");
        async move {
            eventually(&format!("{root}: add_class ng"), 60, || async {
                let r = client_now(env)
                    .await?
                    .with_timeout(Duration::from_secs(60))
                    .invoke_one(&root, "add_class", args_map(&[("id", Value::from("ng"))]))
                    .await;
                match r {
                    Ok(_) => Some(()),
                    Err(e) if e.to_string().contains("exists") => Some(()),
                    Err(_) => None,
                }
            })
            .await;
            slow_client(env)
                .await
                .invoke_one(
                    &format!("{root}/ng"),
                    "add_watch",
                    args_map(&[
                        ("source", Value::from(point.as_str())),
                        ("algorithm", Value::UInt(0)),
                    ]),
                )
                .await
                .unwrap_or_else(|e| panic!("{root}/ng: add_watch: {e}"));
            let err = eventually(&format!("{root}/ng/watches/w1: an error"), 60, || async {
                match dql_attr(env, &format!("{root}/ng/watches/w1"), "error").await {
                    Some(Value::Str(e)) => Some(e),
                    _ => None,
                }
            })
            .await;
            assert!(
                err.contains("no grant") || err.contains("permission"),
                "{root}/ng: {err}"
            );
            let c = slow_client(env).await;
            c.invoke_one(
                &format!("{root}/ng/watches/w1"),
                "remove",
                Value::Map(BTreeMap::new()),
            )
            .await
            .expect("remove the watch");
            c.invoke_one(&format!("{root}/ng"), "remove", Value::Map(BTreeMap::new()))
                .await
                .expect("remove ng");
        }
    };

    let mut runs = vec![("alarm", point(0), false)];
    let wasm = portable_component("wyrm-link-alarm");
    match &wasm {
        Some(component) => {
            let m = Manifest {
                host: None,
                state: None,
                reads_state: None,
                name: "alarm".into(),
                version: "1.0.0".into(),
                description: "the alarm link as a component".into(),
                wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
                kind: wyrm_link_sdk::package::PackageForm::Wasm,
                entries: Default::default(),
                args: Vec::new(),
                entry: Some("alarm.wasm".into()),
                requester: Vec::new(),
                world: Some(wyrm_link_sdk::package::PackageWorld::App),
                capabilities: Some(Capabilities {
                    store_mb: Some(16),
                    ..Capabilities::default()
                }),
            };
            let files = [PackFile {
                path: "alarm.wasm".into(),
                data: component.clone(),
                mode: 0o644,
            }];
            let (ok, msg) = install_zip(&c, "aw", package::pack(&m, &files).unwrap()).await;
            assert!(ok, "install aw: {msg}");
            refused("aw", point(3)).await;
            grant("aw").await;
            runs.push(("aw", point(1), true));
        }
        None => eprintln!(
            "SKIP alarm_three_modes (WASM mode): target wasm32-unknown-unknown is not installed \
             (rustup target add wasm32-unknown-unknown)"
        ),
    }
    // the process package last: its install rebuilds the router
    let zip = driver_package_with(
        "alarm-process",
        "1.0.0",
        "the alarm link as a process",
        "alarm",
        Some(serde_json::json!({ "store_mb": 16 })),
    );
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&slow_client(&env).await, "ap", zip).await;
    assert!(ok, "install ap: {msg}");
    watch.rebuilt("the rebuild after the install of ap").await;
    refused("ap", point(4)).await;
    grant("ap").await;
    runs.push(("ap", point(2), true));
    let reg = env.ctl.registry();
    assert_eq!(reg.links["ap"].mode, wyrm_admin::Mode::Process);
    if wasm.is_some() {
        assert_eq!(reg.links["aw"].driver, "pkg:alarm");
        assert_eq!(reg.links["aw"].mode, wyrm_admin::Mode::Embedded);
    }

    for (id, point, restart) in runs {
        let run = alarm_scenario(&env, id, &point, restart).await;
        let want = AlarmRun {
            raised: (Value::from("alarm"), Value::from("active")),
            closed: Value::from("closed"),
            manual: Value::from("active"),
            next_refused: true,
            restart: restart.then_some((1, Value::from("active"))),
            limits: (Value::Float(-1.0), Value::Null),
        };
        assert_eq!(run, want, "mode of {id}");
    }
    env.stop().await;
}

// ---------- DQL measurements (ADR 0025 D4; `#[ignore]`: run them in release) ----------
//
//   cargo test --release -p wyrmd --test e2e dql_perf -- --ignored --nocapture --test-threads 1

/// CPU seconds this process used (user + system), Linux `/proc/self/stat`.
fn cpu_secs() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // fields after the command (in parentheses): utime and stime are the 12th and 13th
    let rest = s.rsplit_once(')').map(|(_, r)| r).unwrap_or("");
    let f: Vec<&str> = rest.split_whitespace().collect();
    let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (tick(11) + tick(12)) / 100.0
}

fn quantile(v: &[f64], q: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * q).round() as usize]
}

/// One collection on DQL link `dql`: wall ms until the link publishes a table in which every
/// expected row has a value (watched on a subscription, not polled: polling `get_table` would
/// load the link it measures), the link's own `collect_ms`, `lists`, `depth`.
async fn dql_collect(
    c: &WyrmClient,
    dql: &str,
    id: &str,
    text: &str,
    want: usize,
) -> (f64, u64, u64, u64) {
    let q = format!("{dql}/{id}");
    let mut table = c.subscribe(&format!("{q}/table")).await.unwrap();
    let t0 = std::time::Instant::now();
    c.invoke_one(
        dql,
        "add_query",
        args_map(&[
            ("id", Value::from(id)),
            ("text", Value::from(text)),
            ("publish_ms", Value::UInt(100)),
            ("publish", Value::Bool(true)),
        ]),
    )
    .await
    .unwrap_or_else(|e| panic!("add_query {id}: {e}"));
    let mut n = 0;
    let full = loop {
        let left = Duration::from_secs(120).saturating_sub(t0.elapsed());
        let ev = match tokio::time::timeout(left, table.next()).await {
            Ok(ev) => ev,
            Err(_) => {
                let attr = c.meta(&q).await.ok().and_then(|m| m.attr);
                panic!("{id}: {n} of {want} rows; the query: {attr:?}")
            }
        };
        let Some(ValEvent::Sample { sample, .. }) = ev else {
            continue;
        };
        n = match &sample.v {
            Value::Array(r) => r
                .iter()
                .filter(|r| matches!(r, Value::Map(r) if r.get("value").is_some_and(|v| *v != Value::Null)))
                .count(),
            _ => 0,
        };
        if n >= want {
            break t0.elapsed().as_secs_f64() * 1000.0;
        }
    };
    drop(table);
    let attr = c
        .meta(&q)
        .await
        .ok()
        .and_then(|m| m.attr)
        .unwrap_or_default();
    let n = |k: &str| match attr.get(k) {
        Some(Value::UInt(v)) => *v,
        _ => 0,
    };
    let out = (full, n("collect_ms"), n("lists"), n("depth"));
    c.invoke_one(&q, "remove", Value::Map(BTreeMap::new()))
        .await
        .expect("remove");
    tokio::time::sleep(Duration::from_millis(300)).await;
    out
}

/// Three collections of `text`; prints one row: median and max of the full time, the link's
/// `collect_ms`, lists and depth.
async fn dql_collect_row(c: &WyrmClient, dql: &str, label: &str, text: &str, want: usize) {
    let mut full = Vec::new();
    let mut last = (0, 0, 0);
    for i in 0..3 {
        let (f, cm, lists, depth) = dql_collect(c, dql, &format!("m{i}"), text, want).await;
        full.push(f);
        last = (cm, lists, depth);
    }
    eprintln!(
        "| {label} | {want} | {} | {} | {} | {:.0} | {:.0} |",
        last.2,
        last.1,
        last.0,
        quantile(&full, 0.5),
        quantile(&full, 1.0)
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measurement: run in release with --ignored --nocapture"]
async fn dql_perf_local() {
    let env = Env::start(
        "dqlperf",
        r#"links: {
            d2: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 2, fanout: 2 } },
            d4: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 4, fanout: 2 } },
            d8: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 8, fanout: 2 } },
            w10: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 1, fanout: 10 } },
            w100: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 1, fanout: 100 } },
            w900: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 1, fanout: 900 } },
            big: { driver: "mock", params: { points: 5000, rate_hz: 0, depth: 1, fanout: 50 } },
        },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(30));
    let dql = format!("wy/{SITE}/downstream/dql");
    for l in ["d2", "d4", "d8", "w10", "w100", "w900", "big"] {
        eventually(&format!("{l} up"), 120, || async {
            c.children(&format!("wy/{SITE}/downstream/{l}"))
                .await
                .ok()
                .filter(|k| !k.is_empty())
        })
        .await;
    }
    eventually("dql up", 60, || async { c.meta(&dql).await.ok() }).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    eprintln!("\n| tree | rows | depth | lists | collect_ms (link) | table full p50 ms | max ms |");
    eprintln!("|---|---|---|---|---|---|---|");
    for (l, label) in [
        ("d2", "fanout 2, depth 2"),
        ("d4", "fanout 2, depth 4"),
        ("d8", "fanout 2, depth 8"),
        ("w10", "depth 1, fanout 10"),
        ("w100", "depth 1, fanout 100"),
        ("w900", "depth 1, fanout 900"),
    ] {
        let text = format!("list wy/{SITE}/downstream/{l}/** | where type == 'number' | subscribe");
        dql_collect_row(&c, &dql, label, &text, 1000).await;
    }
    let text = format!(
        "list wy/{SITE}/downstream/big/** | where type == 'number' | subscribe | option max_rows=5000"
    );
    dql_collect_row(&c, &dql, "5 000 points, fanout 50", &text, 5000).await;

    // latency: a write on a point → the engine's table (get_table) → the published table
    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("lat")),
            (
                "text",
                Value::from(format!(
                    "list wy/{SITE}/downstream/d2/** | where type == 'number' | subscribe"
                )),
            ),
            ("publish_ms", Value::UInt(100)),
            ("publish", Value::Bool(true)),
        ]),
    )
    .await
    .expect("lat");
    let p0 = format!("wy/{SITE}/downstream/d2/g0/g0/p0");
    // the engine's view through a one-row query: cheap to poll
    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("one")),
            ("text", Value::from(format!("path {p0} | subscribe"))),
        ]),
    )
    .await
    .expect("one");
    let mut table = c.subscribe(&format!("{dql}/lat/table")).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let has = |v: &Value, want: f64| {
        matches!(v, Value::Array(rows) if rows.iter().any(|r| matches!(r, Value::Map(m)
            if m.get("path") == Some(&Value::from(p0.as_str())) && m.get("value") == Some(&Value::Float(want)))))
    };
    let (mut engine_ms, mut pub_ms) = (Vec::new(), Vec::new());
    for i in 0..20 {
        let want = 1000.0 + f64::from(i);
        let t0 = std::time::Instant::now();
        c.set(&p0, Value::Float(want)).await.expect("set");
        loop {
            let t = c
                .invoke_one(
                    &format!("{dql}/one"),
                    "get_table",
                    Value::Map(BTreeMap::new()),
                )
                .await
                .ok()
                .flatten();
            if let Some(Value::Map(m)) = &t {
                if m.get("rows").is_some_and(|r| has(r, want)) {
                    engine_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        while let Some(ev) = tokio::time::timeout(Duration::from_secs(5), table.next())
            .await
            .expect("a table sample")
        {
            if let ValEvent::Sample { sample, .. } = ev {
                if has(&sample.v, want) {
                    pub_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    eprintln!(
        "\nwrite → engine table: p50 {:.1} ms, p99 {:.1} ms; write → published table (publish_ms 100): p50 {:.1} ms, p99 {:.1} ms",
        quantile(&engine_ms, 0.5),
        quantile(&engine_ms, 0.99),
        quantile(&pub_ms, 0.5),
        quantile(&pub_ms, 0.99)
    );

    // a sink: p0 → p4 (a sibling), a set of the source to the write of the target
    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("sink")),
            (
                "text",
                Value::from(format!("path {p0} | subscribe | set ../p4 = value")),
            ),
        ]),
    )
    .await
    .expect("sink");
    let p4 = format!("wy/{SITE}/downstream/d2/g0/g0/p4");
    let mut dst = c.subscribe(&p4).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut sink_ms = Vec::new();
    for i in 0..20 {
        let want = 2000.0 + f64::from(i);
        let t0 = std::time::Instant::now();
        c.set(&p0, Value::Float(want)).await.expect("set");
        while let Some(ev) = tokio::time::timeout(Duration::from_secs(5), dst.next())
            .await
            .expect("a sample of the target")
        {
            if matches!(ev, ValEvent::Sample { ref sample, .. } if sample.v == Value::Float(want)) {
                sink_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    eprintln!(
        "write of a source → sink write of its target: p50 {:.1} ms, p99 {:.1} ms",
        quantile(&sink_ms, 0.5),
        quantile(&sink_ms, 0.99)
    );

    // idle: two queries ready, nothing changes → no message from the DQL link
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut all = c.subscribe(&format!("{dql}/**")).await.unwrap();
    // the stored values come first
    while tokio::time::timeout(Duration::from_millis(500), all.next())
        .await
        .is_ok()
    {}
    let t0 = std::time::Instant::now();
    let mut n = 0;
    while t0.elapsed() < Duration::from_secs(10) {
        if let Ok(Some(_)) = tokio::time::timeout(Duration::from_millis(200), all.next()).await {
            n += 1;
        }
    }
    eprintln!("idle, 3 queries ready, 10 s: {n} samples from the DQL link");
    env.stop().await;

    // CPU at 50k samples/s: the broker process (router, mock, DQL in one process) without and
    // with a query that subscribes all 5 000 points
    let env = Env::start(
        "dqlcpu",
        r#"links: { hot: { driver: "mock", params: { points: 5000, rate_hz: 10, depth: 1, fanout: 50 } } },"#,
    )
    .await;
    let c = env.client().await.with_timeout(Duration::from_secs(30));
    eventually("hot up", 120, || async {
        c.children(&format!("wy/{SITE}/downstream/hot"))
            .await
            .ok()
            .filter(|k| !k.is_empty())
    })
    .await;
    eventually("dql up", 60, || async { c.meta(&dql).await.ok() }).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let busy = |secs: u64| async move {
        let (c0, t0) = (cpu_secs(), std::time::Instant::now());
        tokio::time::sleep(Duration::from_secs(secs)).await;
        (cpu_secs() - c0) / t0.elapsed().as_secs_f64() * 100.0
    };
    // samples per second an independent subscriber sees on the mock
    let rate = || {
        let c = c.clone();
        async move {
            let mut s = c
                .subscribe(&format!("wy/{SITE}/downstream/hot/**"))
                .await
                .unwrap();
            // the stored values first
            while tokio::time::timeout(Duration::from_millis(300), s.next())
                .await
                .is_ok_and(|e| e.is_some())
            {}
            let (t0, mut n) = (std::time::Instant::now(), 0u64);
            while t0.elapsed() < Duration::from_secs(3) {
                if let Ok(Some(_)) =
                    tokio::time::timeout(Duration::from_millis(100), s.next()).await
                {
                    n += 1;
                }
            }
            n as f64 / t0.elapsed().as_secs_f64()
        }
    };
    eprintln!("samples/s seen without the query: {:.0}", rate().await);
    let without = busy(10).await;
    c.invoke_one(
        &dql,
        "add_query",
        args_map(&[
            ("id", Value::from("hot")),
            (
                "text",
                Value::from(format!(
                    "list wy/{SITE}/downstream/hot/** | where type == 'number' | subscribe | option max_rows=5000"
                )),
            ),
            ("publish", Value::Bool(true)),
        ]),
    )
    .await
    .expect("hot");
    eventually("hot table full", 120, || async {
        dql_attr(&env, &format!("{dql}/hot"), "rows")
            .await
            .filter(|r| *r == Value::UInt(5000))
    })
    .await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let with = busy(10).await;
    eprintln!("samples/s seen with the query: {:.0}", rate().await);
    let fresh = last_sample(&env, &format!("{dql}/hot/table")).await;
    eprintln!(
        "the query's table: last published {:?} ms ago, errors {:?}, refetches {:?}",
        fresh.map(|s| (wyrm_link_sdk::now_us().saturating_sub(s.t)) / 1000),
        dql_attr(&env, &format!("{dql}/hot"), "errors").await,
        dql_attr(&env, &format!("{dql}/hot"), "refetches").await,
    );
    eprintln!(
        "50k samples/s: broker process {without:.0} % of one core without a query, {with:.0} % with a query over all 5 000 points (DQL: {:.0} %), {} cores here",
        with - without,
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0)
    );
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "measurement: run in release with --ignored --nocapture"]
async fn dql_perf_chain() {
    // the topology of `chain_of_three_brokers`, one tree `t` on every site
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let own = |seed: u8| {
        hex::encode(
            ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                .verifying_key()
                .to_bytes(),
        )
    };
    let (edge_admin, plant_admin) = (own(11), own(12));
    let (c_dir, e_dir, p_dir) = (
        temp_dir("dq-central"),
        temp_dir("dq-edge"),
        temp_dir("dq-plant"),
    );
    let (c_tcp, c_quic, e_tcp, e_quic, p_tcp) = (
        free_port(),
        free_port(),
        free_port(),
        free_port(),
        free_port(),
    );
    let tree =
        r#"t: { driver: "mock", params: { points: 1000, rate_hz: 0, depth: 2, fanout: 10 } }"#;
    let cfg = |text: String| Config::from_json5(&text).unwrap();
    let central = cfg(format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}",
                        downstream: [{{ site: "edge", via: ["plant"] }}] }},
              links: {{ {tree} }} }}"#,
        c_dir.display(),
    ));
    let up = upstream_entry("central", c_quic, &c_dir, "edge");
    let edge = cfg(format!(
        r#"{{ site: "edge", data_dir: "{}", listen: ["tcp/127.0.0.1:{e_tcp}"],
              admin_keys: ["{edge_admin}"],
              peers: {{ listen: "quic/127.0.0.1:{e_quic}",
                        upstream: [{up}],
                        downstream: [{{ site: "plant" }}] }},
              links: {{ {tree} }} }}"#,
        e_dir.display(),
    ));
    let up = upstream_entry("edge", e_quic, &e_dir, "plant");
    let plant = cfg(format!(
        r#"{{ site: "plant", data_dir: "{}", listen: ["tcp/127.0.0.1:{p_tcp}"],
              admin_keys: ["{plant_admin}"],
              peers: {{ upstream: [{up}] }},
              links: {{ {tree} }} }}"#,
        p_dir.display(),
    ));
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let mut daemons = Vec::new();
    for d in [central, edge, plant] {
        daemons.push(open_daemon(d, exe.clone()).unwrap());
    }
    let (mut senders, mut tasks) = (Vec::new(), Vec::new());
    for d in daemons {
        let (tx, rx) = oneshot::channel::<()>();
        senders.push(tx);
        tasks.push(tokio::spawn(d.run_until(async {
            let _ = rx.await;
        })));
    }
    let mut zc = zenoh::Config::default();
    zc.insert_json5("mode", r#""client""#).unwrap();
    zc.insert_json5(
        "connect/endpoints",
        &format!(r#"["tcp/127.0.0.1:{c_tcp}"]"#),
    )
    .unwrap();
    zc.insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    zc.insert_json5("connect/timeout_ms", "5000").unwrap();
    let session = zenoh::open(zc).await.unwrap();
    let c = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(key.clone(), "central")))
        .with_timeout(Duration::from_secs(30));
    let to_plant = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(key.clone(), "plant")))
        .with_timeout(Duration::from_secs(10));
    eventually("plant trusts central's keys", 60, || async {
        (signer_sites(&to_plant, "plant", "write").await == ["central", "edge", "plant"])
            .then_some(())
    })
    .await;
    for s in ["central", "edge", "plant"] {
        eventually(&format!("{s}/t seen from central"), 60, || async {
            c.children(&format!("wy/{s}/downstream/t"))
                .await
                .ok()
                .filter(|k| k.len() == 10)
        })
        .await;
    }
    let dql = "wy/central/downstream/dql";
    // central's DQL rebuilt with the peers it reaches: wait for its first answer
    eventually("central dql up", 60, || async { c.meta(dql).await.ok() }).await;
    tokio::time::sleep(Duration::from_secs(3)).await;

    eprintln!("\n| tree (1 000 points, fanout 10, depth 2) | rows | depth | lists | collect_ms (link) | table full p50 ms | max ms |");
    eprintln!("|---|---|---|---|---|---|---|");
    // twice, in both orders: the first query to a site also opens its routes
    for (s, hops) in [
        ("central", "here"),
        ("edge", "1 hop"),
        ("plant", "2 hops"),
        ("plant", "2 hops, again"),
        ("edge", "1 hop, again"),
        ("central", "here, again"),
    ] {
        let text = format!("list wy/{s}/downstream/t/** | where type == 'number' | subscribe");
        dql_collect_row(&c, dql, &format!("{s} ({hops})"), &text, 1000).await;
    }

    // a write two hops down → central's engine table
    c.invoke_one(
        dql,
        "add_query",
        args_map(&[
            ("id", Value::from("far")),
            (
                "text",
                Value::from("path wy/plant/downstream/t/g0/g0/p0 | subscribe"),
            ),
        ]),
    )
    .await
    .expect("far");
    let p0 = "wy/plant/downstream/t/g0/g0/p0";
    eventually("far ready", 60, || async {
        c.meta(&format!("{dql}/far"))
            .await
            .ok()
            .and_then(|m| m.attr)
            .filter(|a| a.get("status") == Some(&Value::from("ready")))
    })
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut ms = Vec::new();
    for i in 0..20 {
        let want = 3000.0 + f64::from(i);
        let t0 = std::time::Instant::now();
        to_plant
            .set(p0, Value::Float(want))
            .await
            .expect("set on plant");
        loop {
            let t = c
                .invoke_one(
                    &format!("{dql}/far"),
                    "get_table",
                    Value::Map(BTreeMap::new()),
                )
                .await
                .ok()
                .flatten();
            let seen = matches!(&t, Some(Value::Map(m)) if matches!(m.get("rows"), Some(Value::Array(rows))
                if rows.iter().any(|r| matches!(r, Value::Map(r)
                    if r.get("path") == Some(&Value::from(p0)) && r.get("value") == Some(&Value::Float(want))))));
            if seen {
                ms.push(t0.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            assert!(
                t0.elapsed() < Duration::from_secs(10),
                "the write on plant never reached central's table"
            );
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    eprintln!(
        "\nwrite on plant (2 hops down) → central's engine table: p50 {:.1} ms, p99 {:.1} ms",
        quantile(&ms, 0.5),
        quantile(&ms, 0.99)
    );
    for tx in senders {
        let _ = tx.send(());
    }
    for t in tasks {
        let _ = t.await;
    }
}

/// A fake MQTT broker on loopback for the platform links (ADR 0035, 0074): CONNACK every client, record the
/// topics published, PUBACK QoS 1.
type Published = Arc<std::sync::Mutex<Vec<(String, Vec<u8>)>>>;

fn fake_mqtt_broker() -> (u16, Published) {
    let (port, seen, _) = fake_mqtt_broker_with_inbox();
    (port, seen)
}

/// As [`fake_mqtt_broker`], with an inbox: each `(topic, payload)` put there goes to the client
/// (non-retained) at its next packet.
fn fake_mqtt_broker_with_inbox() -> (u16, Published, Published) {
    use std::io::{Read, Write};
    use wyrm_uplink::mqtt::{self, Packet, Parser};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen: Published = Arc::default();
    let inbox: Published = Arc::default();
    let (s2, i2) = (seen.clone(), inbox.clone());
    std::thread::spawn(move || {
        for mut stream in l.incoming().flatten() {
            let (seen, inbox) = (s2.clone(), i2.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 65536];
                let mut parser = Parser::default();
                let mut first = true;
                loop {
                    let n = match stream.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => n,
                    };
                    if first {
                        // the CONNECT: skip it whole (its remaining length is one byte here)
                        first = false;
                        let len = usize::from(buf[1]);
                        stream.write_all(&[0x20, 2, 0, 0]).unwrap();
                        parser.feed(&buf[2 + len..n]).unwrap();
                    } else {
                        parser.feed(&buf[..n]).unwrap();
                    }
                    while let Some(p) = parser.packet().unwrap() {
                        for (t, p) in std::mem::take(&mut *inbox.lock().unwrap()) {
                            stream
                                .write_all(&mqtt::publish(&t, &p, 0, false, None))
                                .unwrap();
                        }
                        match p {
                            Packet::Publish {
                                topic,
                                payload,
                                qos,
                                id,
                                ..
                            } => {
                                seen.lock().unwrap().push((topic, payload));
                                if let (1, Some(id)) = (qos, id) {
                                    stream.write_all(&mqtt::puback(id)).unwrap();
                                }
                            }
                            Packet::Other(mqtt::PINGREQ) => stream.write_all(&[0xd0, 0]).unwrap(),
                            Packet::Other(mqtt::DISCONNECT) => return,
                            _ => {}
                        }
                    }
                }
            });
        }
    });
    (port, seen, inbox)
}

/// A platform link reads and writes only what an operator grants it (ADR 0013, 0074).
async fn grant_to(env: &Env, id: &str, path: &str, level: &str) {
    let watch = BrokerWatch::new(env).await;
    slow_client(env)
        .await
        .invoke_one(
            &format!("wy/{SITE}/sys/links/{id}"),
            "grant",
            args_map(&[("path", Value::from(path)), ("level", Value::from(level))]),
        )
        .await
        .unwrap_or_else(|e| panic!("grant {id}: {e}"));
    watch
        .rebuilt(&format!("the rebuild after the grant to {id}"))
        .await;
}

/// ADR 0070, 0074: an upstream of the Home Assistant link announces the mock's points from
/// their meta and a command on `<prefix>/~set/<site>/<path>` reaches the point: the link has
/// no key of its own, an operator grants it `write` where commands should land, and it sends
/// within its author's rights.
#[tokio::test(flavor = "multi_thread")]
async fn uplink_home_assistant_command_reaches_a_point() {
    let (port, seen, inbox) = fake_mqtt_broker_with_inbox();
    let env = Env::start(
        "uplink-ha",
        &format!(
            r#"links: {{ m: {{ driver: "mock", params: {{ points: 2, rate_hz: 0, depth: 0 }} }},
                        up: {{ driver: "uplink-homeassistant", params: {{ net: "127.0.0.1:{port}" }} }} }},"#
        ),
    )
    .await;
    grant_to(&env, "up", "wy/{site}/downstream/m", "write").await;
    let c = env.client().await.with_timeout(Duration::from_secs(30));
    let uplink = format!("wy/{SITE}/downstream/up");
    eventually("the link up", 60, || async { c.meta(&uplink).await.ok() }).await;
    c.invoke_one(
        &uplink,
        "add_upstream",
        args_map(&[
            ("name", Value::from("ha")),
            ("url", Value::from(format!("mqtt://127.0.0.1:{port}"))),
            ("select", Value::from(format!("wy/{SITE}/downstream/m"))),
            ("flush_ms", Value::UInt(100)),
            ("commands", Value::Bool(true)),
        ]),
    )
    .await
    .expect("add_upstream");
    let p1 = format!("wy/{SITE}/downstream/m/p1");
    let config = format!(
        "homeassistant/number/{}/config",
        wyrm_link_uplink_homeassistant::ha::unique_id(&p1)
    );
    eventually("p1 announced as a number", 60, || async {
        seen.lock()
            .unwrap()
            .iter()
            .find(|(t, p)| *t == config && !p.is_empty())
            .cloned()
    })
    .await;
    // the availability topic is under the link's own key, which the host told the app
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .any(|(t, _)| *t == format!("wyrm/{SITE}/downstream/up/ha/availability")));
    inbox.lock().unwrap().push((
        format!("wyrm/~set/{SITE}/downstream/m/p1"),
        b"42.5".to_vec(),
    ));
    eventually("p1 took the command", 60, || async {
        // a value of the site makes the link send, so the broker hands over the command
        c.set(&format!("wy/{SITE}/downstream/m/p0"), Value::Float(1.0))
            .await
            .ok();
        last_sample(&env, &p1)
            .await
            .filter(|s| s.v == Value::Float(42.5))
    })
    .await;
    let ok = last_sample(&env, &format!("{uplink}/ha/commands")).await;
    assert!(
        matches!(ok.map(|s| s.v), Some(Value::UInt(n)) if n >= 1),
        "commands counted"
    );
    env.stop().await;
}

/// ADR 0035, 0074: a link of driver `uplink-mqtt` takes an MQTT upstream with one action and
/// the site's values reach the broker as topics; a host outside the link's `net` is refused at
/// Add; the link's root says what its upstreams do (ADR 0056 §4).
#[tokio::test(flavor = "multi_thread")]
async fn uplink_mqtt_publishes_to_an_mqtt_broker() {
    let (port, seen) = fake_mqtt_broker();
    let env = Env::start(
        "uplink",
        &format!(
            r#"links: {{ m: {{ driver: "mock", params: {{ points: 3, rate_hz: 0, depth: 0 }} }},
                        up: {{ driver: "uplink-mqtt", params: {{ net: "127.0.0.1:{port}" }} }} }},"#
        ),
    )
    .await;
    grant_to(&env, "up", "wy/{site}/downstream", "read").await;
    let c = env.client().await.with_timeout(Duration::from_secs(30));
    let uplink = format!("wy/{SITE}/downstream/up");
    eventually("the link up", 60, || async { c.meta(&uplink).await.ok() }).await;
    // a host the allowlist does not cover is refused
    let r = c
        .invoke_one(
            &uplink,
            "add_upstream",
            args_map(&[
                ("name", Value::from("far")),
                ("url", Value::from("mqtts://broker.example")),
            ]),
        )
        .await;
    assert!(r.is_err(), "not in net: {r:?}");
    // the default selection is this site's `downstream`: the link's own nodes are under it
    c.invoke_one(
        &uplink,
        "add_upstream",
        args_map(&[
            ("name", Value::from("uns")),
            ("url", Value::from(format!("mqtt://127.0.0.1:{port}"))),
            ("flush_ms", Value::UInt(100)),
        ]),
    )
    .await
    .expect("add_upstream");
    eventually("connected", 60, || async {
        last_sample(&env, &format!("{uplink}/uns/status"))
            .await
            .filter(|s| s.v == Value::from("connected"))
    })
    .await;
    eventually("the root says so", 60, || async {
        last_sample(&env, &format!("{uplink}/status"))
            .await
            .filter(|s| s.v == Value::from("connected"))
    })
    .await;
    c.set(&format!("wy/{SITE}/downstream/m/p1"), Value::Float(4.5))
        .await
        .expect("set p1");
    let topic = format!("wyrm/{SITE}/downstream/m/p1");
    eventually("the value is on the broker", 60, || async {
        seen.lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(t, p)| *t == topic && String::from_utf8_lossy(p).contains("4.5"))
            .cloned()
    })
    .await;
    let published = last_sample(&env, &format!("{uplink}/uns/published"))
        .await
        .map(|s| s.v);
    assert!(
        matches!(published, Some(Value::UInt(n)) if n >= 3),
        "{published:?}"
    );
    // its own nodes never go up
    assert!(!seen
        .lock()
        .unwrap()
        .iter()
        .any(|(t, _)| t.contains("/downstream/up/")));
    env.stop().await;
}
