//! Desktop Control Surface (D1).
//!
//! Handles file system operations, application launching,
//! window-level automation, and browser interaction.
//!
//! All operations flow through the ControlLayer pipeline.
//! No direct OS calls — tool dispatch only.

use crate::platform::control::intent::ControlIntent;
use crate::platform::control::surface::ControlSurface;

#[derive(Debug)]
pub struct DesktopControlSurface;

impl ControlSurface for DesktopControlSurface {
    fn name(&self) -> &'static str {
        "desktop"
    }

    fn supports(&self, intent: &ControlIntent) -> bool {
        matches!(
            intent,
            ControlIntent::FileRead { .. }
                | ControlIntent::FileWrite { .. }
                | ControlIntent::FileMove { .. }
                | ControlIntent::FileSearch { .. }
                | ControlIntent::LaunchApplication { .. }
                | ControlIntent::BrowserAction { .. }
                | ControlIntent::WindowAction { .. }
        )
    }

    fn supported_intents(&self) -> Vec<&'static str> {
        vec![
            "file_read",
            "file_write",
            "file_move",
            "file_search",
            "launch_application",
            "browser_action",
            "window_action",
        ]
    }
}
