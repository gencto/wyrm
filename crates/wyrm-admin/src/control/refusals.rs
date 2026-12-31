//! What refuses the definition of a link (ADR 0087, step 12): the status and the exact text by
//! path. A row with two faults says which of them is told.

use super::asks::{as_link, map, zip, Broker, Here};
use super::tests::control_on;
use super::*;
use crate::acl::Peers;
use serde_json::json;
use wyrm_core::status::StatusCode;

/// It has the drivers `modbus` and `agent`. Params with `bad` are not of a driver here, and a
/// component `misfit` runs on none.
struct Drivers;

struct Runs;

impl RunningLink for Runs {
    fn stop(self: Box<Self>) -> BoxFut<'static, ()> {
        Box::pin(async {})
    }
}

impl EmbeddedHost for Drivers {
    fn drivers(&self) -> Vec<&'static str> {
        vec!["agent", "modbus", "driver", "wasm"]
    }
    fn validate(&self, _: &str, params: &Value) -> Result<(), LinkError> {
        match params {
            Value::Map(p) if p.contains_key("bad") => {
                Err(LinkError::invalid_parameter("params.bad: unknown"))
            }
            _ => Ok(()),
        }
    }
    fn components_fit(&self, driver: &str, params: &Value) -> Result<(), LinkError> {
        match params_reach::components_in(driver, params).contains("misfit") {
            true => Err(LinkError::invalid_parameter("misfit does not run here")),
            false => Ok(()),
        }
    }
    fn start(
        &self,
        _: Session,
        _: LinkConfig,
        _: String,
        _: Value,
    ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
        Box::pin(async { Ok(Box::new(Runs) as Box<dyn RunningLink>) })
    }
}

/// The operator `op`, the downstream sites `edge` and `broker`, and a `tls/` listener when `remote`.
fn here(name: &str, remote: bool) -> Here {
    let tweak = |c: &mut ControlConfig| {
        c.operators = vec!["op".into()];
        c.link_endpoint = remote.then(|| "tls/127.0.0.1:1".into());
    };
    let host = Arc::new(Drivers);
    let ctl = control_on(name, false, |_| {}, Vec::new(), Vec::new(), tweak, host);
    ctl.set_peers(PeerConfig {
        peers: Peers {
            downstream: vec!["edge".into(), "broker".into()],
            ..Default::default()
        },
        ..Default::default()
    });
    let (_, rebuilds) = mpsc::unbounded_channel();
    Here { ctl, rebuilds }
}

/// Link `id` on a driver of the build, or on none.
fn link(ctl: &Control, id: &str, driver: &str, params: &Value) {
    let def = LinkDef {
        id: id.into(),
        driver: driver.into(),
        mode: Mode::Embedded,
        params: encode_params(params).unwrap(),
        token_hash: String::new(),
        rev: 1,
        origin: Origin::Runtime,
        created: 1,
        display: None,
        granted: None,
        log_level: None,
        grants: Vec::new(),
        host: None,
    };
    ctl.apply(Op::Install(def)).unwrap();
}

/// The params `more`, each `true` when it has no value of its own; `runs` is the component of a
/// connection.
fn params(more: &[&str]) -> Value {
    let own = more.iter().map(|p| match p.split_once('=') {
        Some(("runs", code)) => {
            let runs = map(&[("component", code.into())]);
            ("connections", map(&[("a", runs)]))
        }
        Some((k, v)) => (k, Value::from(v)),
        None => (*p, Value::Bool(true)),
    });
    map(&own.collect::<Vec<_>>())
}

/// Params that hold a secret.
const SECRET: &str = "password=x";

/// Params of an agent that name what they may not.
const REFS: &str = "agent_key_ref=anthropic_api_key";

