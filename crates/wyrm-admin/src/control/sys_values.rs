//! The values and actions of `sys`: broker status, rates, options and the
//! metrics gathered from the router and the host.

use super::*;

pub(super) const STATES: [&str; 6] = [
    "installed",
    "starting",
    "connected",
    "stopping",
    "stopped",
    "failed",
];

/// Read-only text values of `wy/<site>/sys` (as the DSA broker's `sys`):
/// key, display name.
const SYS_INFO: [&str; 4] = ["version", "zenoh_version", "start_time", "distribution"];

/// Router counters shown as rates: key, display name, unit, counter.
const SYS_RATES: [(&str, &str, &str); 6] = [
    (
        "messages_in_per_second",
        "msg/s",
        "zenoh_rx_network_message_total",
    ),
    (
        "messages_out_per_second",
        "msg/s",
        "zenoh_tx_network_message_total",
    ),
    (
        "frames_in_per_second",
        "frame/s",
        "zenoh_rx_transport_message_total",
    ),
    (
        "frames_out_per_second",
        "frame/s",
        "zenoh_tx_transport_message_total",
    ),
    ("data_in_per_second", "B/s", "zenoh_rx_bytes_total"),
    ("data_out_per_second", "B/s", "zenoh_tx_bytes_total"),
];

const RATES_NOTE: &str = "Average over the metrics interval of this router's network \
    sessions (TCP, TLS, QUIC); embedded links talk in-process and are not counted.";

/// Messages the router's access control dropped (`sys/acl_denied`).
const ACL_DENIED: &str = "acl_denied";

/// Broker status values of `sys`, measured every metrics interval: key,
/// display name, unit, description.
const SYS_STATUS: [(&str, &str, &str); 19] = [
    ("uptime", "s", "Seconds since the broker process started."),
    ("links_total", "", "Installed links."),
    (
        "links_connected",
        "",
        "Links whose liveliness token is present (they serve their tree).",
    ),
    (
        "quarantined",
        "",
        "Unknown certificates waiting in quarantine.",
    ),
    ("packages_total", "", "Installed link packages."),
    (
        "sessions",
        "",
        "Network sessions of the router: links, peer brokers, the gateway's users go \
         through one in-process session and are not counted.",
    ),
    (
        "upstream_connected",
        "",
        "Upstream brokers that are connected.",
    ),
    (
        "downstream_connected",
        "",
        "Downstream brokers that are connected.",
    ),
    (
        ACL_DENIED,
        "",
        "Messages the router's access control dropped since the router started.",
    ),
    (
        "cpu",
        "%",
        "CPU time of the broker process over the metrics interval; 100 = one core.",
    ),
    (
        "memory",
        "MiB",
        "Resident memory of the broker process (peak on systems without /proc).",
    ),
    (
        "disk_free",
        "MiB",
        "Free space on the file system of data_dir.",
    ),
    (
        "data_size",
        "MiB",
        "Size of data_dir, measured every minute.",
    ),
    ("audit_records", "", "Records in the audit journal."),
    (
        "standby_connected",
        "",
        "1 while a warm standby follows this broker over the peer link (ADR 0036).",
    ),
    (
        "standby_lag",
        "",
        "Records of the registry WAL the standby has not received yet.",
    ),
    (
        "standby_forks",
        "",
        "Sets of records the standby moved aside after a healed split (both brokers were \
         active) and reported since this broker started; each is an audit record standby_forked.",
    ),
    (
        "broker_term",
        "",
        "Term of this broker of a standby pair: the number of the promotion that made it \
         active (ADR 0036). Links and the other broker of the pair go with the higher term; \
         0 for a broker without a standby.",
    ),
    (
        "arbiter_lease_s",
        "s",
        "Seconds left of the lease the standby.arbiter arbiters granted this broker; 0 without \
         arbiters or when it is not held (it steps down when it runs out and the standby is quiet).",
    ),
];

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

