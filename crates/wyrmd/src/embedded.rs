//! Links compiled into `wyrmd`: the drivers the admin may start in process
//! and the app components they run.

use super::*;

struct Running<L: Link>(LinkHandle<L>);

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

/// `mock`, `mockdev`, `modbus`, `mqtt`, `agent` and `portable-echo` (the portable example app,
/// ADR 0023), embedded or as `wyrmd link <driver>`; `wasm` and `app` embedded.
/// `http` (`links/http`), embedded or as `wyrmd link http`.
/// `snmp` (SNMP v2c/v3), embedded or as `wyrmd link snmp`.
/// `s7` embedded or as `wyrmd link s7`.
/// `bacnet` (BACnet/IP client, `links/bacnet`) embedded or as `wyrmd link bacnet`.
/// `knx` (KNXnet/IP client, `links/knx`) embedded or as `wyrmd link knx`.
/// `dnp3`, `dlms` and `mbus` (metering and SCADA, ADR 0059) embedded or as
/// `wyrmd link <driver>`.
/// `can` (SocketCAN / cannelloni, DBC, J1939, ADR 0063) embedded or as `wyrmd link can`.
/// `wmbus` (wireless M-Bus receiver, ADR 0071) embedded or as `wyrmd link wmbus`.
/// `opcua` (OPC UA client, `links/opcua`) embedded or as a process.
/// `prometheus` (scrape connector), embedded or as `wyrmd link prometheus`.
/// `s3`, `gdrive`, `webdav` and `localfs` (file stores, `wyrm-filestore`), embedded or as
/// processes.
pub struct Drivers;

