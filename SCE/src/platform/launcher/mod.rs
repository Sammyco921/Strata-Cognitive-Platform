/// Launcher trait for platform-specific application bootstrap.
///
/// Implementations handle:
/// - Deterministic initialization of all core systems
/// - Provider configuration
/// - UI shell startup
///
/// NO business logic — pure bootstrap wiring.
pub trait PlatformLauncher {
    /// Launch the application.
    ///
    /// Returns Ok(()) on clean exit, Err(String) on startup failure.
    fn launch() -> Result<(), String>;

    /// Cleanly shut down all subsystems.
    fn shutdown();
}

mod macos;
mod composition_root;

pub use composition_root::CompositionRoot;
pub use macos::launch_app;
pub use macos::MacLauncher;
pub use macos::{build_minimal_provider_manager, build_minimal_root, build_provider_manager};
