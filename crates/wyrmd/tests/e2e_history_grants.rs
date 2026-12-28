//! End-to-end tests: history_grants.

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
use std::sync::Arc;
use std::time::Duration;
use wyrm_client::{SigningTokens, ValEvent, WyrmClient};
use wyrm_core::Value;

/// The `secrets` map of a `hello` reply; `None` when no reply came (the
/// session met a router that a rebuild was closing).
async fn hello_secrets(
    s: &zenoh::Session,
    id: &str,
    token: &str,
) -> Option<BTreeMap<String, Value>> {
    let mut args = BTreeMap::new();
    args.insert("token".to_owned(), Value::Bytes(token.as_bytes().to_vec()));
    let r = s
        .get(format!("wy/{SITE}/sys/links/{id}/~act/hello"))
        .payload(wyrm_core::codec::to_vec(&Value::Map(args)).unwrap())
        .timeout(Duration::from_secs(5))
        .await
        .unwrap();
    let reply = r.recv_async().await.ok()?;
    let v: Value =
        wyrm_core::codec::from_slice(&reply.result().unwrap().payload().to_bytes()).unwrap();
    match v {
        Value::Map(mut m) => match m.remove("secrets") {
            Some(Value::Map(s)) => Some(s),
            other => panic!("secrets: {other:?}"),
        },
        other => panic!("hello: {other:?}"),
    }
}

