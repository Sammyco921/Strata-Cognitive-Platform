use std::fmt;

use crate::platform::format::view::OutputVerbosity;
use crate::platform::service::ServiceConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Run(String),
    SessionNew(String),
    SessionResume(String),
    SessionExport { id: String, out: Option<String> },
    SessionImport(String),
    TraceList,
    Inspect(String),
    Replay(String),
    Verify(String),
    Goals,
    Memory,
    Status,
    Verbose,
    Minimal,
    Help,
    Exit,
    Chat(String),
    PolicySimulate(String),
    PolicyValidate,
    Ui(Option<String>),
    Serve(ServiceConfig),
}

impl fmt::Display for CliCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliCommand::Run(input) => write!(f, "run {}", input),
            CliCommand::SessionNew(id) => write!(f, "session new {}", id),
            CliCommand::SessionResume(id) => write!(f, "session resume {}", id),
            CliCommand::SessionExport { id, out } => match out {
                Some(p) => write!(f, "session export {} --out {}", id, p),
                None => write!(f, "session export {}", id),
            },
            CliCommand::SessionImport(path) => write!(f, "session import {}", path),
            CliCommand::TraceList => write!(f, "trace list"),
            CliCommand::Inspect(id) => write!(f, "inspect {}", id),
            CliCommand::Replay(id) => write!(f, "replay {}", id),
            CliCommand::Verify(id) => write!(f, "verify {}", id),
            CliCommand::Goals => write!(f, "goals"),
            CliCommand::Memory => write!(f, "memory"),
            CliCommand::Status => write!(f, "status"),
            CliCommand::Verbose => write!(f, "verbose"),
            CliCommand::Minimal => write!(f, "minimal"),
            CliCommand::Help => write!(f, "help"),
            CliCommand::Exit => write!(f, "exit"),
            CliCommand::Chat(input) => write!(f, "chat {}", input),
            CliCommand::PolicySimulate(input) => write!(f, "policy simulate {}", input),
            CliCommand::PolicyValidate => write!(f, "policy validate"),
            CliCommand::Ui(session_id) => match session_id {
                Some(id) => write!(f, "ui --session {}", id),
                None => write!(f, "ui"),
            },
            CliCommand::Serve(config) => {
                write!(f, "serve --port {}", config.port)
            }
        }
    }
}

