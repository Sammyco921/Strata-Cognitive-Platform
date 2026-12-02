//! # Platform — Phase L
//!
//! OS-specific service integration.
//!
//! ## Files
//!
//! - `macos_service` — macOS LaunchAgent integration
//! - `linux_systemd` — Linux systemd integration
//! - `windows_service` — Windows service integration
//!
//! ## Rules
//!
//! - No runtime logic
//! - No execution logic
//! - Only OS integration

pub mod linux_systemd;
pub mod macos_service;
pub mod windows_service;