/// The `grants` of a `hello` reply as `(path, perm code)`.
async fn hello_grants(s: &zenoh::Session, id: &str, token: &str) -> Option<Vec<(String, u64)>> {
    let mut args = BTreeMap::new();
    args.insert("token".to_owned(), Value::Bytes(token.as_bytes().to_vec()));
    let r = s
        .get(format!("wy/{SITE}/sys/links/{id}/~act/hello"))
        .payload(wyrm_core::codec::to_vec(&Value::Map(args)).unwrap())
        .timeout(Duration::from_secs(5))
        .await
        .unwrap();
    let reply = r.recv_async().await.ok()?;
    let v: Value =
        wyrm_core::codec::from_slice(&reply.result().unwrap().payload().to_bytes()).unwrap();
    let Value::Map(mut m) = v else { return None };
    let Some(Value::Array(rows)) = m.remove("grants") else {
        return None;
    };
    rows.into_iter()
        .map(|r| match r {
            Value::Array(g) => match (&g[0], g[1].as_f64()) {
                (Value::Str(p), Some(c)) => Some((p.clone(), c as u64)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// ADR 0026: a history sink hands its link the rows of its groups in
/// batches. Only the link (its requester key, subject `link:<id>`) may ask,
/// over the ACL rule of its own sink; `after` confirms; a person cannot move
/// the cursor; a removed sink answers no more.
#[tokio::test(flavor = "multi_thread")]
async fn history_sink_feeds_its_link() {
    let env = Env::start(
        "sinks",
        &format!(r#"{MOCK} links: {{ rec: {{ driver: "x", mode: "external" }} }},"#)
            .replace("}, links: {", ","),
    )
    .await;
    let token = std::fs::read_to_string(env.ctl.config().data_dir.join("links/rec/token")).unwrap();
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let hist = format!("wy/{SITE}/sys/history");
    let p0 = format!("wy/{SITE}/downstream/mock/g0/p0");
    eventually("mock up", 20, || async { c.meta(&p0).await.ok() }).await;
    // group g goes to the sink, group other does not
    for (group, point) in [("g", "g0/p0"), ("other", "g0/p1")] {
        c.invoke_one(
            &hist,
            "add_watch_group",
            m(&[
                ("name", Value::from(group)),
                ("logging_type", Value::from("All Data")),
                ("buffer_flush_time", Value::UInt(0)),
            ]),
        )
        .await
        .unwrap();
        c.invoke_one(
            &format!("{hist}/{group}"),
            "add_watch_path",
            m(&[("path", Value::from(format!("downstream/mock/{point}")))]),
        )
        .await
        .unwrap();
    }
    c.invoke_one(
        &format!("{hist}/sinks"),
        "add_sink",
        m(&[
            ("name", Value::from("cloud")),
            ("link", Value::from("rec")),
            ("groups", Value::from("g")),
        ]),
    )
    .await
    .unwrap();
    let sink = format!("{hist}/sinks/cloud");
    // a person (admin key) cannot take batches: that would confirm rows
    let e = c
        .invoke_one(&sink, "next", m(&[]))
        .await
        .expect_err("a person moving the cursor");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // the link, with its requester key (after the rebuild), over TLS
    let as_rec = |key: ed25519_dalek::SigningKey| {
        let env = &env;
        async move {
            let s = env.tls_session("rec").await;
            WyrmClient::new(s)
                .with_timeout(Duration::from_secs(3))
                .with_tokens(Arc::new(
                    SigningTokens::new(key, SITE).subject("link:rec".to_owned()),
                ))
        }
    };
    let rows_of = |v: &Value| -> (Vec<(u64, String)>, u64) {
        let Value::Map(r) = v else {
            panic!("not a map: {v:?}")
        };
        let Some(Value::Array(rows)) = r.get("rows") else {
            panic!("no rows: {r:?}")
        };
        let rows = rows
            .iter()
            .map(|row| {
                let Value::Map(row) = row else {
                    panic!("row {row:?}")
                };
                let (Some(Value::UInt(seq)), Some(Value::Str(key))) =
                    (row.get("seq"), row.get("key"))
                else {
                    panic!("row {row:?}")
                };
                (*seq, key.clone())
            })
            .collect();
        let Some(Value::UInt(next)) = r.get("next") else {
            panic!("no next: {r:?}")
        };
        // the journal's last entry when read (ADR 0056): never before `next`
        let Some(Value::UInt(last)) = r.get("last") else {
            panic!("no last: {r:?}")
        };
        assert!(last >= next, "last {last} < next {next}");
        (rows, *next)
    };
    let (key, first) = eventually("the link reads its first rows", 30, || async {
        let s = env.tls_session("rec").await;
        let secrets = hello_secrets(&s, "rec", &token).await?;
        let Some(Value::Bytes(seed)) = secrets.get(wyrm_link_sdk::REQUESTER_KEY) else {
            return None;
        };
        let key = ed25519_dalek::SigningKey::from_bytes(&seed[..].try_into().ok()?);
        let rec = as_rec(key.clone()).await;
        let v = rec.invoke_one(&sink, "next", m(&[])).await.ok()??;
        (!rows_of(&v).0.is_empty()).then_some((key, v))
    })
    .await;
    let (rows, next) = rows_of(&first);
    assert!(rows.iter().all(|(_, k)| *k == p0), "only group g: {rows:?}");
    assert!(
        rows.windows(2).all(|w| w[0].0 < w[1].0),
        "in order: {rows:?}"
    );
    assert!(next >= rows.last().unwrap().0);
    // confirm, and get what came after
    let rec = as_rec(key).await;
    let v = eventually("rows after the confirmed ones", 20, || async {
        let v = rec
            .invoke_one(&sink, "next", m(&[("after", Value::UInt(next))]))
            .await
            .ok()??;
        (!rows_of(&v).0.is_empty()).then_some(v)
    })
    .await;
    let (later, _) = rows_of(&v);
    assert!(later.iter().all(|(seq, _)| *seq > next), "{later:?}");
    let mut confirmed = c.subscribe(&format!("{sink}/confirmed_seq")).await.unwrap();
    let got = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(ev) = confirmed.next().await {
            if let ValEvent::Sample { sample, .. } = ev {
                return Some(sample.v);
            }
        }
        None
    })
    .await;
    assert_eq!(got, Ok(Some(Value::UInt(next))), "confirmed_seq");
    drop(confirmed);
    let e = rec
        .invoke_one(&sink, "next", m(&[("after", Value::UInt(u64::MAX >> 12))]))
        .await
        .expect_err("after beyond the journal");
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    // removed: no more batches
    c.invoke_one(&sink, "remove", m(&[])).await.unwrap();
    assert!(rec.invoke_one(&sink, "next", m(&[])).await.is_err());
    assert!(env.ctl.registry().historian.sinks.is_empty());
    env.stop().await;
}

/// A link as a requester (DSA `isRequester`, owner decision 2026-10-22):
/// grants open the ACL to other branches and make every link trust its
/// requester key up to the grant's level and under the grant's path.
/// spec 05 0.2.33: a responder says on its root that it answers `~act/<a>?check`, and a check
/// refuses what the action would refuse and does nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_check_does_nothing() {
    let env = Env::start("check", "").await;
    let c = env.client().await;
    let root = format!("wy/{SITE}/storage");
    let args = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    for r in [
        root.clone(),
        format!("wy/{SITE}/sys"),
        format!("wy/{SITE}/dataflows"),
    ] {
        let m = c.meta(&r).await.unwrap();
        assert_eq!(m.attr_value("check"), Some(&Value::Bool(true)), "{r}");
    }
    c.invoke_check(&root, "add_node", args(&[("name", "plant".into())]))
        .await
        .unwrap();
    assert!(
        c.meta(&format!("{root}/plant")).await.is_err(),
        "nothing made"
    );
    // what the action refuses, the check refuses: a missing required argument, the link's own
    // rule (a name that is no segment)
    assert!(c.invoke_check(&root, "add_node", args(&[])).await.is_err());
    assert!(c
        .invoke_check(&root, "add_node", args(&[("name", "bad name!".into())]))
        .await
        .is_err());
    // and an unknown action
    assert!(c
        .invoke_check(&root, "no_such_action", args(&[]))
        .await
        .is_err());
    // the action itself still runs
    c.invoke_one(&root, "add_node", args(&[("name", "plant".into())]))
        .await
        .unwrap();
    assert!(c.meta(&format!("{root}/plant")).await.is_ok());
    // the audit names the check apart from the action
    eventually("audited", 10, || async {
        env.ctl
            .audit_tail(50)
            .iter()
            .any(|r| r.op.name() == "check")
            .then_some(())
    })
    .await;
    drop(c);
    env.stop().await;
}

/// ADR 0046: a link granted `write` on a folder of the site's storage writes
/// there with its requester key, and nowhere else in storage; write on the
/// whole of storage is refused.
#[tokio::test(flavor = "multi_thread")]
async fn link_grant_on_a_storage_folder() {
    let env = Env::start(
        "storage-grant",
        r#"links: { rec: { driver: "x", mode: "external" } },"#,
    )
    .await;
    let token = std::fs::read_to_string(env.ctl.config().data_dir.join("links/rec/token")).unwrap();
    let c = env.client().await;
    let root = format!("wy/{SITE}/storage");
    let sys = format!("wy/{SITE}/sys/links/rec");
    let args = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    for folder in ["dvpsm", "other"] {
        c.invoke_one(&root, "add_node", args(&[("name", folder.into())]))
            .await
            .unwrap();
        c.invoke_one(
            &format!("{root}/{folder}"),
            "add_value",
            args(&[("name", "cmd".into()), ("type", Value::from("number"))]),
        )
        .await
        .unwrap();
    }
    let grant = |path: &str, level: &str| {
        args(&[("path", Value::from(path)), ("level", Value::from(level))])
    };
    assert!(
        c.invoke_one(&sys, "grant", grant("wy/{site}/storage", "write"))
            .await
            .is_err(),
        "write on all of storage: refused"
    );
    c.invoke_one(&sys, "grant", grant("wy/{site}/storage/dvpsm", "write"))
        .await
        .unwrap();
    // what the link reaches shows under sys/links/<id> (administrators only)
    eventually("grants in the link's sys node", 15, || async {
        let m = c.meta(&sys).await.ok()?;
        let g = format!("{:?}", m.attr_value("grants")?);
        (g.contains("wy/{site}/storage/dvpsm") && g.contains("write")).then_some(())
    })
    .await;
    let as_rec = |key: ed25519_dalek::SigningKey| {
        let env = &env;
        async move {
            let s = env.tls_session("rec").await;
            WyrmClient::new(s)
                .with_timeout(Duration::from_secs(2))
                .with_tokens(Arc::new(
                    SigningTokens::new(key, SITE).subject("link:rec".to_owned()),
                ))
        }
    };
    let key = eventually("a write into its folder", 20, || async {
        let s = env.tls_session("rec").await;
        let secrets = hello_secrets(&s, "rec", &token).await?;
        let Some(Value::Bytes(seed)) = secrets.get(wyrm_link_sdk::REQUESTER_KEY) else {
            return None;
        };
        let key = ed25519_dalek::SigningKey::from_bytes(&seed[..].try_into().ok()?);
        let rec = as_rec(key.clone()).await;
        rec.set(&format!("{root}/dvpsm/cmd"), 1.0).await.ok()?;
        Some(key)
    })
    .await;
    eventually("the value it wrote", 10, || async {
        (last_val(&c, &format!("{root}/dvpsm/cmd")).await? == Value::Float(1.0)).then_some(())
    })
    .await;
    let rec = as_rec(key).await;
    assert!(
        rec.set(&format!("{root}/other/cmd"), 2.0).await.is_err(),
        "another folder: refused"
    );
    assert!(
        rec.meta(&format!("{root}/other/cmd")).await.is_err(),
        "not even read outside its grant"
    );
    // rename and duplicate write under the parent: not out of the folder,
    // within it as usual
    let name = |n: &str| args(&[("name", Value::from(n))]);
    for action in ["rename", "duplicate"] {
        let e = rec
            .invoke_one(&format!("{root}/dvpsm"), action, name("copy"))
            .await
            .unwrap_err();
        assert!(
            format!("{e}").contains("needs write on"),
            "{action} of the granted folder: {e}"
        );
    }
    rec.invoke_one(&format!("{root}/dvpsm/cmd"), "duplicate", name("cmd2"))
        .await
        .unwrap();
    assert!(c.meta(&format!("{root}/dvpsm/cmd2")).await.is_ok());
    assert!(c.meta(&format!("{root}/copy")).await.is_err());
    drop(c);
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn link_grants_make_a_requester() {
    let env = Env::start(
        "requester",
        &format!(r#"{MOCK} links: {{ rec: {{ driver: "x", mode: "external" }} }},"#)
            .replace("}, links: {", ","),
    )
    .await;
    let token = std::fs::read_to_string(env.ctl.config().data_dir.join("links/rec/token")).unwrap();
    let mock = format!("wy/{SITE}/downstream/mock");
    let sys = format!("wy/{SITE}/sys/links/rec");
    let grant = |level: &str| {
        Value::Map(BTreeMap::from([
            ("path".to_owned(), Value::from("wy/{site}/downstream/mock")),
            ("level".to_owned(), Value::from(level)),
        ]))
    };
    // as link `rec`: tokens signed with its requester key
    let as_rec = |key: Option<ed25519_dalek::SigningKey>| {
        let env = &env;
        async move {
            let s = env.tls_session("rec").await;
            let c = WyrmClient::new(s).with_timeout(Duration::from_secs(2));
            match key {
                Some(k) => c.with_tokens(Arc::new(
                    SigningTokens::new(k, SITE).subject("link:rec".to_owned()),
                )),
                None => c,
            }
        }
    };
    let rec = as_rec(None).await;
    assert!(rec.meta(&mock).await.is_err(), "no grant: the ACL drops it");

    env.client()
        .await
        .invoke_one(&sys, "grant", grant("read"))
        .await
        .unwrap();
    assert_eq!(env.ctl.registry().links["rec"].grants.len(), 1);
    let key = eventually("read after the rebuild", 15, || async {
        let s = env.tls_session("rec").await;
        let secrets = hello_secrets(&s, "rec", &token).await?;
        let Some(Value::Bytes(seed)) = secrets.get(wyrm_link_sdk::REQUESTER_KEY) else {
            return None;
        };
        let key = ed25519_dalek::SigningKey::from_bytes(&seed[..].try_into().ok()?);
        let rec = as_rec(Some(key.clone())).await;
        rec.meta(&mock).await.ok()?;
        Some(key)
    })
    .await;
    let rec = as_rec(Some(key.clone())).await;
    assert!(
        rec.set(&format!("{mock}/g0/p0"), 5.0).await.is_err(),
        "read: no set"
    );
    // the link itself learns its grants with `{site}` expanded (ADR 0023)
    let s = env.tls_session("rec").await;
    assert_eq!(
        hello_grants(&s, "rec", &token).await,
        Some(vec![(
            mock.clone(),
            u64::from(wyrm_core::Perm::Read.code())
        )]),
        "hello carries the grants"
    );

    env.client()
        .await
        .invoke_one(&sys, "grant", grant("write"))
        .await
        .unwrap();
    eventually("set after the rebuild", 15, || async {
        let rec = as_rec(Some(key.clone())).await;
        rec.set(&format!("{mock}/g0/p0"), 6.0).await.ok()
    })
    .await;
    // the key signs only as `link:rec` (the audit names the real caller)
    let spoof = WyrmClient::new(env.tls_session("rec").await)
        .with_timeout(Duration::from_secs(2))
        .with_tokens(Arc::new(
            SigningTokens::new(key.clone(), SITE).subject("user:admin".to_owned()),
        ));
    assert!(
        spoof.set(&format!("{mock}/g0/p0"), 7.0).await.is_err(),
        "another subject: refused"
    );
    // the grant does not reach sys
    let rec = as_rec(Some(key.clone())).await;
    assert!(
        rec.meta(&format!("wy/{SITE}/sys/links")).await.is_err(),
        "never sys"
    );
    // grants show in Get Permissions and in the audit
    let rows = env
        .client()
        .await
        .invoke_one(
            &format!("wy/{SITE}/sys"),
            "get_permissions",
            Value::Map(Default::default()),
        )
        .await
        .unwrap();
    assert!(format!("{rows:?}").contains("wy/{site}/downstream/mock"));
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "link_grant"));
    env.stop().await;
}

/// The embedded historian (ADR 0014): a watch group records a mock point,
/// Get History answers raw rows and rollups, recording goes on across a
/// router rebuild and the rows survive a restart.
#[tokio::test(flavor = "multi_thread")]
async fn history_records_and_answers() {
    let dir = temp_dir("history");
    let env = Env::start_in(&dir, MOCK).await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let hist = format!("wy/{SITE}/sys/history");
    c.invoke_one(
        &hist,
        "add_watch_group",
        m(&[
            ("name", Value::from("g")),
            ("logging_type", Value::from("All Data")),
            ("buffer_flush_time", Value::Float(0.2)),
        ]),
    )
    .await
    .unwrap();
    let group = format!("{hist}/g");
    let watch = |path: &str| m(&[("path", Value::from(path))]);
    c.invoke_one(&group, "add_watch_path", watch("downstream/mock/g0/p0"))
        .await
        .unwrap();
    for bad in [
        "wy/other/downstream/mock/p",
        "wy/e2e/sys/links/mock",
        "downstream/mock/**",
    ] {
        assert!(
            c.invoke_one(&group, "add_watch_path", watch(bad))
                .await
                .is_err(),
            "{bad}"
        );
    }
    let w1 = format!("{group}/w1");
    let all = || m(&[("timerange", Value::from("2020-01-01/"))]);
    let rows = |c: WyrmClient, args: Value| {
        let w1 = w1.clone();
        async move {
            match c.invoke_one(&w1, "get_history", args).await {
                Ok(Some(Value::Array(r))) => Some(r),
                _ => None,
            }
        }
    };
    let first = eventually("rows recorded", 15, || async {
        rows(c.clone(), all()).await.filter(|r| r.len() >= 5)
    })
    .await;
    let Value::Map(row) = &first[0] else {
        panic!("a record")
    };
    assert!(row.contains_key("time") && row.contains_key("value"));
    assert_eq!(row.get("quality"), Some(&Value::from("good")));
    let avg = rows(
        c.clone(),
        m(&[
            ("timerange", Value::from("2020-01-01/")),
            ("interval", Value::from("1d")),
            ("rollup", Value::from("avg")),
        ]),
    )
    .await
    .unwrap();
    assert!(!avg.is_empty() && avg.len() <= 2, "{avg:?}");
    assert!(matches!(&avg[0], Value::Map(r) if matches!(r.get("value"), Some(Value::Float(_)))));
    eventually("database values", 10, || async {
        let n = last_val(&c, &format!("{hist}/rows_written"))
            .await?
            .as_f64()?;
        let size = last_val(&c, &format!("{hist}/database_size"))
            .await?
            .as_f64()?;
        (n >= 5.0 && size > 0.0).then_some(())
    })
    .await;
    // spec 03 through the router: `get <point>/~val?history=`
    let point = format!("wy/{SITE}/downstream/mock/g0/p0");
    let since = wyrm_client::HistoryQuery::since(wyrm_client::TimeUs::parse("2020-01-01").unwrap());
    let h = c.history(&point, &since).await.unwrap();
    assert!(h.len() >= 5 && h.iter().all(|r| r.q.is_some()), "{h:?}");
    assert!(h.windows(2).all(|w| w[0].t <= w[1].t), "time order");
    // the same rows at the watch key (ADR 0020), where a downstream site's
    // point is read
    let at_watch = c.history(&w1, &since).await.unwrap();
    assert!(at_watch.len() >= h.len(), "{at_watch:?}");
    assert_eq!(at_watch[..h.len()], h[..]);
    let counted = c
        .history(
            &point,
            &wyrm_client::HistoryQuery {
                rollup: wyrm_client::Rollup::Count,
                ..since.clone()
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(counted.as_slice(), [r] if r.q.is_none()),
        "{counted:?}"
    );
    assert!(
        c.history(&format!("wy/{SITE}/downstream/mock/g0/p2"), &since)
            .await
            .unwrap()
            .is_empty(),
        "not recorded"
    );
    assert!(
        wyrm_client::HistoryQuery::from_text("yesterday", "", None, None, None).is_err(),
        "bad range"
    );
    // the historian itself refuses a selector that names a parameter twice
    // (review S2), and a `since` in the future
    for params in [
        "history=2020-01-01..&limit=100000&limit=10",
        "history=2020-01-01..&limit=5&x=1",
        "since=2999-01-01",
    ] {
        let replies = c
            .session()
            .get(format!("{point}/~val?{params}"))
            .consolidation(zenoh::query::ConsolidationMode::None)
            .timeout(Duration::from_secs(5))
            .await
            .unwrap();
        // the storage answers the same key with the last value, without a status
        let mut statuses = Vec::new();
        while let Ok(r) = replies.recv_async().await {
            let Ok(sample) = r.result() else { continue };
            let Some(a) = sample.attachment() else {
                continue;
            };
            let att: wyrm_core::Attachment = wyrm_core::codec::from_slice(&a.to_bytes()).unwrap();
            statuses.extend(att.status.map(|s| s.code()));
        }
        assert_eq!(
            statuses,
            [wyrm_core::Status::InvalidParameter.code()],
            "{params}"
        );
    }
    // a watch made with no rows gets both dates once it records, not only
    // after a restart
    eventually("watch dates", 10, || async {
        let start = last_val(&c, &format!("{w1}/start_date")).await;
        let end = last_val(&c, &format!("{w1}/end_date")).await;
        matches!((start, end), (Some(Value::Str(_)), Some(Value::Str(_)))).then_some(())
    })
    .await;

    // A router rebuild (a new external link changes the ACL): the watch
    // records into the same store afterwards.
    let before = first.len();
    c.invoke_one(
        &format!("wy/{SITE}/sys/links"),
        "install",
        m(&[
            ("id", Value::from("ext")),
            ("driver", Value::from("x")),
            ("mode", Value::from("external")),
        ]),
    )
    .await
    .unwrap();
    let grown = eventually("rows after the rebuild", 20, || async {
        let s = env.try_session().await?;
        let c = WyrmClient::new(s)
            .with_tokens(Arc::new(SigningTokens::new(
                ed25519_dalek::SigningKey::from_bytes(&SEED),
                SITE,
            )))
            .with_timeout(Duration::from_secs(3));
        let r = rows(c, all()).await?;
        (r.len() > before + 5).then_some(r.len())
    })
    .await;

    // A restart keeps the rows; Unsubscribe and Purge deletes them.
    env.stop().await;
    let env = Env::start_in(&dir, MOCK).await;
    let c = env.client().await;
    let after = eventually("rows after the restart", 15, || async {
        rows(c.clone(), all()).await.filter(|r| r.len() >= grown)
    })
    .await;
    assert!(after.len() >= grown);
    let r = c
        .invoke_one(&w1, "unsubscribe_purge", Value::Map(Default::default()))
        .await
        .unwrap();
    assert!(
        matches!(&r, Some(Value::Map(d)) if d.get("deleted").and_then(Value::as_f64).unwrap_or(0.0) >= grown as f64),
        "{r:?}"
    );
    assert!(env.ctl.registry().historian.groups["g"].watches.is_empty());
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "history_watch"));
    env.stop().await;
}

/// ADR 0016: a watch lays `attr.history` (the watch key) over the point it
/// records, for an embedded and a process link; the list summary carries
/// `has_history`; Unsubscribe clears it; a router rebuild publishes it again;
/// a loopback put on the overlay key (prod) changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn history_overlays_mark_recorded_points() {
    let env = Env::start(
        "overlays",
        r#"links: {
            mock: { driver: "mock", params: { points: 2, rate_hz: 1, depth: 1, fanout: 1 } },
            pm: { driver: "mock", mode: "process", params: { points: 2, rate_hz: 1, depth: 1, fanout: 1 } },
        },"#,
    )
    .await;
    let c = env.client().await;
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let hist = format!("wy/{SITE}/sys/history");
    c.invoke_one(
        &hist,
        "add_watch_group",
        m(&[
            ("name", Value::from("g")),
            ("logging_type", Value::from("All Data")),
        ]),
    )
    .await
    .unwrap();
    let group = format!("{hist}/g");
    for link in ["mock", "pm"] {
        eventually("the link is up", 20, || async {
            c.meta(&format!("wy/{SITE}/downstream/{link}/g0/p0"))
                .await
                .ok()
        })
        .await;
        c.invoke_one(
            &group,
            "add_watch_path",
            m(&[("path", Value::from(format!("downstream/{link}/g0/p0")))]),
        )
        .await
        .unwrap();
    }
    let history = |key: String| {
        let c = &c;
        async move {
            c.meta(&key)
                .await
                .ok()
                .and_then(|m| m.attr_value("history").cloned())
        }
    };
    for (link, w) in [("mock", "w1"), ("pm", "w2")] {
        let want = Value::Array(vec![Value::from(format!("{group}/{w}"))]);
        eventually("the watch key in the point's meta", 20, || async {
            (history(format!("wy/{SITE}/downstream/{link}/g0/p0"))
                .await
                .as_ref()
                == Some(&want))
            .then_some(())
        })
        .await;
        let kids = c
            .children(&format!("wy/{SITE}/downstream/{link}/g0"))
            .await
            .unwrap();
        let flag = |name: &str| {
            kids.iter()
                .find(|k| k.name == name)
                .and_then(|k| k.meta.has_history)
        };
        assert_eq!((flag("p0"), flag("p1")), (Some(true), None), "{link}");
    }
    // overlays are the broker's service values: no node in sys
    let sys = c.children(&format!("wy/{SITE}/sys")).await.unwrap();
    assert!(
        !sys.iter().any(|k| k.name == "overlays"),
        "overlays listed in sys"
    );

    // a storage value (ADR 0017): recorded, marked and answered like a point
    let storage = format!("wy/{SITE}/storage");
    let number = m(&[
        ("name", Value::from("setpoint")),
        ("type", Value::from("number")),
    ]);
    c.invoke_one(&storage, "add_value", number).await.unwrap();
    c.invoke_one(
        &group,
        "add_watch_path",
        m(&[("path", Value::from("storage/setpoint"))]),
    )
    .await
    .unwrap();
    let sp = format!("{storage}/setpoint");
    let want = Value::Array(vec![Value::from(format!("{group}/w3"))]);
    eventually("the watch key on the storage value", 20, || async {
        (history(sp.clone()).await.as_ref() == Some(&want)).then_some(())
    })
    .await;
    let mut n = 0.0;
    let since = wyrm_client::HistoryQuery::since(wyrm_client::TimeUs::parse("2020-01-01").unwrap());
    eventually("the storage value recorded", 20, || {
        n += 1.0;
        let (c, sp, since) = (&c, sp.clone(), since.clone());
        async move {
            c.set(&sp, n).await.ok()?;
            let rows = c.history(&sp, &since).await.ok()?;
            (!rows.is_empty()).then_some(())
        }
    })
    .await;

    // a loopback client cannot put the broker's attributes (prod)
    let raw = loopback_session(env.port).await;
    let forged = wyrm_core::Sample {
        v: m(&[("g0/p1", m(&[("history", Value::Array(vec!["x".into()]))]))]),
        q: wyrm_core::Quality::Good,
        t: 1,
    };
    let _ = raw
        .put(
            format!("wy/{SITE}/sys/overlays/mock/~val"),
            wyrm_core::codec::to_vec(&forged).unwrap(),
        )
        .await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        history(format!("wy/{SITE}/downstream/mock/g0/p1")).await,
        None
    );
    let _ = raw.close().await;

    // Unsubscribe clears it
    c.invoke_one(&format!("{group}/w2"), "unsubscribe", m(&[]))
        .await
        .unwrap();
    eventually("the process link's overlay cleared", 20, || async {
        history(format!("wy/{SITE}/downstream/pm/g0/p0"))
            .await
            .is_none()
            .then_some(())
    })
    .await;

    // a watch on a link that is not installed: its overlay comes with the
    // watch and is deleted with it
    let mut ghost = c
        .subscribe(&format!("wy/{SITE}/sys/overlays/ghost"))
        .await
        .unwrap();
    c.invoke_one(&hist, "add_watch_group", m(&[("name", Value::from("gh"))]))
        .await
        .unwrap();
    c.invoke_one(
        &format!("{hist}/gh"),
        "add_watch_path",
        m(&[("path", Value::from("downstream/ghost/x"))]),
    )
    .await
    .unwrap();
    macro_rules! next {
        () => {
            tokio::time::timeout(Duration::from_secs(10), ghost.next())
                .await
                .expect("an overlay event")
                .expect("stream open")
        };
    }
    match next!() {
        ValEvent::Sample { sample, .. } => {
            let Value::Map(paths) = sample.v else {
                panic!("not a map: {:?}", sample.v)
            };
            assert!(paths.contains_key("x"), "{paths:?}");
        }
        e => panic!("expected the overlay, got {e:?}"),
    }
    c.invoke_one(&format!("{hist}/gh/w1"), "unsubscribe", m(&[]))
        .await
        .unwrap();
    assert!(
        matches!(next!(), ValEvent::Removed(_)),
        "the overlay of a link that is not installed is deleted"
    );
    drop(ghost);

    // a router rebuild (a new link) publishes it again
    c.invoke_one(
        &format!("wy/{SITE}/sys/links"),
        "install",
        m(&[
            ("id", Value::from("extra")),
            ("driver", Value::from("mock")),
            ("mode", Value::from("embedded")),
            (
                "params",
                m(&[
                    ("points", Value::UInt(1)),
                    ("rate_hz", Value::UInt(1)),
                    ("depth", Value::UInt(1)),
                    ("fanout", Value::UInt(1)),
                ]),
            ),
        ]),
    )
    .await
    .unwrap();
    eventually("the overlay after a rebuild", 30, || async {
        let c = env.client().await;
        let key = format!("wy/{SITE}/downstream/mock/g0/p0");
        let h = c.meta(&key).await.ok()?.attr_value("history").cloned()?;
        (h == Value::Array(vec![Value::from(format!("{group}/w1"))])).then_some(())
    })
    .await;
    env.stop().await;
}

