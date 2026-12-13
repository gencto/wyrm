//! M-Bus line simulator for demos: a transparent TCP gateway with the demo
//! meters behind it (a heat meter on primary 1, a water meter on 2, an
//! electricity meter and a cold water meter on 0, reached by secondary
//! address). The heat meter's energy grows by 1 kWh every 10 seconds.

use clap::Parser;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;
use wyrm_link_mbus::sim;

#[derive(Parser, Debug)]
#[command(version, about = "M-Bus line simulator (transparent TCP gateway)")]
struct Args {
    /// TCP address to listen on.
    #[arg(long, default_value_t = SocketAddr::from((Ipv4Addr::LOCALHOST, 10001)))]
    listen: SocketAddr,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let line = sim::spawn(&args.listen.to_string()).await?;
    // the one line for people goes to stderr, where the logs go
    eprintln!("mbus sim: M-Bus gateway on {}", line.addr());
    let mut energy: u32 = 12_345;
    let mut tick = tokio::time::interval(Duration::from_secs(10));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                energy = energy.wrapping_add(1);
                let mut l = line.line().lock().unwrap_or_else(|p| p.into_inner());
                if let Some(records) = l.meters.first_mut().and_then(|m| m.telegrams.first_mut()) {
                    // the first record: 04 06 <energy, int32>
                    if let Some(value) = records.get_mut(2..6) {
                        value.copy_from_slice(&energy.to_le_bytes());
                    }
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
