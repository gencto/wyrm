//! Cloudflare API simulator for demos: one account with a zone, tunnels that become
//! healthy once they have a route (see `wyrm_link_cloudflare::sim`).

#![allow(
    clippy::print_stdout,
    reason = "a simulator CLI: it prints where it listens"
)]

use clap::Parser;
use wyrm_link_cloudflare::sim::{Sim, ACCOUNT, TOKEN, ZONE, ZONE_NAME};

#[derive(Parser, Debug)]
#[command(version, about = "Cloudflare API simulator (tunnels and DNS)")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8787")]
    listen: String,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let sim = Sim::start(&Args::parse().listen).await?;
    println!("cloudflare sim on {}", sim.url());
    println!("account {ACCOUNT}, zone {ZONE} ({ZONE_NAME}), api token {TOKEN}");
    tokio::signal::ctrl_c().await
}