/// The DSA-style values of `sys`: broker info, traffic rates, options.
pub(super) async fn declare_sys_values(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    let info = [
        crate::release::identity().version.clone(),
        zenoh::GIT_VERSION.to_owned(),
        iso_utc(ctl.started),
        format!("rust ({})", if ctl.cfg.dev { "dev" } else { "prod" }),
    ];
    for (key, v) in SYS_INFO.iter().zip(info) {
        ctx.declare_node(key, NodeMeta::leaf(TypeCode::String))
            .await?;
        ctx.update(key, Value::Str(v), Quality::Good, now_us())
            .await?;
    }
    for (key, unit, about) in SYS_STATUS {
        let mut m = NodeMeta::number().attr("description", about);
        if !unit.is_empty() {
            m = m.unit(unit);
        }
        ctx.declare_node(key, m).await?;
    }
    for (key, unit, _) in SYS_RATES {
        ctx.declare_node(
            key,
            NodeMeta::number()
                .unit(unit)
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
        .sum::<f64>() as u64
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
        let set = |key: &'static str, v: f64| {
            let ctx = ctx.clone();
            async move {
                let v = if v.fract() == 0.0 && v >= 0.0 {
                    Value::UInt(v as u64)
                } else {
                    Value::Float((v * 10.0).round() / 10.0)
                };
                let _ = ctx.update(key, v, Quality::Good, now_us()).await;
            }
        };
        let reg = ctl.registry();
        let (brokers, live) = live_tokens(&session, &ctl.cfg.site).await;
        let peers = ctl.peers();
        let count = |sites: &[String]| sites.iter().filter(|s| brokers.contains(*s)).count();
        set("uptime", now_s().saturating_sub(ctl.started) as f64).await;
        set("links_total", reg.links.len() as f64).await;
        set(
            "links_connected",
            reg.links.keys().filter(|id| live.contains(*id)).count() as f64,
        )
        .await;
        set("quarantined", reg.quarantine.len() as f64).await;
        set("packages_total", reg.packages.len() as f64).await;
        set("upstream_connected", count(&peers.upstream) as f64).await;
        set("downstream_connected", count(&peers.downstream) as f64).await;
        let standby = ctl
            .standby_seen()
            .filter(|s| s.at.elapsed() < replication::SEEN_FOR);
        set(
            "standby_connected",
            if standby.is_some() { 1.0 } else { 0.0 },
        )
        .await;
        set("standby_lag", standby.map_or(0.0, |s| s.lag as f64)).await;
        set("standby_forks", ctl.standby_forks() as f64).await;
        set("arbiter_lease_s", ctl.arbiter_lease_s()).await;
        set("broker_term", ctl.broker_term() as f64).await;
        set("audit_records", ctl.audit.lsn() as f64).await;
        let now = std::time::Instant::now();
        if let Some(c) = cpu_seconds() {
            if let Some((then, before)) = cpu_prev {
                let wall = now.duration_since(then).as_secs_f64();
                if wall > 0.0 {
                    set("cpu", ((c - before) / wall * 100.0).max(0.0)).await;
                }
            }
            cpu_prev = Some((now, c));
        }
        if let Some(m) = memory_mib() {
            set("memory", m).await;
        }
        if let Some(f) = disk_free_mib(&ctl.cfg.data_dir) {
            set("disk_free", f.floor()).await;
        }
        if data_size_at.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(60)) {
            data_size_at = Some(now);
            let dir = ctl.cfg.data_dir.clone();
            if let Ok(b) = tokio::task::spawn_blocking(move || dir_bytes(&dir)).await {
                set("data_size", (b as f64 / 1048576.0 * 10.0).round() / 10.0).await;
            }
        }
        let Some(text) = fetch_metrics(&session, &key).await else {
            continue;
        };
        set("sessions", counter(&text, "zenoh_transports_opened")).await;
        let counters: Vec<f64> = SYS_RATES
            .iter()
            .map(|(_, _, name)| counter(&text, name))
            .collect();
        if let Some((then, old)) = &prev {
            let secs = now.duration_since(*then).as_secs_f64();
            for ((path, ..), (o, c)) in SYS_RATES.iter().zip(old.iter().zip(&counters)) {
                if let Some(r) = rate(*o, *c, secs) {
                    let _ = ctx
                        .update(path, Value::Float(r), Quality::Good, now_us())
                        .await;
                }
            }
        }
        prev = Some((now, counters));
        let total = acl_denied(&text);
        let _ = ctx
            .update(ACL_DENIED, Value::UInt(total), Quality::Good, now_us())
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
