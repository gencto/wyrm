//! Links compiled into `wyrmd`: the drivers the admin may start in process
//! and the app components they run.

use super::*;
use wyrm_admin::control::{Reach, Typed};
use wyrm_core::decode::Record;
use wyrm_link_wasm::NoWorld;

pub(super) struct Running<L: Link>(pub(super) LinkHandle<L>);

impl<L: Link> RunningLink for Running<L> {
    fn stop(self: Box<Self>) -> wyrm_admin::control::BoxFut<'static, ()> {
        Box::pin(async move { self.0.stop().await })
    }
}

async fn start_boxed<L: Link>(
    session: Session,
    cfg: LinkConfig,
    params: Value,
) -> Result<Box<dyn RunningLink>, LinkError>
where
    L::Config: FromParams,
{
    let c = L::Config::from_params(&params)?;
    Ok(Box::new(Running(
        wyrm_link_sdk::spawn::<L>(session, cfg, c).await?,
    )))
}

/// What a check of a link's params says: `Err` refuses them, and with them the start of the
/// broker; the lines are nodes that load as `Failed` while the link runs ([`check_links`]).
type Checked = Result<Vec<String>, LinkError>;

/// How a portable app's params are checked before a start: the host's keys (`net`,
/// `store_mb`, …); the app checks its own in `start`.
#[cfg(any(
    feature = "portable-echo",
    feature = "uplink-mqtt",
    feature = "uplink-sparkplug",
    feature = "uplink-thingsboard",
    feature = "uplink-azure",
    feature = "uplink-aws",
    feature = "uplink-homeassistant"
))]
fn portable(params: &Value) -> Checked {
    wyrm_link_portable::PortableConfig::from_params(params).map(|_| Vec::new())
}

