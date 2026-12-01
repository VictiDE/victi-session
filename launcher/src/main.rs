//! `victi-session`: starts the VictiDE session and keeps its parts running.
//! Design: docs/session.md.

mod config;
mod find;
mod keyring;
mod request;
mod session;
// The same file in every VictiDE part: never reformatted here (see its head).
#[rustfmt::skip]
mod sockpath;
mod sys;

use std::process::ExitCode;

use config::{Config, Parsed, USAGE};

fn main() -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    match Config::parse(std::env::args().skip(1), &env) {
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Parsed::Run(config)) => {
            // Nothing the launcher was started with reaches the parts.
            sys::close_inherited_on_exec();
            sys::install_signal_handlers();
            ExitCode::from(session::run(&config))
        }
        Err(message) => {
            eprintln!("victi-session: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
