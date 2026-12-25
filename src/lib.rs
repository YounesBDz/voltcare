//! `voltcare`: PC health report, junk cleaner, startup manager, working-set trimmer,
//! process manager and disk usage analyzer for Windows 10/11.
//!
//! The binary is a thin wrapper around [`run`]; fixture mode (`--root <DIR>`) makes every
//! command deterministic and testable without touching the real machine.

pub mod backend;
pub mod cli;
pub mod commands;
pub mod disk;
pub mod format;
pub mod fsutil;
pub mod junk;
pub mod model;

#[cfg(windows)]
mod live;
#[cfg(not(windows))]
#[path = "live_stub.rs"]
mod live;

#[cfg(test)]
pub mod testutil;

use std::io::Write;

use backend::{AppError, Backend, FixtureBackend};
use cli::Command;
use commands::Outcome;

/// Run the program with the arguments after the program name and return the exit code.
pub fn run(args: &[String]) -> i32 {
    let parsed = match cli::parse(args) {
        Ok(parsed) => parsed,
        Err(err) => {
            report_error(&err);
            return err.exit_code();
        }
    };
    if matches!(parsed.command, Command::Help) {
        write_stdout(cli::HELP);
        return 0;
    }
    match run_command(&parsed) {
        Ok(outcome) => {
            write_stdout(&outcome.stdout);
            outcome.exit_code
        }
        Err(err) => {
            report_error(&err);
            err.exit_code()
        }
    }
}

fn run_command(parsed: &cli::Parsed) -> Result<Outcome, AppError> {
    let backend: Box<dyn Backend> = match &parsed.root {
        Some(root) => Box::new(FixtureBackend::new(root)?),
        None => Box::new(live::LiveBackend),
    };
    commands::execute(backend.as_ref(), &parsed.command, parsed.json)
}

fn write_stdout(text: &str) {
    let mut handle = std::io::stdout().lock();
    let _ = handle.write_all(text.as_bytes());
    let _ = handle.flush();
}

fn report_error(err: &AppError) {
    let mut handle = std::io::stderr().lock();
    let _ = writeln!(handle, "error: {}", err.message());
    let _ = handle.flush();
}