impl EmbeddedHost for Drivers {
    fn drivers(&self) -> Vec<&'static str> {
        vec![
            Mock::NAME,
            Framework::<MockDev>::NAME,
            Modbus::NAME,
            Mqtt::NAME,
            Http::NAME,
            Snmp::NAME,
            Mikrotik::NAME,
            S7::NAME,
            wyrm_link_enip::Enip::NAME,
            wyrm_link_lorawan::Lorawan::NAME,
            wyrm_link_bacnet::Bacnet::NAME,
            wyrm_link_knx::Knx::NAME,
            wyrm_link_dnp3::Dnp3::NAME,
            wyrm_link_iec104::Iec104::NAME,
            wyrm_link_dlms::Dlms::NAME,
            wyrm_link_mbus::Mbus::NAME,
            wyrm_link_can::Can::NAME,
            wyrm_link_wmbus::Wmbus::NAME,
            wyrm_link_opcua::Opcua::NAME,
            Prometheus::NAME,
            S3::NAME,
            GDrive::NAME,
            WebDav::NAME,
            LocalFs::NAME,
            Agent::NAME,
            Framework::<Wasm>::NAME,
            wyrm_link_wasm::App::NAME,
            Portable::<Echo>::NAME,
        ]
    }

    fn validate(&self, driver: &str, params: &Value) -> Result<(), LinkError> {
        match driver {
            "mock" => MockConfig::from_params(params).map(|_| ()),
            // Framework drivers keep invalid nodes as `Failed`; only the
            // tree shape is checked up front.
            "mockdev" | "modbus" | "mqtt" | "wasm" => Tree::from_params(params).map(|_| ()),
            "http" => Tree::from_params(params).map(|_| ()),
            "snmp" => Tree::from_params(params).map(|_| ()),
            "mikrotik" => Tree::from_params(params).map(|_| ()),
            "s7" => Tree::from_params(params).map(|_| ()),
            "enip" => Tree::from_params(params).map(|_| ()),
            "lorawan" => Tree::from_params(params).map(|_| ()),
            "bacnet" => Tree::from_params(params).map(|_| ()),
            "knx" => Tree::from_params(params).map(|_| ()),
            "dnp3" | "iec104" | "dlms" | "mbus" | "can" | "wmbus" => {
                Tree::from_params(params).map(|_| ())
            }
            "opcua" => Tree::from_params(params).map(|_| ()),
            "prometheus" => Tree::from_params(params).map(|_| ()),
            "s3" => wyrm_filestore::store::validate::<wyrm_link_s3::S3Store>(params),
            "gdrive" => wyrm_filestore::store::validate::<wyrm_link_gdrive::GDriveStore>(params),
            "webdav" => wyrm_filestore::store::validate::<wyrm_link_webdav::WebDavStore>(params),
            "localfs" => wyrm_filestore::store::validate::<wyrm_link_localfs::LocalStore>(params),
            "agent" => AgentConfig::from_params(params).map(|_| ()),
            "app" => <wyrm_link_wasm::App as Link>::Config::from_params(params).map(|_| ()),
            // the app validates its own params in `start`
            "portable-echo" => PortableConfig::from_params(params).map(|_| ()),
            // a `wasm` package link, through the driver it runs on (as `start` picks it); the
            // admin does not ask for a process package, whose params its own binary parses
            d if d.starts_with("pkg:") => {
                let name = &d["pkg:".len()..];
                match wyrm_link_wasm::package_world(name) {
                    Some(ComponentWorld::App) => {
                        <wyrm_link_wasm::App as Link>::Config::from_params(&app_component(
                            name,
                            params.clone(),
                        )?)
                        .map(|_| ())
                    }
                    Some(_) => Tree::from_params(params).map(|_| ()),
                    None => Err(LinkError::invalid_parameter(format!(
                        "package {name}: no WASM component here"
                    ))),
                }
            }
            d => Err(LinkError::invalid_parameter(format!("unknown driver {d}"))),
        }
    }

    fn reload_package(
        &self,
        name: &str,
    ) -> wyrm_admin::control::BoxFut<'static, Result<Vec<String>, LinkError>> {
        let name = name.to_owned();
        Box::pin(async move {
            if wyrm_link_wasm::package_world(&name) != Some(ComponentWorld::App) {
                return Ok(Vec::new());
            }
            // compiles the component: off the async workers
            tokio::task::spawn_blocking(move || wyrm_link_wasm::app::reload_component(&name))
                .await
                .map_err(|e| LinkError::internal(format!("reload: {e}")))?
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
            match driver.as_str() {
                "mock" => start_boxed::<Mock>(session, cfg, params).await,
                "mockdev" => start_boxed::<Framework<MockDev>>(session, cfg, params).await,
                "modbus" => start_boxed::<Modbus>(session, cfg, params).await,
                "mqtt" => start_boxed::<Mqtt>(session, cfg, params).await,
                "http" => start_boxed::<Http>(session, cfg, params).await,
                "snmp" => start_boxed::<Snmp>(session, cfg, params).await,
                "mikrotik" => start_boxed::<Mikrotik>(session, cfg, params).await,
                "s7" => start_boxed::<S7>(session, cfg, params).await,
                "enip" => start_boxed::<wyrm_link_enip::Enip>(session, cfg, params).await,
                "lorawan" => start_boxed::<wyrm_link_lorawan::Lorawan>(session, cfg, params).await,
                "bacnet" => start_boxed::<wyrm_link_bacnet::Bacnet>(session, cfg, params).await,
                "knx" => start_boxed::<wyrm_link_knx::Knx>(session, cfg, params).await,
                "dnp3" => start_boxed::<wyrm_link_dnp3::Dnp3>(session, cfg, params).await,
                "iec104" => start_boxed::<wyrm_link_iec104::Iec104>(session, cfg, params).await,
                "dlms" => start_boxed::<wyrm_link_dlms::Dlms>(session, cfg, params).await,
                "mbus" => start_boxed::<wyrm_link_mbus::Mbus>(session, cfg, params).await,
                "can" => start_boxed::<wyrm_link_can::Can>(session, cfg, params).await,
                "wmbus" => start_boxed::<wyrm_link_wmbus::Wmbus>(session, cfg, params).await,
                "opcua" => start_boxed::<wyrm_link_opcua::Opcua>(session, cfg, params).await,
                "prometheus" => start_boxed::<Prometheus>(session, cfg, params).await,
                "s3" => start_boxed::<S3>(session, cfg, params).await,
                "gdrive" => start_boxed::<GDrive>(session, cfg, params).await,
                "webdav" => start_boxed::<WebDav>(session, cfg, params).await,
                "localfs" => start_boxed::<LocalFs>(session, cfg, params).await,
                "agent" => start_boxed::<Agent>(session, cfg, params).await,
                // a portable link on a WASM component (ADR 0023)
                "app" => start_boxed::<wyrm_link_wasm::App>(session, cfg, params).await,
                // the portable example on the native adapter (ADR 0023)
                "portable-echo" => start_boxed::<Portable<Echo>>(session, cfg, params).await,
                // a `wasm` package link runs in the broker (ADR 0011, 0012); its component's
                // exports tell an app from a point driver
                d if d
                    .strip_prefix("pkg:")
                    .and_then(wyrm_link_wasm::package_world)
                    == Some(ComponentWorld::App) =>
                {
                    let params = app_component(&d["pkg:".len()..], params)?;
                    start_boxed::<wyrm_link_wasm::App>(session, cfg, params).await
                }
                d if d == "wasm" || d.starts_with("pkg:") => {
                    start_boxed::<Framework<Wasm>>(session, cfg, params).await
                }
                d => Err(LinkError::invalid_parameter(format!("unknown driver {d}"))),
            }
        })
    }
}

