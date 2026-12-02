use std::io::{self, BufRead, Write};

use crate::platform::api::public::PlatformApi;
use crate::platform::format::view::{self, OutputVerbosity, format_session_state};
use crate::platform::model::{fetch_snapshots_for_intent, ModelEngine};

use super::cli::{self, CliCommand, print_help};

pub struct Repl {
    api: PlatformApi,
    verbosity: OutputVerbosity,
    history: Vec<String>,
}

impl Repl {
    pub fn new() -> Self {
        Repl {
            api: PlatformApi::new(),
            verbosity: OutputVerbosity::Normal,
            history: Vec::new(),
        }
    }

    fn session_prompt(&self) -> String {
        match self.api.current_session() {
            Some(session) => {
                format!("strata[{}:{}t:{}c] > ",
                    session.id, session.trace_ids.len(), session.history.len())
            }
            None => "strata > ".to_string(),
        }
    }

    fn print_session_header(&self) {
        if let Some(session) = self.api.current_session() {
            println!("  {}",
                format_session_state(&session.id, session.trace_ids.len(), session.history.len()));
        }
    }

    fn handle_command(&mut self, cmd: CliCommand) -> bool {
        match cmd {
            CliCommand::Exit => return true,
            CliCommand::Help => {
                print_help();
            }
            CliCommand::Run(input) => {
                self.api.run(&input);
                let ex = self.api.external();
                let snap = ex.get_system_snapshot();
                if let Some(ref exec) = snap.last_execution {
                    println!("{}", view::format_run_output(exec, self.verbosity));
                }
                self.print_session_header();
            }
            CliCommand::SessionNew(id) => {
                self.api.create_session(&id);
                if let Some(session) = self.api.current_session() {
                    println!("Session created: {} (active)", session.id);
                    self.print_session_header();
                }
            }
            CliCommand::SessionResume(id) => {
                if self.api.resume_session(&id) {
                    if let Some(session) = self.api.current_session() {
                        println!("Session resumed: {} ({} traces, {} commands)",
                            session.id, session.trace_ids.len(), session.history.len());
                        self.print_session_header();
                    }
                } else {
                    eprintln!("Session not found or closed: {}", id);
                }
            }
            CliCommand::TraceList => {
                let ex = self.api.external();
                let sys = ex.get_system_snapshot();
                let listing = match sys.active_session {
                    Some(ref session) => {
                        let traces = ex.list_traces(&session.session_id);
                        view::format_trace_list(Some(&session.session_id), &traces)
                    }
                    None => view::format_trace_list(None, &[]),
                };
                println!("{}", listing);
            }
            CliCommand::Inspect(trace_id) => {
                match self.api.external().get_trace_snapshot(&trace_id) {
                    Some(snap) => println!("{}", view::format_inspect_trace(&snap)),
                    None => eprintln!("Trace not found: {}", trace_id),
                }
            }
            CliCommand::Replay(trace_id) => {
                match self.api.external().get_execution_snapshot(&trace_id) {
                    Some(snap) => println!("{}", view::format_replay_output(&snap, true)),
                    None => eprintln!("Trace not found: {}", trace_id),
                }
            }
            CliCommand::Verify(trace_id) => {
                match self.api.verify_trace(&trace_id) {
                    Some(diff) => {
                        if diff.reproducible {
                            println!("REPRODUCIBLE: {} replays identically", trace_id);
                        } else {
                            println!(
                                "DIVERGED: {} differs across {} field(s)",
                                trace_id,
                                diff.field_diffs.len()
                            );
                        }
                    }
                    None => eprintln!("Trace not found: {}", trace_id),
                }
            }
            CliCommand::SessionExport { id, out } => {
                use crate::platform::session::portable::bundle_to_json;
                match self.api.export_session(&id) {
                    Some(bundle) => match bundle_to_json(&bundle) {
                        Ok(bytes) => match out {
                            Some(path) => match std::fs::write(&path, &bytes) {
                                Ok(_) => println!("Exported session {} to {}", id, path),
                                Err(e) => eprintln!("Failed to write {}: {}", path, e),
                            },
                            None => {
                                use std::io::Write;
                                let _ = std::io::stdout().write_all(&bytes);
                                println!();
                            }
                        },
                        Err(e) => eprintln!("Failed to encode bundle: {}", e),
                    },
                    None => eprintln!("Session not found: {}", id),
                }
            }
            CliCommand::SessionImport(path) => {
                use crate::platform::session::portable::bundle_from_json;
                match std::fs::read(&path) {
                    Ok(bytes) => match bundle_from_json(&bytes) {
                        Ok(bundle) => {
                            let id = bundle.session.id.clone();
                            match self.api.import_session(bundle) {
                                Ok(_) => println!("Imported session {} from {}", id, path),
                                Err(e) => eprintln!("Import failed: {}", e),
                            }
                        }
                        Err(e) => eprintln!("Invalid bundle: {}", e),
                    },
                    Err(e) => eprintln!("Failed to read {}: {}", path, e),
                }
            }
            CliCommand::PolicySimulate(input) => {
                let outcome = self.api.simulate_policy(&input);
                println!("{:?}", outcome);
            }
            CliCommand::PolicyValidate => {
                let rules = self.api.policy_rules();
                println!("Loaded {} policy rule(s)", rules.len());
            }
            CliCommand::Goals => {
                let ex = self.api.external();
                let snap = ex.get_system_snapshot();
                if let Some(ref exec) = snap.last_execution {
                    println!("{}", view::format_goal_state(&exec.updated_goal_state));
                } else {
                    println!("(no goal data — no execution has occurred)");
                }
            }
            CliCommand::Memory => {
                let ex = self.api.external();
                let snap = ex.get_system_snapshot();
                if let Some(ref exec) = snap.last_execution {
                    println!("{}", view::format_memory(&exec.memory_snapshot));
                } else {
                    println!("(no memory data — no execution has occurred)");
                }
            }
            CliCommand::Status => {
                let ex = self.api.external();
                let snap = ex.get_system_snapshot();
                println!("{}", view::format_system_status(&snap, self.verbosity));
            }
            CliCommand::Ui(session_id) => {
                let mut cmd = crate::platform::command::CommandApi::from_platform(&mut self.api);
                let mut app = match session_id {
                    Some(sid) => crate::platform::ui::UiApp::with_session(&mut cmd, sid),
                    None => crate::platform::ui::UiApp::new(&mut cmd),
                };
                app.run();
            }
            CliCommand::Serve(config) => {
                let api = std::mem::take(&mut self.api);
                let rt = tokio::runtime::Runtime::new().unwrap();
                println!("Starting Strata Platform service on {}:{} ...", config.host, config.port);
                rt.block_on(crate::platform::service::serve(api, config));
            }
            CliCommand::Chat(input) => {
                let ex = self.api.external();
                let intent = ModelEngine::parse_intent(&input, &ex);
                if let Some(clarification) = ModelEngine::generate_clarification(&intent, &ex) {
                    println!("{}", clarification);
                } else {
                    let snapshots = fetch_snapshots_for_intent(&intent, &ex);
                    let response = ModelEngine::synthesize_response(&intent, snapshots);
                    println!("{}", response.content);
                }
            }
            CliCommand::Verbose => {
                self.verbosity = OutputVerbosity::Verbose;
                println!("Output mode: verbose");
            }
            CliCommand::Minimal => {
                self.verbosity = OutputVerbosity::Minimal;
                println!("Output mode: minimal");
            }
        }
        false
    }

    pub fn run() {
        let mut repl = Repl::new();
        repl.run_loop();
    }

    fn run_loop(&mut self) {
        println!("Strata Platform v0.3 — Interactive Runtime");
        println!("Type 'help' for commands, 'exit' to quit.\n");

        let stdin = io::stdin();
        let mut stdout = io::stdout();

        loop {
            let prompt = self.session_prompt();
            print!("{}", prompt);
            if stdout.flush().is_err() {
                break;
            }
            let mut line = String::new();
            if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }

            self.history.push(line.clone());

            let args: Vec<String> = line.split_whitespace().map(String::from).collect();

            match cli::parse_command(&args) {
                Ok(cmd) => {
                    if self.handle_command(cmd) {
                        break;
                    }
                }
                Err(e) => {
                    let hint = if e.contains("Unknown command") {
                        "Try: help"
                    } else if e.contains("Usage") {
                        "See: help"
                    } else {
                        "See: help for available commands"
                    };
                    eprintln!("Error: {} ({})", e, hint);
                }
            }
        }
    }

}

impl Default for Repl {
    fn default() -> Self {
        Self::new()
    }
}
