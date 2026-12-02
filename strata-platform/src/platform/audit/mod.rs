// Strata Platform — System Audit Layer
//
// ## Purpose
// This module provides structural integrity verification for the Strata Platform.
// It is part of the v0.13 System Freeze — it does NOT introduce new features.
//
// ## Contents
// - `determinism`     — DeterminismAuditEngine: verifies identical inputs → identical outputs
// - `reproducibility` — Full-system 100-run reproducibility test
// - `boundary`        — Boundary leakage detection (compile-time + test-time guards)
//
// ## Contract
// - Audit module is read-only — it inspects but never mutates
// - All audit methods are deterministic
// - All audit failures produce clear, actionable messages

pub mod boundary;
pub mod determinism;
pub mod reproducibility;
