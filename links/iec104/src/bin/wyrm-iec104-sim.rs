//! IEC 104 controlled station simulator for demos: objects of every
//! family on TCP. Float 4201 moves once per second between 18 and 26 (a
//! spontaneous value each time), single point 1001 turns every 10 seconds.

use clap::Parser;
use std::time::Duration;
use wyrm_link_iec104::points::Family;
use wyrm_link_iec104::sim::{self, Config};

#[derive(Parser, Debug)]
#[command(version, about = "IEC 60870-5-104 controlled station simulator")]
struct Args {
    /// TCP address to listen on.
    #[arg(long, default_value = "127.0.0.1:2404")]
    listen: String,
    /// The station's common address.
    #[arg(long, default_value_t = 1)]
    ca: u16,
    /// Objects of every family.
    #[arg(long, default_value_t = 10)]
    points: u32,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let station = sim::listen(
        &args.listen,
        Config {
            ca: args.ca,
            points: args.points,
        },
    )
    .await?;
    // the one line for people goes to stderr, where the logs go
    eprintln!("iec104 sim: station {} on {}", args.ca, args.listen);
    let mut step = 0u32;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                step = (step + 1) % 80;
                let up = if step < 40 { step } else { 80 - step };
                station.set(Family::Float, 4201, 18.0 + f64::from(up) * 0.2);
                if step.is_multiple_of(10) {
                    let on = step.is_multiple_of(20);
                    station.set(Family::Single, 1001, if on { 1.0 } else { 0.0 });
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