/// The params of a `pkg:<name>` app link: its component is the package's own (the world was
/// told from `<name>.wasm`); another `component` is refused.
pub(super) fn app_component(name: &str, params: Value) -> Result<Value, LinkError> {
    let mut m = match params {
        Value::Map(m) => m,
        Value::Null => Default::default(),
        _ => return Err(LinkError::invalid_parameter("params: expected a map")),
    };
    match m.get("component") {
        None | Some(Value::Null) => {
            m.insert("component".into(), Value::Str(name.into()));
        }
        Some(Value::Str(c)) if c == name => {}
        Some(other) => {
            return Err(LinkError::invalid_parameter(format!(
                "params.component: {other:?} is not this link's package {name}"
            )))
        }
    }
    Ok(Value::Map(m))
}

/// `wyrmd link <driver>`: host one driver as a supervised process.
pub async fn run_link(driver: &str) -> Result<(), Error> {
    match driver {
        "mock" => wyrm_link_sdk::process::run::<Mock>().await?,
        "mockdev" => wyrm_link_sdk::process::run::<Framework<MockDev>>().await?,
        "modbus" => wyrm_link_sdk::process::run::<Modbus>().await?,
        "mqtt" => wyrm_link_sdk::process::run::<Mqtt>().await?,
        "http" => wyrm_link_sdk::process::run::<Http>().await?,
        "snmp" => wyrm_link_sdk::process::run::<Snmp>().await?,
        "mikrotik" => wyrm_link_sdk::process::run::<Mikrotik>().await?,
        "s7" => wyrm_link_sdk::process::run::<S7>().await?,
        "enip" => wyrm_link_sdk::process::run::<wyrm_link_enip::Enip>().await?,
        "lorawan" => wyrm_link_sdk::process::run::<wyrm_link_lorawan::Lorawan>().await?,
        "bacnet" => wyrm_link_sdk::process::run::<wyrm_link_bacnet::Bacnet>().await?,
        "knx" => wyrm_link_sdk::process::run::<wyrm_link_knx::Knx>().await?,
        "dnp3" => wyrm_link_sdk::process::run::<wyrm_link_dnp3::Dnp3>().await?,
        "iec104" => wyrm_link_sdk::process::run::<wyrm_link_iec104::Iec104>().await?,
        "dlms" => wyrm_link_sdk::process::run::<wyrm_link_dlms::Dlms>().await?,
        "mbus" => wyrm_link_sdk::process::run::<wyrm_link_mbus::Mbus>().await?,
        "can" => wyrm_link_sdk::process::run::<wyrm_link_can::Can>().await?,
        "wmbus" => wyrm_link_sdk::process::run::<wyrm_link_wmbus::Wmbus>().await?,
        "opcua" => wyrm_link_sdk::process::run::<wyrm_link_opcua::Opcua>().await?,
        "prometheus" => wyrm_link_sdk::process::run::<Prometheus>().await?,
        "s3" => wyrm_link_sdk::process::run::<S3>().await?,
        "gdrive" => wyrm_link_sdk::process::run::<GDrive>().await?,
        "webdav" => wyrm_link_sdk::process::run::<WebDav>().await?,
        "localfs" => wyrm_link_sdk::process::run::<LocalFs>().await?,
        "agent" => wyrm_link_sdk::process::run::<Agent>().await?,
        "portable-echo" => wyrm_link_sdk::process::run::<Portable<Echo>>().await?,
        // the scheduler as a process link (ADR 0022 run modes)
        "scheduler" => wyrm_link_sdk::process::run::<Portable<Scheduler>>().await?,
        // the DQL link as a process link (ADR 0025 run modes)
        "dql" => wyrm_link_sdk::process::run::<Portable<Dql>>().await?,
        // the alarm link as a process link (ADR 0034 run modes)
        "alarm" => wyrm_link_sdk::process::run::<Portable<Alarm>>().await?,
        // the uplink as a process link (ADR 0035)
        "uplink" => wyrm_link_sdk::process::run::<Portable<Uplink>>().await?,
        d => return Err(format!("unknown driver {d}").into()),
    }
    Ok(())
}