/// The drivers compiled into this binary, one row each: the cargo feature that brings it,
/// its name, its link type and the check of its params. A row serves the embedded form and
/// `wyrmd link <driver>`. A build without a row's feature does not know the driver
/// (ADR 0073).
macro_rules! builtin {
    ($( $feature:literal $name:literal => $link:ty, $check:expr; )+) => {
        /// `true` when a row beside `agent` is in this build.
        const CARRIES_LINKS: bool = false
            $( || (cfg!(feature = $feature) && !is_agent($feature)) )+;

        fn builtin_names() -> Vec<&'static str> {
            let names: &[&'static str] = &[ $( #[cfg(feature = $feature)] $name, )+ ];
            names.to_vec()
        }

        fn builtin_check(driver: &str, params: &Value) -> Option<Checked> {
            match driver {
                $( #[cfg(feature = $feature)] $name => Some(($check)(params)), )+
                _ => {
                    // a build without a row has no other use for them
                    let _ = params;
                    None
                }
            }
        }

        async fn builtin_start(
            driver: &str,
            session: Session,
            cfg: LinkConfig,
            params: Value,
        ) -> Option<Result<Box<dyn RunningLink>, LinkError>> {
            match driver {
                $( #[cfg(feature = $feature)]
                   $name => Some(start_boxed::<$link>(session, cfg, params).await), )+
                _ => {
                    // a build without a row has no other use for them
                    drop((session, cfg, params));
                    None
                }
            }
        }

        async fn builtin_run(driver: &str) -> Option<Result<(), Error>> {
            match driver {
                $( #[cfg(feature = $feature)]
                   $name => Some(wyrm_link_sdk::process::run::<$link>().await.map_err(Into::into)), )+
                _ => None,
            }
        }

        /// Each row's name beside the name its link type declares.
        #[cfg(test)]
        pub(super) fn builtin_rows() -> Vec<(&'static str, &'static str)> {
            let rows: &[(&'static str, &'static str)] =
                &[ $( #[cfg(feature = $feature)] ($name, <$link as Link>::NAME), )+ ];
            rows.to_vec()
        }
    };
}

builtin! {
    "mock" "mock" => wyrm_link_mock::Mock,
        |p| wyrm_link_mock::MockConfig::from_params(p).map(|_| Vec::new());
    "mock" "mockdev" => Framework<wyrm_link_mock::df::MockDev>, Framework::<wyrm_link_mock::df::MockDev>::check_tree;
    "modbus" "modbus" => wyrm_link_modbus::Modbus, wyrm_link_modbus::Modbus::check_tree;
    "mqtt" "mqtt" => wyrm_link_mqtt::Mqtt, wyrm_link_mqtt::Mqtt::check_tree;
    "http" "http" => wyrm_link_http::Http, wyrm_link_http::Http::check_tree;
    "snmp" "snmp" => wyrm_link_snmp::Snmp, wyrm_link_snmp::Snmp::check_tree;
    "mikrotik" "mikrotik" => wyrm_link_mikrotik::Mikrotik, wyrm_link_mikrotik::Mikrotik::check_tree;
    "s7" "s7" => wyrm_link_s7::S7, wyrm_link_s7::S7::check_tree;
    "enip" "enip" => wyrm_link_enip::Enip, wyrm_link_enip::Enip::check_tree;
    "lorawan" "lorawan" => wyrm_link_lorawan::Lorawan, wyrm_link_lorawan::Lorawan::check_tree;
    "bacnet" "bacnet" => wyrm_link_bacnet::Bacnet, wyrm_link_bacnet::Bacnet::check_tree;
    "knx" "knx" => wyrm_link_knx::Knx, wyrm_link_knx::Knx::check_tree;
    "dnp3" "dnp3" => wyrm_link_dnp3::Dnp3, wyrm_link_dnp3::Dnp3::check_tree;
    "iec104" "iec104" => wyrm_link_iec104::Iec104, wyrm_link_iec104::Iec104::check_tree;
    "dlms" "dlms" => wyrm_link_dlms::Dlms, wyrm_link_dlms::Dlms::check_tree;
    "mbus" "mbus" => wyrm_link_mbus::Mbus, wyrm_link_mbus::Mbus::check_tree;
    "can" "can" => wyrm_link_can::Can, wyrm_link_can::Can::check_tree;
    "wmbus" "wmbus" => wyrm_link_wmbus::Wmbus, wyrm_link_wmbus::Wmbus::check_tree;
    "opcua" "opcua" => wyrm_link_opcua::Opcua, wyrm_link_opcua::Opcua::check_tree;
    "prometheus" "prometheus" => wyrm_link_prometheus::Prometheus, wyrm_link_prometheus::Prometheus::check_tree;
    "s3" "s3" => wyrm_link_s3::S3,
        |p| wyrm_filestore::store::validate::<wyrm_link_s3::S3Store>(p).map(|_| Vec::new());
    "gdrive" "gdrive" => wyrm_link_gdrive::GDrive,
        |p| wyrm_filestore::store::validate::<wyrm_link_gdrive::GDriveStore>(p).map(|_| Vec::new());
    "webdav" "webdav" => wyrm_link_webdav::WebDav,
        |p| wyrm_filestore::store::validate::<wyrm_link_webdav::WebDavStore>(p).map(|_| Vec::new());
    "localfs" "localfs" => wyrm_link_localfs::LocalFs,
        |p| wyrm_filestore::store::validate::<wyrm_link_localfs::LocalStore>(p).map(|_| Vec::new());
    "agent" "agent" => wyrm_link_agent::Agent,
        |p| wyrm_link_agent::AgentConfig::from_params(p).map(|_| Vec::new());
    // the portable example on the native adapter (ADR 0023); the app validates its own
    // params in `start`
    "portable-echo" "portable-echo" => wyrm_link_portable::Portable<wyrm_example_portable::Echo>,
        portable;
    // the platform links (ADR 0035, 0074): one portable app per platform on `wyrm-uplink`,
    // each told its site, its own key and its allowlist by the native host (`App::PLACE`)
    "uplink-mqtt" "uplink-mqtt" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_mqtt::MqttLink>, portable;
    "uplink-sparkplug" "uplink-sparkplug" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_sparkplug::SparkplugLink>, portable;
    "uplink-thingsboard" "uplink-thingsboard" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_thingsboard::ThingsBoardLink>, portable;
    "uplink-azure" "uplink-azure" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_azure::AzureLink>, portable;
    "uplink-aws" "uplink-aws" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_aws::AwsLink>, portable;
    "uplink-homeassistant" "uplink-homeassistant" =>
        wyrm_link_portable::Portable<wyrm_link_uplink_homeassistant::HomeAssistantLink>, portable;
}

/// This build has links of its own, besides `agent` (a released broker has none, ADR 0083).
pub(super) fn carries_links() -> bool {
    CARRIES_LINKS
}

/// `true` for the feature `agent`, the one driver a released broker has (ADR 0083).
const fn is_agent(feature: &str) -> bool {
    matches!(feature.as_bytes(), b"agent")
}

/// What kind of build this is, as one line of the log at a start. The text of the other kind is
/// not in the binary: the image build looks for it there (`deploy/docker/Dockerfile`), as it
/// cannot run a binary of another processor.
pub(super) const BUILD: &str = if CARRIES_LINKS {
    "wyrmd build: links built in"
} else {
    "wyrmd build: links from packages"
};

/// The drivers of this build (the rows of `builtin!` whose feature is on), embedded or as
/// `wyrmd link <driver>`, and the three that every build has: `wasm`, `app` and `driver`,
/// embedded only, which run the components of `wasm` packages.
#[derive(Default)]
pub struct Drivers {
    /// Where the broker keeps compiled code on disk (ADR 0086).
    pub(crate) code: Arc<crate::code_cache::Code>,
}

impl EmbeddedHost for Drivers {
    fn drivers(&self) -> Vec<&'static str> {
        let mut v = builtin_names();
        v.push(Framework::<Wasm>::NAME);
        v.push(wyrm_link_wasm::App::NAME);
        v.push(DriverLink::NAME);
        v
    }

    fn validate(&self, driver: &str, params: &Value) -> Result<(), LinkError> {
        if let Some(r) = builtin_check(driver, params) {
            return r.map(|_| ());
        }
        match driver {
            "wasm" => Tree::from_params(params).map(|_| ()),
            "app" => <wyrm_link_wasm::App as Link>::Config::from_params(params).map(|_| ()),
            "driver" => DriverConfig::from_params(params).map(|_| ()),
            // a `wasm` package link, through the driver it runs on (as `start` picks it); the
            // admin does not ask for a process package, whose params its own binary parses
            d if d.starts_with("pkg:") => {
                let name = &d["pkg:".len()..];
                match wyrm_link_wasm::read_package_world(name) {
                    Ok(ComponentWorld::App) => <wyrm_link_wasm::App as Link>::Config::from_params(
                        &app_component(name, params.clone())?,
                    )
                    .map(|_| ()),
                    Ok(ComponentWorld::FrameworkDriver) => {
                        DriverConfig::from_params(&app_component(name, params.clone())?).map(|_| ())
                    }
                    Ok(_) => Tree::from_params(params).map(|_| ()),
                    Err(e) => Err(no_world(&e)),
                }
            }
            d => Err(LinkError::invalid_parameter(format!("unknown driver {d}"))),
        }
    }

    fn components_fit(&self, driver: &str, params: &Value) -> Result<(), LinkError> {
        match builtin_names().contains(&driver) {
            true => Ok(()),
            false => components_fit(driver, params, &wyrm_link_wasm::read_package_world),
        }
    }

    fn slow_start(&self, driver: &str) -> bool {
        // every other driver runs a component
        !builtin_names().contains(&driver)
    }

    fn unheld_link(&self, id: &str) -> std::io::Result<()> {
        self.code.close(id)
    }

    fn forget_component(&self, sha: &str) {
        wyrm_link_wasm::forget_component(sha);
        if let Some(c) = self.code.slot.get() {
            c.forget(sha);
        }
    }

    fn reload_package(
        &self,
        name: &str,
    ) -> wyrm_admin::control::BoxFut<'static, Result<Vec<String>, LinkError>> {
        let name = name.to_owned();
        Box::pin(async move {
            match wyrm_link_wasm::read_package_world(&name) {
                Ok(ComponentWorld::App) => {}
                // no swap of code that cannot be read: the links restart and say it
                Err(e @ NoWorld::Unreadable { .. }) => return Err(no_world(&e)),
                Ok(_) | Err(_) => return Ok(Vec::new()),
            }
            // compiles the component: off the async workers
            tokio::task::spawn_blocking(move || wyrm_link_wasm::app::reload_component(&name))
                .await
                .map_err(|e| LinkError::internal(format!("reload: {e}")))?
        })
    }

    fn typed_addresses(&self, name: &str, connections: &Value) -> Typed {
        match wyrm_link_wasm::package_world(name) {
            Some(ComponentWorld::FrameworkDriver) => {
                match wyrm_link_wasm::driver::typed_addresses(name, connections) {
                    Some(all) => Typed::Known(Reach {
                        net: all.net,
                        serial: all.serial,
                    }),
                    None => Typed::Unknown,
                }
            }
            Some(_) => Typed::Nothing,
            None => Typed::Unknown,
        }
    }

    fn marked_params(&self, name: &str, bytes: &[u8]) -> Result<Reach, LinkError> {
        wyrm_link_wasm::driver::marked_params(name, bytes).map(|m| Reach {
            net: m.hosts,
            serial: m.ports,
        })
    }

    fn start(
        &self,
        session: Session,
        cfg: LinkConfig,
        driver: String,
        params: Value,
    ) -> wyrm_admin::control::BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
        Box::pin(async move {
            if builtin_names().contains(&driver.as_str()) {
                return match builtin_start(&driver, session, cfg, params).await {
                    Some(r) => r,
                    None => Err(LinkError::invalid_parameter(format!(
                        "unknown driver {driver}"
                    ))),
                };
            }
            // The world of a package link's own component, read once and off the async workers.
            // A file that is absent, unreadable or no component refuses the start here, with
            // the package, the file and the cause: on no driver would its params mean anything.
            let own = match driver.strip_prefix("pkg:") {
                Some(name) => {
                    let name = name.to_owned();
                    let read = tokio::task::spawn_blocking(move || {
                        let world = wyrm_link_wasm::read_package_world(&name);
                        world.map(|w| (name, w))
                    });
                    let world = read
                        .await
                        .map_err(|e| LinkError::internal(format!("component: {e}")))?;
                    Some(world.map_err(|e| no_world(&e))?)
                }
                None => None,
            };
            // it reads the components: off the async workers, and the start does not wait for it
            let (link, on, of, known) = (
                cfg.link.clone(),
                driver.clone(),
                params.clone(),
                own.clone(),
            );
            tokio::task::spawn_blocking(move || {
                let world = |name: &str| match &known {
                    Some((own, world)) if own == name => Ok(*world),
                    _ => wyrm_link_wasm::read_package_world(name),
                };
                if let Err(e) = components_fit(&on, &of, &world) {
                    tracing::warn!(%link, "{}", e.message);
                }
            });
            match (driver.as_str(), own) {
                // a portable link on a WASM component (ADR 0023)
                ("app", _) => start_boxed::<wyrm_link_wasm::App>(session, cfg, params).await,
                // a driver of the framework in a component (ADR 0086)
                ("driver", _) => start_boxed::<DriverLink>(session, cfg, params).await,
                ("wasm", _) => start_boxed::<Framework<Wasm>>(session, cfg, params).await,
                // a `wasm` package link runs in the broker (ADR 0011, 0012); its component's
                // exports tell an app from a driver of the framework and from a point driver
                (_, Some((name, ComponentWorld::App))) => {
                    let params = app_component(&name, params)?;
                    start_boxed::<wyrm_link_wasm::App>(session, cfg, params).await
                }
                (_, Some((name, ComponentWorld::FrameworkDriver))) => {
                    let params = app_component(&name, params)?;
                    start_boxed::<DriverLink>(session, cfg, params).await
                }
                (_, Some((_, ComponentWorld::Driver | ComponentWorld::Point))) => {
                    start_boxed::<Framework<Wasm>>(session, cfg, params).await
                }
                (d, None) => Err(LinkError::invalid_parameter(format!("unknown driver {d}"))),
            }
        })
    }
}

