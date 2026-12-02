//! # Phase M2 — Desktop GUI with Runtime Bridge
//!
//! Desktop application shell for Strata with runtime integration.
//!
//! ## Architecture
//!
//! - `app::StrataDesktopApp` implements `eframe::App`
//! - `state::UiState` holds all application state
//! - `bridge/` contains the GUI ↔ runtime bridge
//! - `panels/` contains panel-specific render functions
//!
//! ## Rules
//!
//! - GUI does NOT execute tools or access ControlLayer directly
//! - All execution flows through bridge → daemon → runtime pipeline
//! - Bridge is a pure translation layer

pub mod app;
pub mod bridge;
pub mod control_surface;
pub mod models;
pub mod panels;
pub mod persistence;
pub mod state;
pub mod theme;
pub mod icons;