impl Broker {
    /// What refuses an action, which changes nothing: its status and its text. The directory of
    /// the broker is `<data>`.
    async fn refuses(&self, path: &str, action: &str, args: Value) -> String {
        let before = self.state();
        let token = Some(self.h.ptok(Perm::Config));
        let r = self.h.invoke(path, action, args, token).await;
        let r = r.first().expect("an answer");
        let said = match (&r.att.err, r.value()) {
            (Some(e), _) => match r.att.status {
                Some(StatusCode::Known(s)) => format!("{s:?}: {e}"),
                other => panic!("{other:?}: {e}"),
            },
            (None, Some(Value::Map(m))) if m.get("success") == Some(&Value::Bool(false)) => {
                match &m["message"] {
                    Value::Str(s) => format!("not done: {s}"),
                    other => panic!("{other:?}"),
                }
            }
            (None, v) => panic!("{path} {action} is done: {v:?}"),
        };
        assert!(self.state() == before, "changed: {said}");
        let data = &self.ctl.cfg.data_dir;
        let resolved = data.canonicalize().unwrap();
        said.replace(&resolved.display().to_string(), "<data>")
            .replace(&data.display().to_string(), "<data>")
    }

    /// `links ▸ install` of link `id` on `driver`, and in `mode`.
    async fn installs(&self, id: &str, on: &str, more: &[&str], accept: bool) -> String {
        let (driver, mode) = on.split_once(' ').unwrap_or((on, ""));
        let mut args = vec![
            ("id", id.into()),
            ("driver", driver.into()),
            ("params", params(more)),
            ("accept", Value::Bool(accept)),
        ];
        if !mode.is_empty() {
            args.push(("mode", mode.into()));
        }
        self.refuses("links", "install", map(&args)).await
    }

    async fn edits(&self, id: &str, more: &[&str]) -> String {
        let args = map(&[("params", params(more))]);
        self.refuses(&format!("links/{id}"), "update", args).await
    }

    /// The backup of link `of`, with the params `more`, as link `id`.
    async fn restores(&self, of: &str, more: &[&str], id: &str, accept: bool) -> String {
        let (old, id_of) = (self.ctl.registry().links[of].clone(), || of.to_owned());
        let (mode, with) = (old.mode, encode_params(&params(more)).unwrap());
        let put = |id, params| self.ctl.apply(Op::Update { id, mode, params }).unwrap();
        put(id_of(), with);
        let Value::Map(mut args) = self.link_backup(of) else {
            panic!("a map")
        };
        put(id_of(), old.params);
        args.insert("id".into(), id.into());
        args.insert("accept".into(), Value::Bool(accept));
        self.refuses("links", "install_backup", Value::Map(args))
            .await
    }

    async fn approves(&self, cn: &str, more: &[&str]) -> String {
        let args = map(&[("driver", "modbus".into()), ("params", params(more))]);
        self.refuses(&format!("quarantine/{cn}"), "approve", args)
            .await
    }

    /// [`quarantine::admit`] of a certificate that nobody put in quarantine.
    async fn admits(&self, cn: &str, more: &[&str]) -> String {
        let (before, driver) = (self.state(), "modbus".to_owned());
        let how = quarantine::Admission {
            driver,
            params: params(more),
            display: None,
            granted: None,
        };
        let op = AuditOp::AutoInstall;
        let said = quarantine::admit(&self.ctl, self.h.ctx(), cn, how, "t", op).await;
        assert!(self.state() == before);
        said.unwrap_err().to_string()
    }
}

