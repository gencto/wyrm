//! Wireless M-Bus radio simulator for demos: a receiver stick on TCP (as a
//! serial-to-TCP bridge shows it: `tcp://127.0.0.1:<port>` in the link's
//! `serial_port`) or a server of hex lines, with the demo meters: a water
//! meter in mode 5 (key `000102030405060708090A0B0C0D0E0F`), a heat meter
//! in mode 7 (key `F0E0D0C0B0A090807060504030201000`) and an electricity
//! meter in plain. They send every `--every-s` seconds; the water meter's
//! volume grows by 1 litre each time.

use clap::{Parser, ValueEnum};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;
use wyrm_link_wmbus::sim::{self, Meter, Proto};
use wyrm_link_wmbus::telegram::Security;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Stick {
    Im871a,
    Amb8465,
    Hex,
}

#[derive(Parser, Debug)]
#[command(version, about = "Wireless M-Bus radio simulator (a receiver on TCP)")]
struct Args {
    /// TCP address to listen on.
    #[arg(long, default_value_t = SocketAddr::from((Ipv4Addr::LOCALHOST, 10002)))]
    listen: SocketAddr,
    /// What the receiver speaks.
    #[arg(long, value_enum, default_value_t = Stick::Im871a)]
    stick: Stick,
    /// Seconds between the meters' telegrams.
    #[arg(long, default_value_t = 10)]
    every_s: u64,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let proto = match args.stick {
        Stick::Im871a => Proto::Im871a,
        Stick::Amb8465 => Proto::Amb8465,
        Stick::Hex => Proto::Hex,
    };
    let meters = vec![
        Meter::new("11223344", "ABC", 1, 0x07, "0413 39300000 025A 1000")
            .encrypted(Security::Mode5, "000102030405060708090A0B0C0D0E0F"),
        Meter::new("55667788", "DEF", 2, 0x04, "0406 01000000")
            .encrypted(Security::Mode7, "F0E0D0C0B0A090807060504030201000"),
        Meter::new("99000011", "GHI", 3, 0x02, "0403 05000000"),
    ];
    let every = Duration::from_secs(args.every_s.max(1));
    let s = sim::spawn(&args.listen.to_string(), proto, meters, every).await?;
    // the one line for people goes to stderr, where the logs go
    eprintln!("wmbus sim: {:?} receiver on {}", args.stick, s.addr());
    let mut litres: u32 = 12_345;
    let mut tick = tokio::time::interval(every);
    loop {
        tokio::select! {
            _ = tick.tick() => {
                litres = litres.wrapping_add(1);
                // the first record: 04 13 <volume in litres, int32>
                if let Some(m) = s.state().meters.first_mut() {
                    m.set(2, &litres.to_le_bytes());
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
