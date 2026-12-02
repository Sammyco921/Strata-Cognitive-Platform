//! # Phase L — Service Layer
//!
//! Production-grade service infrastructure for Strata daemon.
//!
//! ## Modules
//!
//! - `config` — central runtime configuration
//! - `daemon_lifecycle` — daemon lifecycle controller
//! - `health_monitor` — system-level health tracking
//! - `persistence` — persistent storage for runtime continuity

pub mod config;
pub mod daemon_lifecycle;
pub mod health_monitor;
pub mod persistence;