/// The refusal for a package whose component gives no world: the text of [`NoWorld`], which
/// names the package, the file and the cause and nothing of the link's params.
pub(super) fn no_world(e: &NoWorld) -> LinkError {
    match e {
        // the disk's fault, not the caller's
        NoWorld::Unreadable { .. } => LinkError::internal(e.to_string()),
        _ => LinkError::invalid_parameter(e.to_string()),
    }
}

/// Each component that `params` name for a link on `driver` is one that `driver` runs; `world` says
/// what a component is, or why it cannot say. One that is not here (or is no component) passes:
/// the link says so when it starts. One whose file cannot be read is refused, as nothing was
/// checked.
pub(super) fn components_fit(
    driver: &str,
    params: &Value,
    world: &dyn Fn(&str) -> Result<ComponentWorld, NoWorld>,
) -> Result<(), LinkError> {
    let on = driver.strip_prefix("pkg:");
    // an app and a driver of the framework run one component, with params of their own
    match on.map(world) {
        Some(Ok(ComponentWorld::App | ComponentWorld::FrameworkDriver)) => return Ok(()),
        Some(Err(e @ NoWorld::Unreadable { .. })) => return Err(no_world(&e)),
        _ => {}
    }
    let refuse =
        |at: String, why: String| Err(LinkError::invalid_parameter(format!("params.{at}: {why}")));
    if let (Some(name), Value::Map(p)) = (on, params) {
        if Record::of(p.clone()).any("component").is_some() {
            let why = format!("package {name} runs in a connection: name it there");
            return refuse("component".into(), why);
        }
    }
    for name in wyrm_admin::control::components_in(driver, params) {
        let fits = match world(&name) {
            Err(e @ NoWorld::Unreadable { .. }) => return Err(no_world(&e)),
            Err(_) => true,
            Ok(ComponentWorld::App) => driver == "app",
            Ok(ComponentWorld::FrameworkDriver) => driver == "driver",
            Ok(ComponentWorld::Driver | ComponentWorld::Point) => driver == "wasm" || on.is_some(),
        };
        if !fits {
            let why = format!("{name} does not run on driver {driver}; make a link on pkg:{name}");
            return refuse("component".into(), why);
        }
    }
    Ok(())
}

