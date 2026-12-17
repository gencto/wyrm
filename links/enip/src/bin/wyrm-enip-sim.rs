//! EtherNet/IP (Logix-like) simulator for demos: controller tags
//! `Counter` (DINT, counts up once per second), `Temperature` (REAL 21.5),
//! `Running` (BOOL, toggles every second), `Name` (STRING "WYRM"),
//! `Levels` (REAL[10]), `Motor` (UDT `MotorType`: `Speed` REAL, `Run`
//! BOOL, `Faults` DINT[4]) and `Program:MainProgram.Count` (DINT); PCCC
//! data files `B3`, `T4`, `N7` (`N7:0` counts up) and `F8`.

use clap::Parser;
use std::time::Duration;
use wyrm_link_enip::cip::{CipType, Member, SymType};
use wyrm_link_enip::pccc::FileType;
use wyrm_link_enip::sim::SimType;

#[derive(Parser, Debug)]
#[command(version, about = "EtherNet/IP simulator (a Logix-like controller)")]
struct Args {
    /// Port 44818 is the standard; the demo uses 44818 on loopback.
    #[arg(long, default_value = "127.0.0.1:44818")]
    listen: String,
    /// Refuse Large Forward Open (as an older controller).
    #[arg(long)]
    no_large_forward_open: bool,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let (addr, device, sim) = wyrm_link_enip::sim::spawn(&args.listen).await?;
    {
        let mut p = device.lock().unwrap_or_else(|p| p.into_inner());
        p.large_forward_open = !args.no_large_forward_open;
        p.add(None, "Counter", SimType::Atomic(CipType::Dint), &[]);
        p.add(None, "Temperature", SimType::Atomic(CipType::Real), &[]);
        if let Some(t) = p.tag_mut(None, "Temperature") {
            t.data.copy_from_slice(&21.5f32.to_le_bytes());
        }
        p.add(None, "Running", SimType::Atomic(CipType::Bool), &[]);
        p.add_string(None, "Name", "WYRM");
        p.add(None, "Levels", SimType::Atomic(CipType::Real), &[10]);
        p.add_template(
            0x0101,
            "MotorType",
            vec![
                Member {
                    name: "Speed".into(),
                    info: 0,
                    ty: SymType::of(CipType::Real, 0),
                    offset: 0,
                },
                Member {
                    name: "ZZZZZZZZZZMotorType4".into(),
                    info: 0,
                    ty: SymType::of(CipType::Sint, 0),
                    offset: 4,
                },
                Member {
                    name: "Run".into(),
                    info: 0,
                    ty: SymType(u16::from(CipType::Bool.code())),
                    offset: 4,
                },
                Member {
                    name: "Faults".into(),
                    info: 4,
                    ty: SymType::of(CipType::Dint, 1),
                    offset: 8,
                },
            ],
            24,
        );
        p.add(None, "Motor", SimType::Struct(0x0101), &[]);
        p.add_program("MainProgram");
        p.add(
            Some("MainProgram"),
            "Count",
            SimType::Atomic(CipType::Dint),
            &[],
        );
        p.add_file(3, FileType::Bit, 4);
        p.add_file(4, FileType::Timer, 2);
        p.add_file(7, FileType::Integer, 100);
        p.add_file(8, FileType::Float, 10);
    }
    eprintln!("enip sim on {addr} (route 1,0 or empty)");
    let ticker = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let mut p = device.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(t) = p.tag_mut(None, "Counter") {
                let n = t
                    .data
                    .first_chunk::<4>()
                    .map_or(0, |b| i32::from_le_bytes(*b));
                t.data.copy_from_slice(&n.wrapping_add(1).to_le_bytes());
            }
            if let Some(n7) = p.file_mut(7) {
                if let Some(w) = n7.first_chunk_mut::<2>() {
                    *w = i16::from_le_bytes(*w).wrapping_add(1).to_le_bytes();
                }
            }
            if let Some(t) = p.tag_mut(None, "Running") {
                if let Some(b) = t.data.first_mut() {
                    *b = if *b == 0 { 0xFF } else { 0 };
                }
            }
        }
    });
    tokio::signal::ctrl_c().await?;
    ticker.abort();
    sim.stop();
    Ok(())
}
