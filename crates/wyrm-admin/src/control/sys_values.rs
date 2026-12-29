//! The values and actions of `sys`: broker status, rates, options and the
//! metrics gathered from the router and the host.

use super::*;
use wyrm_core::named::Named;

wyrm_core::name_enum! {
    /// The states of `sys/links/<id>/state`, in the order of the node's enum values.
    pub(super) enum LinkState as "link state" without codec {
        Installed => "installed",
        Starting => "starting",
        Connected => "connected",
        Stopping => "stopping",
        Stopped => "stopped",
        Failed => "failed",
    }
}

impl LinkState {
    /// Its place in [`LinkState::NAMES`] (the `Enum` node's value).
    pub(super) fn index(self) -> usize {
        LinkState::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

wyrm_core::name_enum! {
    /// Read-only text values of `wy/<site>/sys` (as the DSA broker's `sys`).
    enum SysInfo as "sys info value" without codec {
        Version => "version",
        ZenohVersion => "zenoh_version",
        StartTime => "start_time",
        Distribution => "distribution",
    }
}

wyrm_core::name_enum! {
    /// Router counters shown as rates.
    enum SysRate as "sys rate value" without codec {
        MessagesIn => "messages_in_per_second",
        MessagesOut => "messages_out_per_second",
        FramesIn => "frames_in_per_second",
        FramesOut => "frames_out_per_second",
        DataIn => "data_in_per_second",
        DataOut => "data_out_per_second",
    }
}

impl SysRate {
    fn unit(self) -> &'static str {
        match self {
            SysRate::MessagesIn | SysRate::MessagesOut => "msg/s",
            SysRate::FramesIn | SysRate::FramesOut => "frame/s",
            SysRate::DataIn | SysRate::DataOut => "B/s",
        }
    }

    /// The router's counter it is the rate of.
    fn counter(self) -> &'static str {
        match self {
            SysRate::MessagesIn => "zenoh_rx_network_message_total",
            SysRate::MessagesOut => "zenoh_tx_network_message_total",
            SysRate::FramesIn => "zenoh_rx_transport_message_total",
            SysRate::FramesOut => "zenoh_tx_transport_message_total",
            SysRate::DataIn => "zenoh_rx_bytes_total",
            SysRate::DataOut => "zenoh_tx_bytes_total",
        }
    }
}

const RATES_NOTE: &str = "Average over the metrics interval of this router's network \
    sessions (TCP, TLS, QUIC); embedded links talk in-process and are not counted.";

wyrm_core::name_enum! {
    /// Broker status values of `sys`, measured every metrics interval. `acl_denied`: messages
    /// the router's access control dropped.
    enum SysStatus as "sys status value" without codec {
        Uptime => "uptime",
        LinksTotal => "links_total",
        LinksConnected => "links_connected",
        Quarantined => "quarantined",
        PackagesTotal => "packages_total",
        Sessions => "sessions",
        UpstreamConnected => "upstream_connected",
        DownstreamConnected => "downstream_connected",
        AclDenied => "acl_denied",
        Cpu => "cpu",
        Memory => "memory",
        DiskFree => "disk_free",
        DataSize => "data_size",
        AuditRecords => "audit_records",
        StandbyConnected => "standby_connected",
        StandbyLag => "standby_lag",
        StandbyForks => "standby_forks",
        BrokerTerm => "broker_term",
        ArbiterLeaseS => "arbiter_lease_s",
    }
}

