//! CAN bus simulator for demos: the far end of a `udp_bridge` connection
//! (cannelloni over UDP). It plays the messages of `docs/can.md`'s
//! example DBC: `EngineData` (0x123, every 100 ms: speed ramps between 0
//! and 120 km/h), J1939 `EEC1` (PGN 61444 from address 0, every 100 ms:
//! engine speed) and a DM1 by BAM every second with one trouble code. It
//! answers a request for the VIN (PGN 65260).

use clap::Parser;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;
use wyrm_link_can::j1939;
use wyrm_link_can::sim::{self, data_frame};

#[derive(Parser, Debug)]
#[command(version, about = "CAN bus simulator (cannelloni over UDP)")]
struct Args {
    /// UDP address to listen on (the connection's host and port).
    #[arg(long, default_value_t = SocketAddr::from((Ipv4Addr::LOCALHOST, 20000)))]
    listen: SocketAddr,
    /// The link's address (the connection's listen port).
    #[arg(long, default_value_t = SocketAddr::from((Ipv4Addr::LOCALHOST, 20001)))]
    peer: SocketAddr,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let bus = sim::spawn(&args.listen.to_string(), args.peer).await?;
    bus.answer(65260, 0, b"WYRMDEMO000000001".to_vec());
    // the one line for people goes to stderr, where the logs go
    eprintln!(
        "can sim: cannelloni on {}, sending to {}",
        bus.addr()?,
        args.peer
    );
    let mut step = 0u32;
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                step = (step + 1) % 240;
                let up = if step < 120 { step } else { 240 - step };
                // speed in 0.01 km/h, gear by speed
                let speed = (up * 100).to_le_bytes();
                let gear = u8::try_from(up / 30 + 1).unwrap_or(1);
                bus.send(&[data_frame(0x123, false, &[speed[0], speed[1], 60, gear, 0, 0, 0, 0])]).await;
                let rpm = (6000 + up * 160).to_le_bytes();
                bus.send_j1939(61444, 0, 255, &[0xF0, 0x7D, 0xA0, rpm[0], rpm[1], 0, 0xFF, 0xFF]).await;
                if step.is_multiple_of(10) {
                    bus.send_j1939(j1939::PGN_DM1, 0, 255, &[0x04, 0xFF, 100, 0, 1, 3, 0xFF, 0xFF, 0xFF, 0xFF]).await;
                }
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
