//! DNP3 outstation simulator for demos: ten points of every type on TCP,
//! listening for a master or dialling out to a master's listener.
//! Analog input 0 moves once per second between 18 and 26 (an event each
//! time), binary input 0 turns every 10 seconds.

use clap::Parser;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use wyrm_link_dnp3::objects::PointType;
use wyrm_link_dnp3::sav5::{MacAlgo, OutstationCfg, UpdateKey};
use wyrm_link_dnp3::sim::{self, Config};

#[derive(Parser, Debug)]
#[command(version, about = "DNP3 outstation simulator")]
struct Args {
    /// TCP address to listen on for a master.
    #[arg(long, default_value = "127.0.0.1:20000")]
    listen: SocketAddr,
    /// Dial out to a master's listener at this address instead.
    #[arg(long)]
    dial: Option<SocketAddr>,
    /// The outstation's link address.
    #[arg(long, default_value_t = 1024)]
    address: u16,
    /// The master's link address.
    #[arg(long, default_value_t = 1)]
    master: u16,
    /// Points of every type.
    #[arg(long, default_value_t = 10)]
    points: u16,
    /// Ask the master for Secure Authentication v5 (user 1) with the update
    /// key read from this file (32 or 64 hex digits; never an argument).
    #[arg(long)]
    sav5_key_file: Option<std::path::PathBuf>,
    /// With SAv5: take aggressive mode requests.
    #[arg(long)]
    sav5_aggressive: bool,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let sav5 = match &args.sav5_key_file {
        None => None,
        Some(path) => {
            let text = std::fs::read_to_string(path)?;
            let key = UpdateKey::parse(&text).map_err(std::io::Error::other)?;
            if key.is_empty() {
                return Err(std::io::Error::other("the update key file is empty"));
            }
            Some(Arc::new(OutstationCfg {
                user: 1,
                key,
                mac: MacAlgo::Sha256Trunc16,
                change_after: Duration::from_secs(900),
                change_count: 1000,
                aggressive: args.sav5_aggressive,
                reply_wait: Duration::from_secs(5),
            }))
        }
    };
    let cfg = Config {
        address: args.address,
        master: args.master,
        points: args.points,
        sav5,
    };
    let outstation = match args.dial {
        Some(to) => {
            eprintln!("dnp3 sim: outstation {} dials {to}", args.address);
            sim::dial(to, cfg)
        }
        None => {
            let o = sim::listen(&args.listen.to_string(), cfg).await?;
            // the one line for people goes to stderr, where the logs go
            eprintln!("dnp3 sim: outstation {} on {}", args.address, args.listen);
            o
        }
    };
    let mut step = 0u32;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                step = (step + 1) % 80;
                let up = if step < 40 { step } else { 80 - step };
                outstation.set(PointType::AnalogInput, 0, 18.0 + f64::from(up) * 0.2);
                if step.is_multiple_of(10) {
                    let on = step.is_multiple_of(20);
                    outstation.set(PointType::BinaryInput, 0, if on { 1.0 } else { 0.0 });
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