impl SysStatus {
    fn unit(self) -> Option<&'static str> {
        match self {
            SysStatus::Uptime | SysStatus::ArbiterLeaseS => Some("s"),
            SysStatus::Cpu => Some("%"),
            SysStatus::Memory | SysStatus::DiskFree | SysStatus::DataSize => Some("MiB"),
            SysStatus::LinksTotal
            | SysStatus::LinksConnected
            | SysStatus::Quarantined
            | SysStatus::PackagesTotal
            | SysStatus::Sessions
            | SysStatus::UpstreamConnected
            | SysStatus::DownstreamConnected
            | SysStatus::AclDenied
            | SysStatus::AuditRecords
            | SysStatus::StandbyConnected
            | SysStatus::StandbyLag
            | SysStatus::StandbyForks
            | SysStatus::BrokerTerm => None,
        }
    }

    fn about(self) -> &'static str {
        match self {
            SysStatus::Uptime => "Seconds since the broker process started.",
            SysStatus::LinksTotal => "Installed links.",
            SysStatus::LinksConnected => "Links whose liveliness token is present (they serve their tree).",
            SysStatus::Quarantined => "Unknown certificates waiting in quarantine.",
            SysStatus::PackagesTotal => "Installed link packages.",
            SysStatus::Sessions => {
                "Network sessions of the router: links, peer brokers, the gateway's users go \
         through one in-process session and are not counted."
            }
            SysStatus::UpstreamConnected => "Upstream brokers that are connected.",
            SysStatus::DownstreamConnected => "Downstream brokers that are connected.",
            SysStatus::AclDenied => "Messages the router's access control dropped since the router started.",
            SysStatus::Cpu => "CPU time of the broker process over the metrics interval; 100 = one core.",
            SysStatus::Memory => "Resident memory of the broker process (peak on systems without /proc).",
            SysStatus::DiskFree => "Free space on the file system of data_dir.",
            SysStatus::DataSize => "Size of data_dir, measured every minute.",
            SysStatus::AuditRecords => "Records in the audit journal.",
            SysStatus::StandbyConnected => "1 while a warm standby follows this broker over the peer link (ADR 0036).",
            SysStatus::StandbyLag => "Records of the registry WAL the standby has not received yet.",
            SysStatus::StandbyForks => {
                "Sets of records the standby moved aside after a healed split (both brokers were \
         active) and reported since this broker started; each is an audit record standby_forked."
            }
            SysStatus::BrokerTerm => {
                "Term of this broker of a standby pair: the number of the promotion that made it \
         active (ADR 0036). Links and the other broker of the pair go with the higher term; \
         0 for a broker without a standby."
            }
            SysStatus::ArbiterLeaseS => {
                "Seconds left of the lease the standby.arbiter arbiters granted this broker; 0 without \
         arbiters or when it is not held (it steps down when it runs out and the standby is quiet)."
            }
        }
    }
}

/// The description of an [`Options`] value.
fn option_info(name: OptionName) -> &'static str {
    match name {
        OptionName::AllowAllLinks => {
            "Install every unknown certificate CN signed by this broker's CA as an \
             external link, without quarantine. The link token stays in the broker's \
             data_dir (links/<id>/token) for the operator to copy to the device."
        }
        OptionName::EnableQuarantine => {
            "Record unknown certificate CNs under quarantine for approval; off: ignore them."
        }
    }
}

/// `sys/not_running`: what should run and cannot ([`Control::not_running`]).
pub(super) const NOT_RUNNING: &str = "not_running";

/// `sys/link_isolation`: what this host offers to hold process links to their own files.
const LINK_ISOLATION: &str = "link_isolation";

/// The DSA-style values of `sys`: broker info, traffic rates, options.
pub(super) async fn declare_sys_values(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    for key in SysInfo::ALL {
        let v = match key {
            SysInfo::Version => crate::release::identity().version.clone(),
            SysInfo::ZenohVersion => zenoh::GIT_VERSION.to_owned(),
            SysInfo::StartTime => iso_utc(ctl.started),
            SysInfo::Distribution => format!("rust ({})", if ctl.cfg.dev { "dev" } else { "prod" }),
        };
        ctx.declare_node(key.name(), NodeMeta::leaf(TypeCode::String))
            .await?;
        ctx.update(key.name(), Value::Str(v), Quality::Good, now_us())
            .await?;
    }
    ctx.declare_node(
        NOT_RUNNING,
        NodeMeta::leaf(TypeCode::String).attr(
            "description",
            "Links and apps (scheduler, dql, alarm) that should run and cannot (their package or \
             driver is not here, a process is not started): one a line, with why. Empty: none.",
        ),
    )
    .await?;
    ctx.declare_node(LINK_ISOLATION, isolated::host_node(&ctl.cfg.isolation))
        .await?;
    let level = ctl.cfg.isolation.level().index();
    let level = Value::UInt(level as u64);
    ctx.update(LINK_ISOLATION, level, Quality::Good, now_us())
        .await?;
    for key in SysStatus::ALL {
        let mut m = NodeMeta::number().attr("description", key.about());
        if let Some(unit) = key.unit() {
            m = m.unit(unit);
        }
        ctx.declare_node(key.name(), m).await?;
    }
    for key in SysRate::ALL {
        ctx.declare_node(
            key.name(),
            NodeMeta::number()
                .unit(key.unit())
                .attr("description", RATES_NOTE),
        )
        .await?;
    }
    if let Some(lc) = crate::logs::global() {
        ctx.declare_node(
            "log_level",
            NodeMeta::leaf(TypeCode::Enum)
                .enum_values(LogLevel::NAMES.iter().copied())
                .writable(Writable::Config)
                .attr(
                    "description",
                    "Level of the broker log (zenoh stays at warn below trace); replaces RUST_LOG.",
                ),
        )
        .await?;
        let idx = lc.level().index();
        ctx.update(
            "log_level",
            Value::UInt(idx as u64),
            Quality::Good,
            now_us(),
        )
        .await?;
        ctx.declare_action("", "get_log", log_action(true)).await?;
    }
    let opts = ctl.options();
    for name in OptionName::ALL {
        ctx.declare_node(
            name.name(),
            NodeMeta::leaf(TypeCode::Bool)
                .writable(Writable::Config)
                .attr("description", option_info(*name)),
        )
        .await?;
        let on = opts.get(*name);
        ctx.update(name.name(), Value::Bool(on), Quality::Good, now_us())
            .await?;
    }
    Ok(())
}

