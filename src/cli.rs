//! Command-line parsing: global options, then exactly one command with its arguments.

use crate::backend::AppError;

/// Usage text pinned by the `help` case.
pub const HELP: &str = r#"voltcare - PC health, cleanup, startup, memory and disk manager

Usage: voltcare [--json] [--root <DIR>] <command> [arguments]

Commands:
  scan                        Health report (memory, disks, junk, startup, top processes)
  clean [--apply]             List junk files; delete them with --apply
  startup [list]              List startup entries
  startup disable <id>        Disable a startup entry
  startup enable <id>         Enable a disabled startup entry
  boost [--apply]             Trim process working sets; dry-run without --apply
  processes [--top N]         List processes sorted by memory
  processes kill <pid>        Terminate a process by PID
  disk [path]                 Disk usage by top-level entry

Options:
  --json                      Machine-readable JSON output
  --root <DIR>                Fixture mode: read a fake system rooted at DIR
  -h, --help                  Show this help
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Scan,
    Clean { apply: bool },
    StartupList,
    StartupSet { enable: bool, id: String },
    Boost { apply: bool },
    ProcessesList { top: Option<usize> },
    ProcessesKill { pid: u32 },
    Disk { path: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub json: bool,
    pub root: Option<String>,
    pub command: Command,
}

/// Parse the arguments that follow the program name.
///
/// Global options (`--json`, `--root <DIR>`, `--help`/`-h`) must come before the command.
pub fn parse(args: &[String]) -> Result<Parsed, AppError> {
    let mut json = false;
    let mut root: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--root" => {
                let Some(value) = args.get(index + 1) else {
                    return Err(AppError::usage("option requires a value: --root"));
                };
                root = Some(value.clone());
                index += 2;
            }
            "--help" | "-h" => {
                return Ok(Parsed {
                    json,
                    root,
                    command: Command::Help,
                });
            }
            _ => break,
        }
    }

    let Some(name) = args.get(index) else {
        return Err(AppError::usage("missing command"));
    };
    let rest = &args[index + 1..];
    let command = match name.as_str() {
        "scan" => {
            expect_no_args(rest)?;
            Command::Scan
        }
        "clean" => Command::Clean {
            apply: parse_apply_flag(rest)?,
        },
        "startup" => parse_startup(rest)?,
        "boost" => Command::Boost {
            apply: parse_apply_flag(rest)?,
        },
        "processes" => parse_processes(rest)?,
        "disk" => parse_disk(rest)?,
        _ => {
            if name.starts_with('-') && name != "-" {
                return Err(unexpected(name));
            }
            return Err(AppError::usage(format!("unknown command: {name}")));
        }
    };
    Ok(Parsed {
        json,
        root,
        command,
    })
}

fn unexpected(arg: &str) -> AppError {
    AppError::usage(format!("unexpected argument: {arg}"))
}

fn expect_no_args(rest: &[String]) -> Result<(), AppError> {
    match rest.first() {
        Some(arg) => Err(unexpected(arg)),
        None => Ok(()),
    }
}

fn parse_apply_flag(rest: &[String]) -> Result<bool, AppError> {
    let mut apply = false;
    for arg in rest {
        if arg == "--apply" && !apply {
            apply = true;
        } else {
            return Err(unexpected(arg));
        }
    }
    Ok(apply)
}

fn parse_startup(rest: &[String]) -> Result<Command, AppError> {
    let Some(first) = rest.first() else {
        return Ok(Command::StartupList);
    };
    match first.as_str() {
        "list" => {
            if let Some(extra) = rest.get(1) {
                return Err(unexpected(extra));
            }
            Ok(Command::StartupList)
        }
        "disable" | "enable" => {
            let enable = first == "enable";
            let Some(id) = rest.get(1) else {
                return Err(AppError::usage("missing startup entry id"));
            };
            if let Some(extra) = rest.get(2) {
                return Err(unexpected(extra));
            }
            Ok(Command::StartupSet {
                enable,
                id: id.clone(),
            })
        }
        other => Err(unexpected(other)),
    }
}

