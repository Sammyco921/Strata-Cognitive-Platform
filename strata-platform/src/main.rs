use strata_platform::platform::command::CommandApi;
use strata_platform::platform::format::view::{self, OutputVerbosity};
use strata_platform::platform::interface::cli::{self, CliCommand, print_help};
use strata_platform::platform::model::{fetch_snapshots_for_intent, ModelEngine};
use strata_platform::platform::ui::UiApp;
use strata_platform::platform::PlatformApi;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 {
        match cli::parse_command(&args[1..]) {
            Ok(command) => {
                let mut api = PlatformApi::new();
                match command {
                    CliCommand::Chat(input) => {
                        let ex = api.external();
                        let intent = ModelEngine::parse_intent(&input, &ex);
                        if let Some(clarification) = ModelEngine::generate_clarification(&intent, &ex) {
                            println!("{}", clarification);
                        } else {
                            let snapshots = fetch_snapshots_for_intent(&intent, &ex);
                            let response = ModelEngine::synthesize_response(&intent, snapshots);
                            println!("{}", response.content);
                        }
                    }
                    CliCommand::Run(input) => {
                        api.run(&input);
                        let ex = api.external();
                        let snap = ex.get_system_snapshot();
                        if let Some(ref exec) = snap.last_execution {
                            print!("{}", view::format_run_output(exec, OutputVerbosity::Normal));
                        }
                    }
                    CliCommand::SessionNew(id) => {
                        api.create_session(&id);
                        if let Some(session) = api.current_session() {
                            println!("Session created: {} (active)", session.id);
                        }
                    }
                    CliCommand::SessionResume(id) => {
                        if api.resume_session(&id) {
                            if let Some(session) = api.current_session() {
                                println!("Session resumed: {} ({} traces)", session.id, session.trace_ids.len());
                            }
                        } else {
                            eprintln!("Session not found or closed: {}", id);
                        }
                    }
                    CliCommand::SessionExport { id, out } => {
                        match api.export_session(&id) {
                            Some(bundle) => {
                                let bytes = strata_platform::platform::session::portable::bundle_to_json(&bundle)
                                    .expect("serialize bundle");
                                let path = out.unwrap_or_else(|| format!("{}.strata.json", id));
                                if let Err(e) = std::fs::write(&path, &bytes) {
                                    eprintln!("Failed to write {}: {}", path, e);
                                } else {
                                    println!("Exported session {} ({} traces) to {}", id, bundle.traces.len(), path);
                                }
                            }
                            None => eprintln!("Session not found: {}", id),
                        }
                    }
                    CliCommand::SessionImport(path) => {
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                match strata_platform::platform::session::portable::bundle_from_json(&bytes) {
                                    Ok(bundle) => {
                                        let id = bundle.session.id.clone();
                                        match api.import_session(bundle) {
                                            Ok(()) => println!("Imported session: {}", id),
                                            Err(e) => eprintln!("Import failed: {}", e),
                                        }
                                    }
                                    Err(e) => eprintln!("Invalid bundle: {}", e),
                                }
                            }
                            Err(e) => eprintln!("Failed to read {}: {}", path, e),
                        }
                    }
                    CliCommand::TraceList => {
                        let ex = api.external();
                        let sys = ex.get_system_snapshot();
                        let listing = match sys.active_session {
                            Some(ref session) => {
                                let traces = ex.list_traces(&session.session_id);
                                view::format_trace_list(Some(&session.session_id), &traces)
                            }
                            None => view::format_trace_list(None, &[]),
                        };
                        print!("{}", listing);
                    }
                    CliCommand::Inspect(trace_id) => {
                        match api.external().get_trace_snapshot(&trace_id) {
                            Some(snap) => print!("{}", view::format_inspect_trace(&snap)),
                            None => eprintln!("Trace not found: {}", trace_id),
                        }
                    }
                    CliCommand::Replay(trace_id) => {
                        match api.external().get_execution_snapshot(&trace_id) {
                            Some(snap) => print!("{}", view::format_replay_output(&snap, true)),
                            None => eprintln!("Trace not found: {}", trace_id),
                        }
                    }
                    CliCommand::Verify(trace_id) => {
                        match api.verify_trace(&trace_id) {
                            Some(diff) => {
                                if diff.reproducible {
                                    println!("REPRODUCIBLE: trace {} replays identically", diff.trace_id);
                                } else {
                                    println!("DIVERGED: trace {} did not reproduce", diff.trace_id);
                                    for d in &diff.field_diffs {
                                        println!("  field: {}", d.path);
                                        println!("    expected: {}", d.expected);
                                        println!("    actual:   {}", d.actual);
                                    }
                                }
                            }
                            None => eprintln!("Trace not found: {}", trace_id),
                        }
                    }
                    CliCommand::Goals => {
                        let ex = api.external();
                        let snap = ex.get_system_snapshot();
                        if let Some(ref exec) = snap.last_execution {
                            print!("{}", view::format_goal_state(&exec.updated_goal_state));
                        } else {
                            println!("(no goal data — no execution has occurred)");
                        }
                    }
                    CliCommand::Memory => {
                        let ex = api.external();
                        let snap = ex.get_system_snapshot();
                        if let Some(ref exec) = snap.last_execution {
                            print!("{}", view::format_memory(&exec.memory_snapshot));
                        } else {
                            println!("(no memory data — no execution has occurred)");
                        }
                    }
                    CliCommand::Status => {
                        let ex = api.external();
                        let snap = ex.get_system_snapshot();
                        print!("{}", view::format_system_status(&snap, OutputVerbosity::Normal));
                    }
                    CliCommand::Verbose => {
                        println!("Output mode: verbose (use via REPL for full effect)");
                    }
                    CliCommand::Minimal => {
                        println!("Output mode: minimal (use via REPL for full effect)");
                    }
                    CliCommand::PolicySimulate(input) => {
                        let out = api.simulate_policy(&input);
                        println!("{}", out.explanation);
                        for d in &out.decisions {
                            println!("  event {} -> {:?}: {}", d.event_id, d.status, d.reason);
                        }
                    }
                    CliCommand::PolicyValidate => {
                        let rules = api.policy_rules();
                        println!("Loaded {} policy rule(s)", rules.len());
                        for r in &rules {
                            println!("  rule {} (priority {})", r.id, r.priority);
                        }
                    }
                    CliCommand::Serve(config) => {
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        println!("Starting Strata Platform service on {}:{} ...", config.host, config.port);
                        println!("Dashboard: http://{}:{}/dashboard", config.host, config.port);
                        rt.block_on(strata_platform::platform::service::serve(api, config));
                    }
                    CliCommand::Ui(session_id) => {
                        let mut cmd = CommandApi::from_platform(&mut api);
                        let mut app = match session_id {
                            Some(sid) => UiApp::with_session(&mut cmd, sid),
                            None => UiApp::new(&mut cmd),
                        };
                        app.run();
                    }
                    CliCommand::Help => print_help(),
                    CliCommand::Exit => {}
                }
            }
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    // No args — enter REPL
    strata_platform::platform::interface::repl::Repl::run();
}