/// The DSA-style actions of `sys`: Clear Conns, Get/Update Permissions.
pub(super) async fn declare_sys_actions(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    ctx.declare_action(
        "",
        "clear_conns",
        <()>::action()
            .display("Clear connections")
            .level(Perm::Config),
    )
    .await?;
    ctx.declare_action(
        "",
        "get_permissions",
        <()>::action()
            .display("Get permissions")
            .result(ActionResult::Type(TypeCode::Array))
            .level(Perm::Config),
    )
    .await?;
    if ctl.role_grants().is_some() {
        ctx.declare_action(
            "",
            "update_permissions",
            UpdatePermissions::action()
                .display("Update permissions")
                .level(Perm::Config),
        )
        .await?;
    }
    Ok(())
}

/// A counter of the metrics text as a count: its whole part; none for a negative number or
/// one that is no number.
fn count_of(counter: f64) -> Option<u64> {
    u64::try_from(wyrm_core::value::whole(counter.trunc()).ok()?).ok()
}

/// Sum of the router's access-control drop counters (open metrics text).
pub fn acl_denied(metrics: &str) -> u64 {
    metrics
        .lines()
        .filter(|l| {
            (l.starts_with("zenoh_rx_network_message_dropped_payload_bytes_count{")
                || l.starts_with("zenoh_tx_network_message_dropped_payload_bytes_count{"))
                && l.contains(r#"reason="access-control""#)
        })
        .filter_map(|l| l.rsplit(' ').next()?.parse::<f64>().ok())
        .filter_map(count_of)
        .fold(0, u64::saturating_add)
}

/// Sum of every series of the counter `name` (exact name, all labels).
pub fn counter(metrics: &str, name: &str) -> f64 {
    metrics
        .lines()
        .filter(|l| {
            l.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(['{', ' ']))
        })
        .filter_map(|l| l.rsplit(' ').next()?.parse::<f64>().ok())
        .sum()
}

/// Per-second rates from two readings of a counter `elapsed` seconds apart;
/// `None` after a reset (the counter went down).
pub(super) fn rate(prev: f64, now: f64, elapsed: f64) -> Option<f64> {
    (now >= prev && elapsed > 0.0).then(|| ((now - prev) / elapsed * 10.0).round() / 10.0)
}

async fn fetch_metrics(session: &Session, key: &str) -> Option<String> {
    let replies = session
        .get(key)
        .timeout(Duration::from_secs(2))
        .await
        .ok()?;
    let reply = replies.recv_async().await.ok()?;
    let raw = reply.result().ok()?.payload().to_bytes();
    if raw.starts_with(&[0x1f, 0x8b]) {
        use std::io::Read;
        let mut text = String::new();
        flate2::read::GzDecoder::new(&raw[..])
            .read_to_string(&mut text)
            .ok()?;
        return Some(text);
    }
    Some(String::from_utf8_lossy(&raw).into_owned())
}

