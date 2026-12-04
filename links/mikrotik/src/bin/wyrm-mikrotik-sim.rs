//! RouterOS API simulator for demos: user `wyrm`, password `wyrm-pass`
//! (or `--user`/`--password-file`); a small hAP whose interface counters
//! grow while they run.

use clap::Parser;
use std::io::Write;

#[derive(Parser, Debug)]
#[command(version, about = "RouterOS API simulator (plain API)")]
struct Args {
    #[arg(long, default_value = "127.0.0.1:8728")]
    listen: String,
    #[arg(long, default_value = "wyrm")]
    user: String,
    /// A file whose first line is the password (default: wyrm-pass).
    #[arg(long)]
    password_file: Option<std::path::PathBuf>,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let (addr, router, task) = wyrm_link_mikrotik::sim::spawn(&args.listen).await?;
    {
        let mut r = router.lock().unwrap_or_else(|p| p.into_inner());
        r.user = args.user.clone();
        if let Some(f) = &args.password_file {
            let text = std::fs::read_to_string(f)?;
            r.password = text.lines().next().unwrap_or_default().to_owned();
        }
    }
    writeln!(
        std::io::stdout(),
        "mikrotik sim on tcp {addr} (user {})",
        args.user
    )?;
    tokio::signal::ctrl_c().await?;
    task.abort();
    Ok(())
}