/// The params of a `pkg:<name>` app link: its component is the package's own (the world was
/// told from `<name>.wasm`); another `component` is refused.
pub(super) fn app_component(name: &str, params: Value) -> Result<Value, LinkError> {
    let mut r = match params {
        Value::Null => Record::default(),
        v => Record::at("params", v)
            .map_err(|_no_map| LinkError::invalid_parameter("params: expected a map"))?,
    };
    let own = Value::Str(name.into());
    // absent and `null` are the package's own; any other value must name it
    if let Some(other) = r.any("component").filter(|c| *c != own) {
        return Err(LinkError::invalid_parameter(format!(
            "params.component: {other:?} is not this link's package {name}"
        )));
    }
    let mut m = r.rest();
    m.insert("component".into(), own);
    // an official app that is told its place by the native host is told it here too
    if wyrm_admin::official::embedded()
        .by_package(name)
        .is_some_and(|(l, _)| l.place)
    {
        m.insert("place".into(), Value::Bool(true));
    }
    Ok(Value::Map(m))
}

/// The `links` section as `wyrmd check` sees it: an `Err` is what a start of the broker
/// refuses too, each line a node, a whole link or an app that would not run while the broker
/// does.
/// Links edited at runtime keep their own tree and are not looked at.
pub(super) fn check_links(cfg: &Config) -> Result<Vec<String>, Error> {
    let links = cfg.config_links();
    let host = Drivers::default();
    // a start gives process links their listener (`Config::listen_for_links`)
    wyrm_admin::control::check_config_links(&host, &links, true)?;
    wyrm_link_wasm::set_component_root(wyrm_admin::control::component_store(&cfg.data_dir));
    let mut wrong = Vec::new();
    for l in links.iter().filter(|l| l.mode != Mode::External) {
        if let Some(r) = builtin_check(&l.driver, &l.params) {
            wrong.extend(r?.into_iter().map(|w| format!("links.{}: {w}", l.id)));
        } else if let Err(e) = host.components_fit(&l.driver, &l.params) {
            wrong.push(format!("links.{}: {}", l.id, e.message));
        }
    }
    wrong.extend(wyrm_admin::control::providers::not_here_yet(
        &host.drivers(),
        &links,
        &cfg.package_apps(),
        &std::env::current_exe()?,
        &cfg.data_dir,
    ));
    Ok(wrong)
}

