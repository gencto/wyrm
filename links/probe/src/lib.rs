//! The probe link: runs test scenarios against a broker through its user
//! gateway, as a person in the explorer would, and reports every step:
//! actions and their answers, the `list` callbacks they cause (`added`,
//! `changed`, `removed`) with their delays, and values on subscriptions.
//!
//! It logs in as a gateway user (params `gateway`, a loopback URL; `user`;
//! the link secret `password`), so its rights are that user's: only that
//! very user may run it (`run` and `run_builtin` need `config` too), and
//! secret-looking fields of results are hidden in its reports. [`scenario`] describes the steps; [`runner`] runs them.
//! `wyr probe` runs the same scenarios from a terminal.

#![forbid(unsafe_code)]

pub mod runner;
pub mod scenario;

use std::collections::BTreeMap;
use wyrm_core::decode::Record;
use wyrm_core::meta::ActionResult;
use wyrm_core::{NodeMeta, Perm, Quality, TypeCode, Value};
use wyrm_link_sdk::{
    now_us, Args, Caller, FromParams, Link, LinkCtx, LinkError, ReplySink, Result,
};

pub use runner::{run, Report};
pub use scenario::{builtin, Builtin, Scenario, ScenarioError};

/// Name of the link secret with the gateway user's password.
pub const PASSWORD: &str = "password";

/// Longest run of one scenario.
const RUN_TIMEOUT_MS: u32 = 120_000;

pub struct ProbeConfig {
    /// `http://127.0.0.1:<port>` of the broker's gateway.
    pub gateway: String,
    pub user: String,
    /// Site of `{site}` in scenarios; default the link's own.
    pub site: Option<String>,
}

impl FromParams for ProbeConfig {
    /// `{gateway, user, site}`, all optional; any other name is refused (a typo must not
    /// pass silently).
    fn from_params(v: &Value) -> Result<Self> {
        let bad = |e: wyrm_core::decode::DecodeError| LinkError::invalid_parameter(e.to_string());
        let mut r = Record::at("params", v.clone()).map_err(bad)?;
        let cfg = Self {
            gateway: r
                .or("gateway", "http://127.0.0.1:8445".to_owned())
                .map_err(bad)?,
            user: r.or("user", "admin".to_owned()).map_err(bad)?,
            site: r.opt("site").map_err(bad)?,
        };
        match r.rest().into_keys().next() {
            Some(k) => Err(LinkError::invalid_parameter(format!(
                "params.{k}: unknown field"
            ))),
            None => Ok(cfg),
        }
    }
}

const SITE_ABOUT: &str = "{site} in the scenario; default the link's site param, else its own site";

/// `run_builtin`.
#[derive(Args)]
struct RunBuiltin {
    #[param(display = "Scenario", choice)]
    name: Builtin,
    #[param(display = "Site", desc = SITE_ABOUT, nonempty)]
    site: Option<String>,
}

/// `run`.
#[derive(Args)]
struct RunSteps {
    #[param(
        display = "Scenario",
        editor = "textarea",
        desc = "JSON: {\"name\", \"steps\": [...]} (links/probe/src/scenario.rs)",
        nonempty
    )]
    scenario: String,
    #[param(display = "Site", desc = SITE_ABOUT, nonempty)]
    site: Option<String>,
}

pub struct Probe {
    ctx: LinkCtx,
    cfg: ProbeConfig,
    password: Option<String>,
}

wyrm_core::name_enum! {
    /// The values the probe shows of its last run.
    enum Leaf as "value" without codec {
        LastScenario => "last_scenario",
        LastResult => "last_result",
        LastFailed => "last_failed",
        LastMs => "last_ms",
        Runs => "runs",
    }
}

impl Leaf {
    fn ty(self) -> TypeCode {
        match self {
            Leaf::LastScenario | Leaf::LastResult => TypeCode::String,
            Leaf::LastFailed | Leaf::LastMs | Leaf::Runs => TypeCode::Number,
        }
    }
}

impl Probe {
    async fn run_text(&mut self, text: &str, site: Option<&str>) -> Result<Value> {
        let sc = Scenario::parse(text).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let password = self.password.clone().ok_or_else(|| {
            LinkError::invalid_parameter(format!(
                "no gateway password: set the link secret {PASSWORD:?} (sys/links/<id> ▸ Set secret) and restart the link"
            ))
        })?;
        let gw = wyrm_gateway_client::Gateway::login(&self.cfg.gateway, &self.cfg.user, &password)
            .await
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let conn = gw
            .connect()
            .await
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        let site = site
            .map(str::to_owned)
            .or_else(|| self.cfg.site.clone())
            .unwrap_or_else(|| self.ctx.site().to_owned());
        let report = run(&conn, &sc, BTreeMap::from([("site".to_owned(), site)])).await;
        self.publish(&report).await?;
        Ok(report.rows_value())
    }

