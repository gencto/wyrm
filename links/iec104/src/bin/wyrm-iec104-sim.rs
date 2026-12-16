//! IEC 104 controlled station simulator for demos: objects of every
//! family on TCP; with `--iec101`, an IEC 101 station speaking FT1.2 on
//! the TCP stream (as behind a terminal server). Float 4201 moves once per second between 18 and 26 (a
//! spontaneous value each time), single point 1001 turns every 10 seconds.

use clap::Parser;
use std::time::Duration;
use wyrm_link_iec104::asdu::Sizes;
use wyrm_link_iec104::points::Family;
use wyrm_link_iec104::sim::{self, Config, Proto};
use wyrm_link_iec104::sim101::Slave;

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
    /// Speak IEC 60870-5-101 (FT1.2) instead of IEC 104.
    #[arg(long)]
    iec101: bool,
    /// IEC 101: balanced transmission (else unbalanced, a secondary).
    #[arg(long)]
    balanced: bool,
    /// IEC 101: the station's link address.
    #[arg(long, default_value_t = 1)]
    link_address: u16,
    /// IEC 101: octets of the link address (0-2).
    #[arg(long, default_value_t = 1)]
    link_address_size: u8,
    /// IEC 101: octets of the cause of transmission (1-2).
    #[arg(long, default_value_t = 1)]
    cot_size: u8,
    /// IEC 101: octets of the common address (1-2).
    #[arg(long, default_value_t = 1)]
    ca_size: u8,
    /// IEC 101: octets of the IOA (1-3).
    #[arg(long, default_value_t = 2)]
    ioa_size: u8,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let proto = if args.iec101 {
        Proto::Iec101(Slave {
            link_address: args.link_address,
            addr_size: args.link_address_size.min(2),
            sizes: Sizes {
                cot: args.cot_size.clamp(1, 2),
                ca: args.ca_size.clamp(1, 2),
                ioa: args.ioa_size.clamp(1, 3),
            },
            balanced: args.balanced,
        })
    } else {
        Proto::Iec104
    };
    let station = sim::listen_with(
        &args.listen,
        Config {
            ca: args.ca,
            points: args.points,
        },
        proto,
    )
    .await?;
    // the one line for people goes to stderr, where the logs go
    let what = if args.iec101 { "iec101" } else { "iec104" };
    eprintln!("{what} sim: station {} on {}", args.ca, args.listen);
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