/// CPU time (user + system) of this process, in seconds.
fn cpu_seconds() -> Option<f64> {
    #[cfg(unix)]
    {
        use nix::sys::resource::{getrusage, UsageWho};
        let u = getrusage(UsageWho::RUSAGE_SELF).ok()?;
        let s = |t: nix::sys::time::TimeVal| t.tv_sec() as f64 + t.tv_usec() as f64 / 1e6;
        Some(s(u.user_time()) + s(u.system_time()))
    }
    #[cfg(not(unix))]
    None
}

/// Resident memory of this process in MiB: current on Linux, the peak
/// elsewhere (see [`MEMORY_DISPLAY`]).
fn memory_mib() -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        let kb: f64 = s
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))?
            .trim()
            .trim_end_matches("kB")
            .trim()
            .parse()
            .ok()?;
        Some(kb / 1024.0)
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        use nix::sys::resource::{getrusage, UsageWho};
        let max = getrusage(UsageWho::RUSAGE_SELF).ok()?.max_rss() as f64;
        // bytes on macOS, KiB on the BSDs
        Some(if cfg!(target_os = "macos") {
            max / 1048576.0
        } else {
            max / 1024.0
        })
    }
    #[cfg(not(unix))]
    None
}

/// Free space on the file system of `dir`, MiB.
pub(crate) fn disk_free_mib(dir: &std::path::Path) -> Option<f64> {
    #[cfg(unix)]
    {
        let v = nix::sys::statvfs::statvfs(dir).ok()?;
        Some(v.blocks_available() as f64 * v.fragment_size() as f64 / 1048576.0)
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        None
    }
}

/// Bytes of the regular files under `dir` (symlinks not followed).
pub(super) fn dir_bytes(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(t) if t.is_file() => total += e.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {}
            }
        }
    }
    total
}

/// Sites whose broker liveliness token (`wy/<site>/sys/broker`) is present,
/// and the link ids whose token (`wy/<site>/downstream/<id>`) is present.
pub(super) async fn live_tokens(
    session: &Session,
    site: &str,
) -> (HashSet<String>, HashSet<String>) {
    let get = |key: String| async move {
        let mut out = Vec::new();
        if let Ok(r) = session
            .liveliness()
            .get(&key)
            .timeout(Duration::from_secs(2))
            .await
        {
            while let Ok(x) = r.recv_async().await {
                if let Ok(s) = x.result() {
                    out.push(s.key_expr().as_str().to_owned());
                }
            }
        }
        out
    };
    let brokers = get("wy/*/sys/broker".into())
        .await
        .into_iter()
        .filter_map(|k| k.split('/').nth(1).map(str::to_owned))
        .collect();
    let links = get(format!("wy/{site}/downstream/*"))
        .await
        .into_iter()
        .filter_map(|k| k.rsplit('/').next().map(str::to_owned))
        .collect();
    (brokers, links)
}