    async fn publish(&self, r: &Report) -> Result<()> {
        let t = now_us();
        let runs = self
            .ctx
            .last(Leaf::Runs.name())
            .and_then(|s| s.v.to_int::<u64>().ok())
            .map_or(1, |n| n.saturating_add(1));
        let failed = r.count(Some(false)) as u64;
        for leaf in Leaf::ALL.iter().copied() {
            let v = match leaf {
                Leaf::LastScenario => Value::from(r.name.as_str()),
                Leaf::LastResult => Value::from(if r.passed() { "passed" } else { "failed" }),
                Leaf::LastFailed => Value::UInt(failed),
                Leaf::LastMs => Value::UInt(r.ms),
                Leaf::Runs => Value::UInt(runs),
            };
            self.ctx.update(leaf.name(), v, Quality::Good, t).await?;
        }
        Ok(())
    }
}

impl Link for Probe {
    const NAME: &'static str = "probe";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = ProbeConfig;

    async fn start(cfg: ProbeConfig, ctx: LinkCtx) -> Result<Self> {
        for leaf in Leaf::ALL.iter().copied() {
            ctx.declare_node(leaf.name(), NodeMeta::leaf(leaf.ty()))
                .await?;
        }
        ctx.declare_action(
            "",
            "run_builtin",
            RunBuiltin::action()
                .display("Run scenario")
                .result(ActionResult::Type(TypeCode::Array))
                .timeout_ms(RUN_TIMEOUT_MS)
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "",
            "run",
            RunSteps::action()
                .display("Run steps")
                .result(ActionResult::Type(TypeCode::Array))
                .timeout_ms(RUN_TIMEOUT_MS)
                .level(Perm::Config),
        )
        .await?;
        let password = ctx
            .secrets()
            .get(PASSWORD)
            .and_then(|s| s.expose_str().map(str::to_owned));
        Ok(Self { ctx, cfg, password })
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        out: ReplySink,
    ) -> Result<()> {
        // The probe acts as its gateway user: only that user may make it act
        // (no one else borrows that user's rights through it).
        let me = format!("user:{}", self.cfg.user);
        if who.claims.as_ref().map(|c| c.sub.as_str()) != Some(me.as_str()) {
            return Err(LinkError::new(
                wyrm_core::Status::PermissionDenied,
                format!("only {me} runs this probe (it acts as that gateway user)"),
            ));
        }
        let rows = match (path, action) {
            ("", "run_builtin") => {
                let a = RunBuiltin::decode(args)?;
                self.run_text(a.name.text(), a.site.as_deref()).await?
            }
            ("", "run") => {
                let a = RunSteps::decode(args)?;
                self.run_text(&a.scenario, a.site.as_deref()).await?
            }
            _ => return Err(LinkError::not_supported(action.to_owned())),
        };
        out.reply(rows).await
    }
}

#[cfg(test)]
mod form_tests {
    //! The forms as they were written out before the structs declared them.
    use super::*;
    use wyrm_core::meta::{Editor, ParamMeta};
    use wyrm_core::ActionMeta;

    fn site_param() -> ParamMeta {
        ParamMeta::of(TypeCode::String)
            .display("Site")
            .description("{site} in the scenario; default the link's site param, else its own site")
    }

    #[test]
    fn the_structs_declare_the_forms_as_written() {
        let names = [
            "history",
            "storage",
            "tokens",
            "dataflows",
            "scheduler",
            "dql",
            "alarm",
            "modbus",
        ];
        assert_eq!(
            RunBuiltin::action(),
            ActionMeta::new()
                .param(
                    "name",
                    ParamMeta::of(TypeCode::String)
                        .enum_values(names)
                        .required(true)
                        .display("Scenario"),
                )
                .param("site", site_param())
        );
        assert_eq!(
            RunSteps::action(),
            ActionMeta::new()
                .param(
                    "scenario",
                    ParamMeta::of(TypeCode::String)
                        .required(true)
                        .editor(Editor::Textarea)
                        .display("Scenario")
                        .description(
                            "JSON: {\"name\", \"steps\": [...]} (links/probe/src/scenario.rs)",
                        ),
                )
                .param("site", site_param())
        );
    }

    #[test]
    fn params_are_read_by_name() {
        let v = |pairs: &[(&str, Value)]| {
            Value::Map(
                pairs
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let c = ProbeConfig::from_params(&v(&[])).unwrap();
        assert_eq!(c.gateway, "http://127.0.0.1:8445");
        assert_eq!(c.user, "admin");
        assert_eq!(c.site, None);
        let c = ProbeConfig::from_params(&v(&[("site", Value::from("edge"))])).unwrap();
        assert_eq!(c.site.as_deref(), Some("edge"));
        let e = ProbeConfig::from_params(&v(&[("gatway", Value::from("x"))]))
            .err()
            .map(|e| e.to_string());
        assert!(
            e.as_deref()
                .is_some_and(|e| e.contains("params.gatway: unknown field")),
            "{e:?}"
        );
        assert!(ProbeConfig::from_params(&v(&[("user", Value::UInt(1))])).is_err());
        assert!(ProbeConfig::from_params(&Value::Null).is_err());
    }
}
