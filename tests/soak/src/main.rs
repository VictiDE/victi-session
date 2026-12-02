//! victi-soak: the whole VictiDE session, headless, for a long time under a
//! seeded random walk of realistic use; what every process uses, sampled as
//! it goes; a report of what grew, what slowed down and what broke.
//!
//! ```text
//! victi-soak run [--minutes M] [--seed S] [--gpu] [--out DIR] [--steps N]
//!                [--outputs SPECS] [--sample-every SECONDS] [--warmup MINUTES] [--no-gdb]
//!                [--stall-dump SECONDS]
//! victi-soak loop CLASS COUNT [--seed S] [--gpu] [--out DIR] [--minutes M] ...
//! victi-soak report DIR [--warmup MINUTES]
//! victi-soak classes
//! victi-soak --version
//! ```
//!
//! The binaries come from the environment as for the scenarios
//! (`VICTI_SESSION`, `VICTI_LIMEN`, ...; see `tests/scenarios/src/lib.rs`),
//! and `VICTI_CONFIG` (victi-config, to check generated settings). See the
//! README for what is written and how to read it.

mod actions;
mod check;
mod ctx;
mod driver;
mod env;
mod keys;
mod logscan;
mod monitor;
mod report;
mod rng;
mod watchdog;
// The same file in every VictiDE program: never reformatted here (see its head).
#[rustfmt::skip]
mod victi_version;

use std::path::PathBuf;

fn usage() -> ! {
    eprintln!(
        "usage:\n  victi-soak run [--minutes M] [--seed S] [--gpu] [--out DIR] [--steps N] [--outputs SPECS] [--sample-every S] [--warmup MIN] [--no-gdb]\n  victi-soak loop CLASS COUNT [same options]\n  victi-soak report DIR [--warmup MIN]\n  victi-soak classes\n  victi-soak --version"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage()
    };
    match cmd {
        "--version" => println!("{}", victi_version::line("victi-soak")),
        "classes" => {
            for c in actions::CLASSES {
                println!("{:<16} weight {:>3}  {}", c.name, c.weight, c.what);
            }
        }
        "report" => {
            let Some(dir) = args.get(1) else { usage() };
            let warm = flag(&args, "--warmup").map_or(10.0, |v| v.parse().unwrap_or(10.0));
            match report::write(&PathBuf::from(dir), warm) {
                Ok(p) => println!("{}", p.display()),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        "run" | "loop" => {
            let (only, rest) = if cmd == "loop" {
                let (Some(class), Some(count)) = (args.get(1), args.get(2)) else {
                    usage()
                };
                let Ok(count) = count.parse::<u64>() else {
                    usage()
                };
                if actions::class(class).is_none() {
                    eprintln!("no class {class:?}; `victi-soak classes` lists them");
                    std::process::exit(2);
                }
                (Some((class.clone(), count)), &args[3..])
            } else {
                (None, &args[1..])
            };
            let seed = flag(rest, "--seed").map_or_else(
                || {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() % 1_000_000)
                        .unwrap_or(1)
                },
                |s| s.parse().unwrap_or_else(|_| usage()),
            );
            let minutes = flag(rest, "--minutes")
                .map_or(if only.is_some() { 600.0 } else { 2.0 }, |m| {
                    m.parse().unwrap_or_else(|_| usage())
                });
            let gpu = rest.iter().any(|a| a == "--gpu")
                || std::env::var("VICTI_SCENARIO_GPU").as_deref() == Ok("hardware");
            if !gpu {
                // Every process the soak and the harness start inherits it:
                // nothing of a lavapipe run may open the card.
                for (k, v) in env::OFF_THE_CARD {
                    // SAFETY: at start, before any thread of the soak's.
                    unsafe { std::env::set_var(k, v) };
                }
            }
            let out = flag(rest, "--out").map(PathBuf::from).unwrap_or_else(|| {
                let name = match &only {
                    Some((c, n)) => format!("loop-{c}-{n}-{seed}"),
                    None => format!("run-{seed}"),
                };
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("target/soak")
                    .join(name)
            });
            let cfg = driver::Config {
                seed,
                minutes,
                max_steps: flag(rest, "--steps").map(|s| s.parse().unwrap_or_else(|_| usage())),
                gpu,
                out,
                only,
                outputs: flag(rest, "--outputs")
                    .unwrap_or_else(|| "1280x720+0+0:name=HEADLESS-1".into()),
                gdb: !rest.iter().any(|a| a == "--no-gdb"),
                sample_every: flag(rest, "--sample-every")
                    .map_or(10.0, |v| v.parse().unwrap_or(10.0)),
                stall_dump: flag(rest, "--stall-dump").and_then(|v| v.parse().ok()),
                warmup_minutes: flag(rest, "--warmup").map_or(10.0, |v| v.parse().unwrap_or(10.0)),
            };
            std::process::exit(driver::run(cfg));
        }
        _ => usage(),
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}