/// Router metrics into `sys`. Only `@/<zid>/router/metrics` is read: in
/// Zenoh 1.10.1 the admin-space handlers for `subscriber/**`, `queryable/**`
/// and the like reply while holding the routing tables' read lock, and a
/// declaration waiting for the write lock meanwhile deadlocks the router
/// (seen in `two_brokers_isolation`). The `resources_declared` gauge is never
/// updated in 1.10.1 either, so DSA's "Active Subscriptions" is not shown.
pub(super) async fn watch_metrics(ctl: Arc<Control>, ctx: LinkCtx) {
    let session = ctx.client().clone();
    let key = format!("@/{}/router/metrics", session.zid());
    let mut last = 0u64;
    let mut prev: Option<(std::time::Instant, Vec<f64>)> = None;
    let mut cpu_prev: Option<(std::time::Instant, f64)> = None;
    let mut data_size_at: Option<std::time::Instant> = None;
    let mut keys_shown = None;
    let mut tick = tokio::time::interval(ctl.cfg.metrics_interval);
    loop {
        tick.tick().await;
        if ctx.is_closed() {
            return;
        }
        signers::refresh_signing_keys(&ctx, &ctl, &mut keys_shown).await;
        let set = |key: SysStatus, v: f64| {
            let ctx = ctx.clone();
            async move {
                let whole = wyrm_core::value::whole(v)
                    .ok()
                    .and_then(|i| u64::try_from(i).ok());
                let v = match whole {
                    Some(u) => Value::UInt(u),
                    None => Value::Float((v * 10.0).round() / 10.0),
                };
                let _ = ctx.update(key.name(), v, Quality::Good, now_us()).await;
            }
        };
        let reg = ctl.registry();
        let (brokers, live) = live_tokens(&session, &ctl.cfg.site).await;
        let peers = ctl.peers();
        let count = |sites: &[String]| sites.iter().filter(|s| brokers.contains(*s)).count();
        set(
            SysStatus::Uptime,
            now_s().saturating_sub(ctl.started) as f64,
        )
        .await;
        set(SysStatus::LinksTotal, reg.links.len() as f64).await;
        set(
            SysStatus::LinksConnected,
            reg.links.keys().filter(|id| live.contains(*id)).count() as f64,
        )
        .await;
        set(SysStatus::Quarantined, reg.quarantine.len() as f64).await;
        set(SysStatus::PackagesTotal, reg.packages.len() as f64).await;
        set(SysStatus::UpstreamConnected, count(&peers.upstream) as f64).await;
        set(
            SysStatus::DownstreamConnected,
            count(&peers.downstream) as f64,
        )
        .await;
        let standby = ctl
            .standby_seen()
            .filter(|s| s.at.elapsed() < replication::SEEN_FOR);
        set(
            SysStatus::StandbyConnected,
            if standby.is_some() { 1.0 } else { 0.0 },
        )
        .await;
        set(SysStatus::StandbyLag, standby.map_or(0.0, |s| s.lag as f64)).await;
        set(SysStatus::StandbyForks, ctl.standby_forks() as f64).await;
        set(SysStatus::ArbiterLeaseS, ctl.arbiter_lease_s()).await;
        set(SysStatus::BrokerTerm, ctl.broker_term() as f64).await;
        set(SysStatus::AuditRecords, ctl.audit.lsn() as f64).await;
        let now = std::time::Instant::now();
        if let Some(c) = cpu_seconds() {
            if let Some((then, before)) = cpu_prev {
                let wall = now.duration_since(then).as_secs_f64();
                if wall > 0.0 {
                    set(SysStatus::Cpu, ((c - before) / wall * 100.0).max(0.0)).await;
                }
            }
            cpu_prev = Some((now, c));
        }
        if let Some(m) = memory_mib() {
            set(SysStatus::Memory, m).await;
        }
        if let Some(f) = disk_free_mib(&ctl.cfg.data_dir) {
            set(SysStatus::DiskFree, f.floor()).await;
        }
        if data_size_at.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(60)) {
            data_size_at = Some(now);
            let dir = ctl.cfg.data_dir.clone();
            if let Ok(b) = tokio::task::spawn_blocking(move || dir_bytes(&dir)).await {
                set(
                    SysStatus::DataSize,
                    (b as f64 / 1048576.0 * 10.0).round() / 10.0,
                )
                .await;
            }
        }
        let Some(text) = fetch_metrics(&session, &key).await else {
            continue;
        };
        set(
            SysStatus::Sessions,
            counter(&text, "zenoh_transports_opened"),
        )
        .await;
        let counters: Vec<f64> = SysRate::ALL
            .iter()
            .map(|r| counter(&text, r.counter()))
            .collect();
        if let Some((then, old)) = &prev {
            let secs = now.duration_since(*then).as_secs_f64();
            for (key, (o, c)) in SysRate::ALL.iter().zip(old.iter().zip(&counters)) {
                if let Some(r) = rate(*o, *c, secs) {
                    let _ = ctx
                        .update(key.name(), Value::Float(r), Quality::Good, now_us())
                        .await;
                }
            }
        }
        prev = Some((now, counters));
        let total = acl_denied(&text);
        let _ = ctx
            .update(
                SysStatus::AclDenied.name(),
                Value::UInt(total),
                Quality::Good,
                now_us(),
            )
            .await;
        if total > last {
            ctl.record(
                "system",
                AuditOp::AclDenied,
                "router",
                Status::PermissionDenied,
                &format!("+{}", total - last),
            );
            last = total;
        }
    }
}
