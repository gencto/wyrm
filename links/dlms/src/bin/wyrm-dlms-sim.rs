//! DLMS/COSEM meter simulator for demos: a meter with a clock, registers
//! with scalers and units, a disconnect control and a load profile, over
//! the IEC 62056-47 wrapper or HDLC on TCP. The voltage moves once per
//! second between 225.0 and 235.0 V and the energy counter grows. With
//! `--push-every` it sends a data notification of its push setup on every
//! connection that often; with `--dial … --push-only` it is a meter that
//! only pushes: it dials, pushes and hangs up each time.

use clap::Parser;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::Duration;
use wyrm_link_dlms::axdr::Data;
use wyrm_link_dlms::obis::Obis;
use wyrm_link_dlms::session::Framing;
use wyrm_link_dlms::sim::{self, Meter};

#[derive(Parser, Debug)]
#[command(version, about = "DLMS/COSEM meter simulator")]
struct Args {
    /// TCP address to listen on.
    #[arg(long, default_value = "127.0.0.1:4059")]
    listen: String,
    /// Dial this listener of the link instead (a meter with a modem).
    #[arg(long)]
    dial: Option<SocketAddr>,
    /// Use HDLC instead of the wrapper.
    #[arg(long)]
    hdlc: bool,
    /// LLS password (none: any association is taken).
    #[arg(long)]
    password: Option<String>,
    /// HLS GMAC (security suite 0) with the keys of the environment:
    /// `DLMS_SIM_EK` and `DLMS_SIM_AK`, 32 hex digits each.
    #[arg(long)]
    hls: bool,
    /// With --hls: discard a release (RLRQ) of a ciphered association
    /// that does not carry the ciphered InitiateRequest.
    #[arg(long)]
    strict_release: bool,
    /// Send a data notification every this many seconds (0: none).
    #[arg(long, default_value_t = 0)]
    push_every: u64,
    /// With --dial and --push-every: dial, push and hang up each time.
    #[arg(long)]
    push_only: bool,
}

/// A key of 32 hex digits from the environment.
fn env_key(name: &str) -> std::io::Result<[u8; 16]> {
    std::env::var(name)
        .ok()
        .and_then(|v| wyrm_core::hex::decode_array::<16>(v.trim()))
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("--hls: {name} must hold 32 hex digits"),
            )
        })
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let framing = if args.hdlc {
        Framing::Hdlc
    } else {
        Framing::Wrapper
    };
    let mut meter = Meter::standard();
    if let Some(p) = &args.password {
        meter = meter.with_password(p);
    }
    if args.hls {
        meter = meter.with_hls(env_key("DLMS_SIM_EK")?, env_key("DLMS_SIM_AK")?);
    }
    meter.strict_release = args.strict_release;
    if args.push_only {
        return push_only(args.dial, framing, meter, args.push_every).await;
    }
    let sim = match args.dial {
        Some(target) => sim::dial(target, framing, meter).await?,
        None => sim::spawn(&args.listen, framing, meter).await?,
    };
    // the one line for people goes to stderr, where the logs go
    eprintln!(
        "dlms sim: meter {} ({framing:?}) on {}",
        sim::LDN,
        sim.addr()
    );
    let voltage = Obis([1, 0, 32, 7, 0, 255]);
    let energy = Obis([1, 0, 1, 8, 0, 255]);
    let mut step = 0u16;
    let mut seconds = 0u64;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                seconds += 1;
                if args.push_every > 0 && seconds.is_multiple_of(args.push_every) {
                    sim.push();
                }
                step = (step + 1) % 200;
                let up = if step < 100 { step } else { 200 - step };
                let mut m = sim.meter();
                m.set(voltage, 2, Data::LongUnsigned(2250 + up));
                let next = match m.value(energy, 2) {
                    Some(Data::DoubleLongUnsigned(e)) => e.saturating_add(1),
                    _ => 0,
                };
                m.set(energy, 2, Data::DoubleLongUnsigned(next));
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}

/// A meter that only pushes: dial, push, hang up, every `every` seconds.
async fn push_only(
    dial: Option<SocketAddr>,
    framing: Framing,
    meter: Meter,
    every: u64,
) -> std::io::Result<()> {
    let (Some(target), true) = (dial, every > 0) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "--push-only needs --dial and --push-every",
        ));
    };
    eprintln!(
        "dlms sim: meter {} pushes to {target} every {every} s",
        sim::LDN
    );
    let meter = Mutex::new(meter);
    let mut tick = tokio::time::interval(Duration::from_secs(every));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if let Err(e) = sim::push_once(target, framing, &meter).await {
                    eprintln!("dlms sim: push: {e}");
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