fn parse_processes(rest: &[String]) -> Result<Command, AppError> {
    let Some(first) = rest.first() else {
        return Ok(Command::ProcessesList { top: None });
    };
    match first.as_str() {
        "--top" => {
            let Some(value) = rest.get(1) else {
                return Err(AppError::usage("option requires a value: --top"));
            };
            let top = parse_top(value)?;
            if let Some(extra) = rest.get(2) {
                return Err(unexpected(extra));
            }
            Ok(Command::ProcessesList { top: Some(top) })
        }
        "kill" => {
            let Some(value) = rest.get(1) else {
                return Err(AppError::usage("missing pid"));
            };
            let pid = parse_pid(value)?;
            if let Some(extra) = rest.get(2) {
                return Err(unexpected(extra));
            }
            Ok(Command::ProcessesKill { pid })
        }
        other => Err(unexpected(other)),
    }
}

fn parse_disk(rest: &[String]) -> Result<Command, AppError> {
    match rest {
        [] => Ok(Command::Disk { path: None }),
        [path] => {
            if path.starts_with('-') && path != "-" {
                return Err(unexpected(path));
            }
            Ok(Command::Disk {
                path: Some(path.clone()),
            })
        }
        _ => Err(unexpected(&rest[1])),
    }
}

/// Parse a `--top` value: an integer >= 1.
pub fn parse_top(value: &str) -> Result<usize, AppError> {
    match value.parse::<usize>() {
        Ok(top) if top >= 1 => Ok(top),
        _ => Err(AppError::usage(format!("invalid --top value: {value}"))),
    }
}