/// Every row of `rows` says what it is to say.
fn table(rows: &[(String, &str)]) {
    let other = rows.iter().filter(|(said, is)| said != is);
    let other: Vec<_> = other
        .map(|(said, is)| format!("{said}\n  not {is}"))
        .collect();
    assert!(other.is_empty(), "\n{}", other.join("\n"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_link() {
    let here = here("refuses-new", true);
    let more = json!({ "capabilities": { "net": ["api.example:443"] } });
    here.package(&zip("app", "1.0.0", PackageKind::Wasm, more, ""));
    let more = json!({ "host": { "paths_param": "dirs" } });
    here.package(&zip("files", "1.0.0", PackageKind::Process, more, ""));
    link(&here.ctl, "w", "modbus", &params(&[]));
    link(&here.ctl, "edge", "modbus", &params(&[]));
    let b = here.start().await;
    let data = format!("dirs={}", b.ctl.cfg.data_dir.display());
    table(&[
        (b.installs("n", "pkg:none", &[SECRET], false).await, "InvalidParameter: no package none"),
        (b.installs("a b", "pkg:app process", &[], false).await, "InvalidParameter: package app runs as wasm links"),
        (b.installs("broker", "modbus", &[SECRET], false).await, "InvalidParameter: link id \"broker\" is reserved"),
        (b.installs("edge", "modbus", &[SECRET], false).await, "InvalidParameter: link id \"edge\" is a downstream site (downstream/edge is its broker node)"),
        (b.installs("w", "modbus", &[SECRET], false).await, "InvalidParameter: link w exists"),
        (b.installs("n", "none embedded", &[SECRET], false).await, "InvalidParameter: params.password: looks like a secret; use links/<id>/~act/set_secret"),
        (b.installs("n", "none embedded", &[], false).await, "InvalidParameter: driver none is not compiled in"),
        (b.installs("n", "agent external", &[REFS], false).await, "InvalidParameter: an agent link runs embedded or as a supervised process: its key is trusted by every link"),
        (b.installs("op", "agent", &[REFS], false).await, "InvalidParameter: api_key_ref: not the secret of agent_key_ref (the API key is sent out)"),
        (b.installs("op", "pkg:app", &[], false).await, "InvalidParameter: id is an operator CN"),
        (b.installs("n", "pkg:app", &["bad"], false).await, "InvalidParameter: package app asks for: network api.example:443. Nothing is installed: read it, then install again with Accept Requested Rights"),
        (b.installs("n", "modbus", &["bad"], false).await, "InvalidParameter: params.bad: unknown"),
        (b.installs("n", "wasm", &["runs=misfit"], false).await, "InvalidParameter: misfit does not run here"),
        (
            b.installs("n", "wasm", &["bad", "runs=misfit"], false)
                .await,
            "InvalidParameter: params.bad: unknown",
        ),
        (b.installs("n", "pkg:files", &[&data], true).await, "InvalidParameter: <data>: overlaps <data>, which only the broker reads"),
    ]);
    b.h.stop().await;
}

/// Without a listener for processes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_process() {
    let here = here("refuses-process", false);
    let b = here.start().await;
    table(&[
        (
            b.installs("n", "none process", &[], false).await,
            "InvalidParameter: driver none is not compiled in",
        ),
        (
            b.installs("op", "agent process", &[REFS], false).await,
            "NotSupported: process mode needs a tls/ listener",
        ),
    ]);
    b.h.stop().await;
}

/// The link of a new package.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_link_from_a_file() {
    let here = here("refuses-file", true);
    let b = here.start().await;
    let mut said = Vec::new();
    for id in ["broker", "edge", "op"] {
        let zip = zip("app", "1.0.0", PackageKind::Wasm, json!({}), "");
        // the package is here from the first of them
        let _ = b
            .act("links", "install_zip", as_link(id, zip.clone()))
            .await;
        said.push(b.refuses("links", "install_zip", as_link(id, zip)).await);
    }
    let [broker, edge, op] = <[String; 3]>::try_from(said).unwrap();
    table(&[(broker, "not done: link id \"broker\" is reserved"), (edge, "not done: InvalidParameter: link id \"edge\" is a downstream site (downstream/edge is its broker node)"), (op, "not done: InvalidParameter: id is an operator CN")]);
    b.h.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit() {
    let here = here("refuses-edit", true);
    let more = json!({ "capabilities": { "net": ["api.example:443"] } });
    here.package(&zip("eyes", "1.0.0", PackageKind::Wasm, more, ""));
    let more = json!({ "host": { "paths_param": "dirs" } });
    let files = here.package(&zip("files", "1.0.0", PackageKind::Process, more, ""));
    here.link("f", &files, &params(&[]), Vec::new());
    for (id, driver) in [("w", "modbus"), ("a", "agent"), ("c", "wasm")] {
        link(&here.ctl, id, driver, &params(&[]));
    }
    let b = here.start().await;
    let data = format!("dirs={}", b.ctl.cfg.data_dir.display());
    table(&[
        (b.edits("w", &["bad", SECRET]).await, "InvalidParameter: params.password: looks like a secret; use links/<id>/~act/set_secret"),
        (b.edits("w", &["bad"]).await, "InvalidParameter: params.bad: unknown"),
        (b.edits("a", &[SECRET, REFS]).await, "InvalidParameter: params.password: looks like a secret; use links/<id>/~act/set_secret"),
        (b.edits("a", &["bad", REFS]).await, "InvalidParameter: api_key_ref: not the secret of agent_key_ref (the API key is sent out)"),
        (b.edits("a", &[REFS]).await, "InvalidParameter: api_key_ref: not the secret of agent_key_ref (the API key is sent out)"),
        (b.edits("c", &["bad", "runs=misfit"]).await, "InvalidParameter: params.bad: unknown"),
        (b.edits("c", &["runs=misfit"]).await, "InvalidParameter: misfit does not run here"),
        (b.edits("c", &["bad", "runs=eyes"]).await, "InvalidParameter: params.bad: unknown"),
        (b.edits("f", &[&data]).await, "InvalidParameter: <data>: overlaps <data>, which only the broker reads"),
        (b.edits("f", &[&data, SECRET]).await, "InvalidParameter: params.password: looks like a secret; use links/<id>/~act/set_secret"),
    ]);
    b.h.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_admitted_certificate() {
    let here = here("refuses-admitted", true);
    for cn in ["edge", "n"] {
        let cn = cn.to_owned();
        here.ctl.apply(Op::Quarantine { cn, seen: 0 }).unwrap();
    }
    for id in ["w", "both"] {
        link(&here.ctl, id, "modbus", &params(&[]));
    }
    here.ctl.set_peers(PeerConfig {
        peers: Peers {
            downstream: vec!["edge".into(), "both".into()],
            ..Default::default()
        },
        ..Default::default()
    });
    let b = here.start().await;
    table(&[
        (b.admits("both", &[SECRET]).await, "InvalidParameter: link both exists"),
        (b.admits("w", &[SECRET]).await, "InvalidParameter: link w exists"),
        (b.approves("edge", &[SECRET]).await, "InvalidParameter: \"edge\" is a downstream site (downstream/edge is its broker node)"),
        (b.approves("n", &[SECRET]).await, "InvalidParameter: params.password: looks like a secret; use links/<id>/~act/set_secret"),
    ]);
    b.h.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_backup() {
    let here = here("refuses-backup", true);
    let more = json!({ "host": { "paths_param": "dirs" } });
    let files = here.package(&zip("files", "1.0.0", PackageKind::Process, more, ""));
    here.link("f", &files, &params(&[]), Vec::new());
    let drivers = [("w", "modbus"), ("a", "agent"), ("u", "none")];
    for (id, driver) in drivers {
        link(&here.ctl, id, driver, &params(&[]));
    }
    // a grant that no link may hold
    let mut g = here.ctl.registry().links["w"].clone();
    g.id = "g".into();
    g.grants = vec![crate::registry::LinkGrant::new(
        "dataflows/x".to_owned(),
        Perm::Config,
    )];
    here.ctl.apply(Op::Install(g)).unwrap();
    let b = here.start().await;
    let data = format!("dirs={}", b.ctl.cfg.data_dir.display());
    // over the link, and as a new one
    table(&[
        (b.restores("f", &[&data, SECRET], "f", true).await, "not done: <data>: overlaps <data>, which only the broker reads"),
        (b.restores("f", &[&data, SECRET], "n", true).await, "not done: <data>: overlaps <data>, which only the broker reads"),
        (b.restores("f", &[SECRET], "n", false).await, "not done: the link f of the backup asks for: package files: reading and writing the directories in dirs; reading and writing the directories in dirs. Nothing is installed: read them, then install again with Accept Requested Rights"),
        (b.restores("f", &[&data], "n", false).await, "not done: <data>: overlaps <data>, which only the broker reads"),
        (b.restores("a", &[REFS, SECRET], "a", true).await, "not done: params.password: looks like a secret; use links/<id>/~act/set_secret"),
        (b.restores("a", &[REFS, SECRET], "n", true).await, "not done: params.password: looks like a secret; use links/<id>/~act/set_secret"),
        (b.restores("a", &[REFS, "bad"], "a", true).await, "not done: api_key_ref: not the secret of agent_key_ref (the API key is sent out)"),
        (b.restores("a", &[REFS, "bad"], "n", true).await, "not done: api_key_ref: not the secret of agent_key_ref (the API key is sent out)"),
        (
            b.restores("u", &[SECRET], "u", true).await,
            "not done: params.password: looks like a secret; use links/<id>/~act/set_secret",
        ),
        (b.restores("u", &["bad"], "u", true).await, "not done: driver none is not built into this broker"),
        (b.restores("u", &["bad"], "n", true).await, "not done: driver none is not built into this broker"),
        (b.restores("w", &["bad"], "w", true).await, "not done: params.bad: unknown"),
        (b.restores("w", &["bad"], "op", true).await, "not done: params.bad: unknown"),
        (b.restores("w", &["bad"], "n", true).await, "not done: params.bad: unknown"),
        (b.restores("g", &["bad"], "g", true).await, "not done: params.bad: unknown"),
        (b.restores("g", &[], "g", true).await, "not done: grant: dataflows/x: starts with wy/{site}/downstream, wy/{site}/dataflows or wy/{site}/storage"),
        (b.restores("g", &[], "edge", true).await, "not done: grant: dataflows/x: starts with wy/{site}/downstream, wy/{site}/dataflows or wy/{site}/storage"),
        (b.restores("w", &[], "op", true).await, "not done: link id \"op\" is a downstream site or an operator of this broker"),
        (b.restores("w", &[], "edge", true).await, "not done: link id \"edge\" is a downstream site or an operator of this broker"),
        (b.restores("w", &[], "broker", true).await, "not done: link id \"broker\" is reserved"),
        (b.restores("w", &[], "a", true).await, "not done: link a exists and runs agent (embedded); the backup is of modbus (embedded)"),
    ]);
    b.h.stop().await;
}

#[test]
fn a_link_of_the_file() {
    let said = |id: &str, on: &str, more: &[&str], remote| {
        let (driver, mode) = on.split_once(' ').unwrap();
        let of = |id: &str, driver: &str, mode, params| ConfigLink {
            id: id.into(),
            driver: driver.into(),
            mode,
            params,
        };
        let mode = Mode::from_name(mode).unwrap();
        let first = of("first", "modbus", Mode::Embedded, params(&[]));
        let links = [first, of(id, driver, mode, params(more))];
        let refused = check_config_links(&Drivers, &links, remote);
        refused.expect_err(on).to_string()
    };
    table(&[
        (
            said("n", "modbus process", &["bad", SECRET], false),
            "n: process mode needs a tls/ listener",
        ),
        (
            said("n", "agent external", &[SECRET], true),
            "n: agent links cannot be external",
        ),
        (
            said("n", "modbus embedded", &["bad", SECRET], true),
            "links.n.params.password: looks like a secret; use links/<id>/~act/set_secret",
        ),
        (
            said("n", "none external", &[SECRET], true),
            "links.n.params.password: looks like a secret; use links/<id>/~act/set_secret",
        ),
        (
            said("n", "modbus embedded", &["bad"], true),
            "links.n: InvalidParameter: params.bad: unknown",
        ),
    ]);
}
