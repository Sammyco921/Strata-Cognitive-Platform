//! # Strata — M7 Unified Desktop Application
//!
//! Single entry point for the Strata desktop product.
//! All subsystem initialization is owned by StrataApp.
//!
//! ## Usage
//!
//! - `strata` (no args)      → launches the desktop GUI (egui)
//! - `strata --gui` / `ui`    → launches the desktop GUI (egui)
//! - `strata --swift`         → launches the SwiftUI bridge server
//! - `strata --cli`           → launches the interactive REPL
//! - `strata <command>`       → runs a single command and exits
//!
//! ## Rules
//!
//! - main.rs is bootstrap only
//! - No execution logic
//! - No direct ControlLayer calls
//! - All execution flows through StrataApp → Daemon → ControlLayer

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Desktop GUI is the default when no args or only --release flags.
    // `ui` / `--ui` are accepted aliases for launching the desktop GUI.
    if args.len() == 1
        || (args.len() == 2 && matches!(args[1].as_str(), "--gui" | "ui" | "--ui"))
    {
        let app = strata_kill_test::app::StrataApp::start();
        let _ = app.run_gui();
        return;
    }

    // SwiftUI bridge server mode (with persistence)
    if args.len() > 1 && args[1] == "--swift" {
        let app = strata_kill_test::app::StrataApp::start_bridge();
        app.run_bridge();
        return;
    }

    // Explicit CLI mode
    if args.len() > 1 && args[1] == "--cli" {
        let mut app = strata_kill_test::app::StrataApp::start();
        app.run_repl();
        return;
    }

    // Single command mode
    let mut app = strata_kill_test::app::StrataApp::start();
    app.run_single_command(&args[1..].join(" "));
}