/// Parse a process id: an unsigned 32-bit integer.
pub fn parse_pid(value: &str) -> Result<u32, AppError> {
    value
        .parse::<u32>()
        .map_err(|_| AppError::usage(format!("invalid pid: {value}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_args(args: &[&str]) -> Result<Parsed, AppError> {
        let owned: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        parse(&owned)
    }

    fn usage(args: &[&str]) -> String {
        let err = parse_args(args).unwrap_err();
        assert_eq!(err.exit_code(), 2);
        err.message().to_string()
    }

    #[test]
    fn help_text_is_stable() {
        assert_eq!(HELP.len(), 918);
        assert!(HELP.ends_with("Show this help\n"));
        assert_eq!(parse_args(&["--help"]).unwrap().command, Command::Help);
        assert_eq!(parse_args(&["-h"]).unwrap().command, Command::Help);
        assert_eq!(
            parse_args(&["--json", "--root", "fixture", "-h"]).unwrap(),
            Parsed {
                json: true,
                root: Some("fixture".into()),
                command: Command::Help
            }
        );
    }

    #[test]
    fn global_options_precede_the_command() {
        assert_eq!(
            parse_args(&["--json", "--root", "fixture", "scan"]).unwrap(),
            Parsed {
                json: true,
                root: Some("fixture".into()),
                command: Command::Scan
            }
        );
        // Last --root wins; repeated --json is harmless.
        assert_eq!(
            parse_args(&["--json", "--root", "a", "--root", "b", "--json", "scan"]).unwrap(),
            Parsed {
                json: true,
                root: Some("b".into()),
                command: Command::Scan
            }
        );
        // Global options after the command are unexpected arguments.
        assert_eq!(usage(&["scan", "--json"]), "unexpected argument: --json");
        assert_eq!(
            usage(&["scan", "--root", "fixture"]),
            "unexpected argument: --root"
        );
    }

    #[test]
    fn missing_and_unknown_commands() {
        assert_eq!(usage(&[]), "missing command");
        assert_eq!(usage(&["--json"]), "missing command");
        assert_eq!(usage(&["--root", "fixture"]), "missing command");
        assert_eq!(usage(&["frobnicate"]), "unknown command: frobnicate");
        assert_eq!(usage(&["--force"]), "unexpected argument: --force");
    }

    #[test]
    fn missing_option_values() {
        assert_eq!(usage(&["--root"]), "option requires a value: --root");
        assert_eq!(
            usage(&["--json", "--root"]),
            "option requires a value: --root"
        );
        assert_eq!(
            usage(&["processes", "--top"]),
            "option requires a value: --top"
        );
    }

    #[test]
    fn apply_flags_are_optional_and_unique() {
        assert_eq!(
            parse_args(&["clean"]).unwrap().command,
            Command::Clean { apply: false }
        );
        assert_eq!(
            parse_args(&["clean", "--apply"]).unwrap().command,
            Command::Clean { apply: true }
        );
        assert_eq!(
            parse_args(&["boost"]).unwrap().command,
            Command::Boost { apply: false }
        );
        assert_eq!(
            parse_args(&["boost", "--apply"]).unwrap().command,
            Command::Boost { apply: true }
        );
        assert_eq!(usage(&["clean", "--force"]), "unexpected argument: --force");
        assert_eq!(
            usage(&["clean", "--apply", "--apply"]),
            "unexpected argument: --apply"
        );
        assert_eq!(usage(&["boost", "extra"]), "unexpected argument: extra");
    }

    #[test]
    fn startup_subcommands() {
        assert_eq!(
            parse_args(&["startup"]).unwrap().command,
            Command::StartupList
        );
        assert_eq!(
            parse_args(&["startup", "list"]).unwrap().command,
            Command::StartupList
        );
        assert_eq!(
            parse_args(&["startup", "disable", "spotify"])
                .unwrap()
                .command,
            Command::StartupSet {
                enable: false,
                id: "spotify".into()
            }
        );
        assert_eq!(
            parse_args(&["startup", "enable", "discord"])
                .unwrap()
                .command,
            Command::StartupSet {
                enable: true,
                id: "discord".into()
            }
        );
        assert_eq!(usage(&["startup", "disable"]), "missing startup entry id");
        assert_eq!(usage(&["startup", "enable"]), "missing startup entry id");
        assert_eq!(
            usage(&["startup", "disable", "id", "extra"]),
            "unexpected argument: extra"
        );
        assert_eq!(
            usage(&["startup", "list", "extra"]),
            "unexpected argument: extra"
        );
        assert_eq!(usage(&["startup", "bogus"]), "unexpected argument: bogus");
    }

    #[test]
    fn process_subcommands() {
        assert_eq!(
            parse_args(&["processes"]).unwrap().command,
            Command::ProcessesList { top: None }
        );
        assert_eq!(
            parse_args(&["processes", "--top", "2"]).unwrap().command,
            Command::ProcessesList { top: Some(2) }
        );
        assert_eq!(
            parse_args(&["processes", "kill", "1500"]).unwrap().command,
            Command::ProcessesKill { pid: 1500 }
        );
        assert_eq!(usage(&["processes", "kill"]), "missing pid");
        assert_eq!(usage(&["processes", "kill", "abc"]), "invalid pid: abc");
        assert_eq!(usage(&["processes", "kill", "-1"]), "invalid pid: -1");
        assert_eq!(
            usage(&["processes", "kill", "1", "2"]),
            "unexpected argument: 2"
        );
        assert_eq!(
            usage(&["processes", "--top", "0"]),
            "invalid --top value: 0"
        );
        assert_eq!(
            usage(&["processes", "--top", "-1"]),
            "invalid --top value: -1"
        );
        assert_eq!(
            usage(&["processes", "--top", "abc"]),
            "invalid --top value: abc"
        );
        assert_eq!(
            usage(&["processes", "--top", "2", "extra"]),
            "unexpected argument: extra"
        );
        assert_eq!(
            usage(&["processes", "frobnicate"]),
            "unexpected argument: frobnicate"
        );
    }

    #[test]
    fn disk_and_scan_arguments() {
        assert_eq!(
            parse_args(&["disk"]).unwrap().command,
            Command::Disk { path: None }
        );
        assert_eq!(
            parse_args(&["disk", "fixture/Windows"]).unwrap().command,
            Command::Disk {
                path: Some("fixture/Windows".into())
            }
        );
        assert_eq!(usage(&["disk", "a", "b"]), "unexpected argument: b");
        assert_eq!(usage(&["disk", "--force"]), "unexpected argument: --force");
        assert_eq!(usage(&["scan", "extra"]), "unexpected argument: extra");
    }

    #[test]
    fn top_and_pid_parsers() {
        assert_eq!(parse_top("1").unwrap(), 1);
        assert_eq!(parse_top("25").unwrap(), 25);
        assert!(parse_top("0").is_err());
        assert!(parse_top("-3").is_err());
        assert!(parse_top("").is_err());
        assert!(parse_top("1.5").is_err());
        assert_eq!(parse_pid("0").unwrap(), 0);
        assert_eq!(parse_pid("4294967295").unwrap(), u32::MAX);
        assert!(parse_pid("4294967296").is_err());
        assert!(parse_pid("abc").is_err());
        assert!(parse_pid("+5").err().is_none());
    }
}