pub fn parse_command(args: &[String]) -> Result<CliCommand, String> {
    if args.is_empty() {
        return Err("No command provided. Try: run <input>, session new <id>, session resume <id>, inspect <trace_id>, replay <trace_id>, trace list, goals, memory, status, verbose, minimal, help, exit".to_string());
    }

    let command = args[0].as_str();
    match command {
        "run" => {
            if args.len() < 2 {
                return Err("Usage: run <input>".to_string());
            }
            Ok(CliCommand::Run(args[1..].join(" ")))
        }
        "session" => {
            if args.len() < 3 {
                return Err("Usage: session new <id> | session resume <id> | session export <id> [--out <path>] | session import <path>".to_string());
            }
            match args[1].as_str() {
                "new" => Ok(CliCommand::SessionNew(args[2..].join(" "))),
                "resume" => Ok(CliCommand::SessionResume(args[2..].join(" "))),
                "export" => {
                    let id = args[2].clone();
                    let mut out = None;
                    if let Some(pos) = args.iter().position(|a| a == "--out") {
                        if let Some(p) = args.get(pos + 1) {
                            out = Some(p.clone());
                        }
                    }
                    Ok(CliCommand::SessionExport { id, out })
                }
                "import" => Ok(CliCommand::SessionImport(args[2..].join(" "))),
                _ => Err(format!("Unknown session subcommand: {}. Use: new, resume, export, import", args[1])),
            }
        }
        "trace" => {
            if args.len() < 2 {
                return Err("Usage: trace list".to_string());
            }
            match args[1].as_str() {
                "list" => Ok(CliCommand::TraceList),
                _ => Err(format!("Unknown trace subcommand: {}. Use: list", args[1])),
            }
        }
        "inspect" => {
            if args.len() < 2 {
                return Err("Usage: inspect <trace_id>".to_string());
            }
            Ok(CliCommand::Inspect(args[1..].join(" ")))
        }
        "replay" => {
            if args.len() < 2 {
                return Err("Usage: replay <trace_id>".to_string());
            }
            Ok(CliCommand::Replay(args[1..].join(" ")))
        }
        "verify" => {
            if args.len() < 2 {
                return Err("Usage: verify <trace_id>".to_string());
            }
            Ok(CliCommand::Verify(args[1..].join(" ")))
        }
        "goals" => Ok(CliCommand::Goals),
        "memory" => Ok(CliCommand::Memory),
        "status" => Ok(CliCommand::Status),
        "verbose" => Ok(CliCommand::Verbose),
        "minimal" => Ok(CliCommand::Minimal),
        "chat" => {
            if args.len() < 2 {
                return Err("Usage: chat <natural language query>".to_string());
            }
            Ok(CliCommand::Chat(args[1..].join(" ")))
        }
        "policy" => {
            if args.len() < 2 {
                return Err("Usage: policy simulate <input> | policy validate".to_string());
            }
            match args[1].as_str() {
                "simulate" => {
                    if args.len() < 3 {
                        return Err("Usage: policy simulate <input>".to_string());
                    }
                    Ok(CliCommand::PolicySimulate(args[2..].join(" ")))
                }
                "validate" => Ok(CliCommand::PolicyValidate),
                _ => Err(format!("Unknown policy subcommand: {}. Use: simulate, validate", args[1])),
            }
        }
        "ui" => {
            if args.len() >= 3 && args[1] == "--session" {
                Ok(CliCommand::Ui(Some(args[2..].join(" "))))
            } else {
                Ok(CliCommand::Ui(None))
            }
        }
        "serve" => {
            let mut config = ServiceConfig::default();
            if let Some(pos) = args.iter().position(|a| a == "--port") {
                if let Some(port_str) = args.get(pos + 1) {
                    config.port = port_str.parse().map_err(|_| "Invalid port number".to_string())?;
                }
            }
            Ok(CliCommand::Serve(config))
        }
        "help" => Ok(CliCommand::Help),
        "exit" | "quit" => Ok(CliCommand::Exit),
        _ => Err(format!("Unknown command: {}. Try: run, session, trace list, inspect, replay, goals, memory, status, chat, ui, serve, verbose, minimal, help, exit", command)),
    }
}

pub fn print_help() {
    println!("Strata Platform CLI v0.3");
    println!("  run <input>              Execute a cognition pipeline run");
    println!("  session new <id>         Create a new session");
    println!("  session resume <id>      Resume an existing session");
    println!("  session export <id> [--out <path>]  Export a session to a portable bundle");
    println!("  session import <path>    Import a session bundle");
    println!("  trace list               List session traces in order");
    println!("  inspect <trace_id>       Inspect a trace record (full report)");
    println!("  replay <trace_id>        Re-run kernel and verify determinism");
    println!("  verify <trace_id>        Replay a trace and report field-level diffs");
    println!("  goals                    View goal state from kernel output");
    println!("  memory                   View memory snapshot from kernel output");
    println!("  status                   Show system state summary");
    println!("  chat <query>             Natural language query (model layer)");
    println!("  policy simulate <input>  Dry-run policy evaluation (no side effects)");
    println!("  policy validate          Load and validate policy rules");
    println!("  ui [--session <id>]      Launch UI mode (optional session context)");
    println!("  serve [--port <n>]       Start HTTP service (default port 8080)");
    println!("  verbose                  Switch to verbose output mode");
    println!("  minimal                  Switch to minimal output mode");
    println!("  help                     Print this message");
    println!("  exit                     Quit");
}

pub fn verbosity_from_cli(command: &CliCommand) -> Option<OutputVerbosity> {
    match command {
        CliCommand::Verbose => Some(OutputVerbosity::Verbose),
        CliCommand::Minimal => Some(OutputVerbosity::Minimal),
        _ => None,
    }
}
