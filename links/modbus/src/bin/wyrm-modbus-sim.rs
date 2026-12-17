//! Modbus TCP device simulator for demos: holding register 0 counts up once
//! per second, input register 1 holds 215 (21.5 with scale 0.1). With
//! `--sunspec` it is also a SunSpec inverter at 40000 (common, inverter,
//! MPPT, battery models) whose power follows the counter.

#![allow(clippy::print_stdout, reason = "a CLI: it prints where it listens")]

use clap::Parser;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(version, about = "Modbus TCP simulator (diagslave stand-in)")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:5020")]
    listen: String,
    /// Serve a SunSpec inverter map at 40000 too.
    #[arg(long)]
    sunspec: bool,
}

/// Model 103's `W`: after the marker (2) and common (68), then `ID`, `L`
/// and twelve registers.
const INVERTER_W: u16 = 40_000 + 2 + 68 + 14;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let (addr, device, task) = wyrm_link_modbus::sim::spawn(&args.listen).await?;
    {
        let mut t = device.lock().unwrap_or_else(|p| p.into_inner());
        t.input[1] = 215;
        if args.sunspec {
            let r = wyrm_link_modbus::sim::sunspec_inverter()
                .map_err(|m| std::io::Error::other(format!("SunSpec map: {}", m.join(", "))))?;
            t.region = Some(r);
        }
    }
    println!(
        "modbus sim on {addr}{}",
        if args.sunspec {
            " (SunSpec at 40000)"
        } else {
            ""
        }
    );
    let ticker = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let mut t = device.lock().unwrap_or_else(|p| p.into_inner());
            t.holding[0] = t.holding[0].wrapping_add(1);
            // model 103's W (scaled by W_SF = 1): 3000…3099 W
            let w = 300 + t.holding[0] % 10;
            if let Some(r) = t.region.as_mut() {
                r.set(INVERTER_W, &[w]);
            }
        }
    });
    tokio::signal::ctrl_c().await?;
    ticker.abort();
    task.abort();
    Ok(())
}