/// `wyrmd link <driver>`: host one driver of this build as a supervised process.
pub async fn run_link(driver: &str) -> Result<(), Error> {
    if let Some(r) = builtin_run(driver).await {
        return r;
    }
    match driver {
        // the scheduler as a process link (ADR 0022 run modes)
        #[cfg(feature = "scheduler")]
        "scheduler" => Ok(run_app::<wyrm_link_scheduler::Scheduler>().await?),
        // the DQL link as a process link (ADR 0025 run modes)
        #[cfg(feature = "dql")]
        "dql" => Ok(run_app::<wyrm_link_dql::Dql>().await?),
        // the alarm link as a process link (ADR 0034 run modes)
        #[cfg(feature = "alarm")]
        "alarm" => Ok(run_app::<wyrm_link_alarm::Alarm>().await?),
        d => Err(format!("unknown driver {d}").into()),
    }
}

/// One portable app as a supervised process.
#[cfg(any(feature = "scheduler", feature = "dql", feature = "alarm"))]
async fn run_app<A>() -> Result<(), Error>
where
    A: wyrm_link_api::App,
    wyrm_link_portable::Portable<A>: Link,
    <wyrm_link_portable::Portable<A> as Link>::Config: FromParams,
{
    wyrm_link_sdk::process::run::<wyrm_link_portable::Portable<A>>()
        .await
        .map_err(Into::into)
}