/// A group bigger than `FOLLOWS_PER_SESSION` follows its points on sessions
/// of its own (docs/backlog.md §14): every point still gets its rows, and the
/// group stops, its sessions with it, when it is configured away.
#[tokio::test(flavor = "multi_thread")]
async fn a_big_group_records_every_point_on_sessions_of_its_own() {
    use std::sync::atomic::Ordering;
    let cfg = wyrm_link_mock::MockConfig {
        points: 2 * wyrm_history::FOLLOWS_PER_SESSION + 88,
        rate_hz: 5.0,
        depth: 1,
        fanout: 4,
        writable: false,
    };
    let links = format!(
        r#"links: {{ mock: {{ driver: "mock", params: {{ points: {}, rate_hz: 5, depth: 1, fanout: 4 }} }} }},"#,
        cfg.points
    );
    let env = Env::start("history-big", &links).await;
    let keys: Vec<String> = wyrm_link_mock::point_paths(&cfg)
        .iter()
        .map(|p| format!("wy/{SITE}/downstream/mock/{p}"))
        .collect();
    let h = env.ctl.historian().clone();
    h.configure(vec![wyrm_history::GroupCfg {
        name: "big".into(),
        logging: wyrm_history::Logging::AllData,
        interval_ms: 1000,
        flush_ms: 200,
        watches: keys
            .iter()
            .enumerate()
            .map(|(i, k)| wyrm_history::WatchCfg {
                id: format!("w{i}"),
                key: k.clone(),
                enabled: true,
            })
            .collect(),
    }]);
    eventually("a row of every point", 60, || async {
        let missing = keys.iter().filter(|k| h.last_written(k).is_none()).count();
        (missing == 0).then_some(())
    })
    .await;
    h.configure(Vec::new());
    // the group's last flush (late on a loaded host), then nothing more: five rows a second
    // of every point would show within the second
    eventually("the group writes no more", 20, || async {
        let n = h.counters().rows_written.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_millis(1000)).await;
        (h.counters().rows_written.load(Ordering::Relaxed) == n).then_some(())
    })
    .await;
    env.stop().await;
}
