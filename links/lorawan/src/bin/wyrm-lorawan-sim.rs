//! Network server simulator for demos: an MQTT broker with ChirpStack's
//! (or The Things Stack's) integration on it. Two devices send an uplink
//! every `--every-s` seconds: `0101010101010101` (`sensor-1`) a
//! temperature and a humidity, decoded and in the payload (`i16` in
//! hundredths of °C, `u8` %), `0202020202020202` (`meter-1`) a counter.
//! Downlinks are answered as sent and, when confirmed, acknowledged.

use clap::Parser;
use serde_json::json;
use std::time::Duration;
use wyrm_link_lorawan::sim::{self, Device, Flavor, Sim, Up};

#[derive(Parser, Debug)]
#[command(version, about = "LoRaWAN network server simulator (MQTT integration)")]
struct Args {
    /// Play The Things Stack (application `demo@ttn`) instead of ChirpStack
    /// (application `demo`); the same as `--server ttn`.
    #[arg(long)]
    ttn: bool,
    /// The server to play (loriot: a WebSocket on `/app`, token `demo`).
    #[arg(long, value_enum, default_value_t = Server::Chirpstack)]
    server: Server,
    /// Seconds between the uplinks of a device.
    #[arg(long, default_value_t = 10)]
    every_s: u64,
}

/// The servers the simulator plays.
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum Server {
    Chirpstack,
    Ttn,
    Helium,
    Thingpark,
    Loriot,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let which = if args.ttn { Server::Ttn } else { args.server };
    let flavor = match which {
        Server::Chirpstack => Flavor::ChirpStack {
            application: "demo".into(),
        },
        Server::Ttn => Flavor::Ttn {
            user: "demo@ttn".into(),
        },
        Server::Helium => Flavor::Helium,
        Server::Thingpark => Flavor::ThingPark,
        Server::Loriot => Flavor::Loriot,
    };
    let server = if flavor == Flavor::Loriot {
        Sim::start(flavor, Some(("", "demo"))).await?
    } else {
        let port = sim::broker(None)?;
        Sim::on(port, flavor, None).await?
    };
    let port = server.port();
    let sensor = Device::new("0101010101010101", "sensor-1", "Sensor 1");
    let meter = Device::new("0202020202020202", "meter-1", "Meter 1");
    // the one line for people goes to stderr, where the logs go
    eprintln!("lorawan sim: {which:?} on 127.0.0.1:{port}");
    let mut tick = tokio::time::interval(Duration::from_secs(args.every_s.max(1)));
    let mut n: u64 = 0;
    loop {
        tokio::select! {
            _ = tick.tick() => {
                n += 1;
                let step = i16::try_from(n % 40).unwrap_or(0);
                let centi = 2000 + 25 * if step < 20 { step } else { 40 - step };
                let humidity = u8::try_from(40 + n % 20).unwrap_or(40);
                let mut data = centi.to_be_bytes().to_vec();
                data.push(humidity);
                let decoded = json!({"temperature": f64::from(centi) / 100.0, "humidity": humidity});
                let up = Up { f_port: 2, f_cnt: n, data, decoded: Some(decoded), rssi: -70.0, snr: 7.5 };
                server.uplink(&sensor, &up).await?;
                let count = n * 3;
                let up = Up {
                    f_port: 1, f_cnt: n, data: count.to_be_bytes().to_vec(),
                    decoded: Some(json!({"count": count})), rssi: -101.0, snr: -3.0,
                };
                server.uplink(&meter, &up).await?;
            }
            stop = tokio::signal::ctrl_c() => return stop,
        }
    }
}
