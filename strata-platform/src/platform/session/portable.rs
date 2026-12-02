// Strata Platform — Portable session bundles (export / import).
//
// A SessionBundle packages a session's metadata, history, and memory/goal
// snapshots together with the trace snapshots that belong to it. Bundles are
// deterministic JSON (BTreeMap ordering) so they can be diffed, checksummed,
// and transported.
//
// Encryption is optional and feature-gated (`sync-encryption`). The default
// build produces plaintext JSON and is fully deterministic.

use serde::{Deserialize, Serialize};

use crate::platform::api::public::PlatformApi;
use crate::platform::observability::{SnapshotEngine, TraceSnapshot};

use super::types::Session;

pub const SESSION_BUNDLE_SCHEMA_VERSION: u64 = 1;

/// A portable, serializable snapshot of a session and its traces.
///
/// Equality is intentionally *not* derived: `TraceSnapshot` is a rich kernel
/// contract type that does not implement `PartialEq`. Determinism is asserted
/// on the canonical JSON encoding instead (see the tests).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionBundle {
    pub schema_version: u64,
    pub session: Session,
    pub traces: Vec<TraceSnapshot>,
}

/// Export a session (and its traces) into a portable bundle.
/// Returns None if the session does not exist.
pub fn export_session(api: &PlatformApi, session_id: &str) -> Option<SessionBundle> {
    let session = api.sessions.get(&session_id.to_string())?.clone();
    let traces = session
        .trace_ids
        .iter()
        .filter_map(|tid| api.runtime.get_trace(tid))
        .map(SnapshotEngine::generate_trace_snapshot)
        .collect();
    Some(SessionBundle {
        schema_version: SESSION_BUNDLE_SCHEMA_VERSION,
        session,
        traces,
    })
}

/// Import a bundle into the platform. Replaces any existing session with the
/// same id. Trace snapshots are informational on import (the runtime only
/// holds traces produced locally); the session's memory/goal snapshots carry
/// the durable cognitive state.
pub fn import_session(api: &mut PlatformApi, bundle: SessionBundle) -> Result<(), String> {
    if bundle.schema_version > SESSION_BUNDLE_SCHEMA_VERSION {
        return Err(format!(
            "unsupported bundle schema_version {} (max {})",
            bundle.schema_version, SESSION_BUNDLE_SCHEMA_VERSION
        ));
    }
    api.sessions.insert_session(bundle.session);
    Ok(())
}

/// Serialize a bundle to deterministic JSON bytes.
pub fn bundle_to_json(bundle: &SessionBundle) -> Result<Vec<u8>, String> {
    serde_json::to_vec(bundle).map_err(|e| format!("serialize bundle: {}", e))
}

/// Parse a bundle from JSON bytes.
pub fn bundle_from_json(bytes: &[u8]) -> Result<SessionBundle, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("parse bundle: {}", e))
}

// ── Optional encryption (feature: sync-encryption) ──────────────────────

#[cfg(feature = "sync-encryption")]
pub fn encrypt_bundle(bundle: &SessionBundle, passphrase: &str) -> Result<Vec<u8>, String> {
    use age::secrecy::SecretString;
    use age::Encryptor;
    use std::io::Write;

    let plaintext = bundle_to_json(bundle)?;
    let pass = SecretString::new(passphrase.to_string());
    let encryptor = Encryptor::with_user_passphrase(pass);
    let mut out = Vec::new();
    let mut writer = encryptor
        .wrap_output(&mut out)
        .map_err(|e| format!("encrypt init: {}", e))?;
    writer
        .write_all(&plaintext)
        .map_err(|e| format!("encrypt write: {}", e))?;
    writer
        .finish()
        .map_err(|e| format!("encrypt finish: {}", e))?;
    Ok(out)
}

#[cfg(feature = "sync-encryption")]
pub fn decrypt_bundle(bytes: &[u8], passphrase: &str) -> Result<SessionBundle, String> {
    use age::secrecy::SecretString;
    use age::Decryptor;
    use std::io::Read;

    let pass = SecretString::new(passphrase.to_string());
    let decryptor = Decryptor::new(bytes).map_err(|e| format!("decrypt init: {}", e))?;
    let mut reader = match decryptor {
        Decryptor::Passphrase(d) => d
            .decrypt(&pass, None)
            .map_err(|e| format!("decrypt key: {}", e))?,
        Decryptor::Recipients(_) => {
            return Err("bundle is not passphrase-encrypted".to_string())
        }
    };
    let mut plaintext = Vec::new();
    reader
        .read_to_end(&mut plaintext)
        .map_err(|e| format!("decrypt read: {}", e))?;
    bundle_from_json(&plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_api() -> PlatformApi {
        let mut api = PlatformApi::new();
        api.create_session("s1");
        api.run("find nodes");
        api
    }

    #[test]
    fn test_export_session() {
        let api = make_api();
        let bundle = export_session(&api, "s1").unwrap();
        assert_eq!(bundle.session.id, "s1");
        assert_eq!(bundle.traces.len(), 1);
        assert_eq!(bundle.schema_version, SESSION_BUNDLE_SCHEMA_VERSION);
    }

    #[test]
    fn test_export_nonexistent_session() {
        let api = PlatformApi::new();
        assert!(export_session(&api, "missing").is_none());
    }

    #[test]
    fn test_export_import_roundtrip() {
        let api = make_api();
        let bundle = export_session(&api, "s1").unwrap();

        let mut api2 = PlatformApi::new();
        import_session(&mut api2, bundle).unwrap();

        let snap = api2.external().get_session_snapshot("s1").unwrap();
        assert_eq!(snap.session_id, "s1");
        assert_eq!(snap.trace_count, 1);
    }

    #[test]
    fn test_import_rejects_future_schema() {
        let api = make_api();
        let mut bundle = export_session(&api, "s1").unwrap();
        bundle.schema_version = 999;
        let mut api2 = PlatformApi::new();
        assert!(import_session(&mut api2, bundle).is_err());
    }

    #[test]
    fn test_json_roundtrip_deterministic() {
        let api = make_api();
        let bundle = export_session(&api, "s1").unwrap();
        let first = bundle_to_json(&bundle).unwrap();
        for _ in 0..100 {
            let again = bundle_to_json(&bundle).unwrap();
            assert_eq!(first, again);
        }
        let parsed = bundle_from_json(&first).unwrap();
        // Determinism is asserted on the canonical JSON bytes (TraceSnapshot is
        // not PartialEq), so re-encoding the parsed bundle must be identical.
        assert_eq!(first, bundle_to_json(&parsed).unwrap());
    }

    #[cfg(feature = "sync-encryption")]
    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let api = make_api();
        let bundle = export_session(&api, "s1").unwrap();
        let enc = encrypt_bundle(&bundle, "hunter2").unwrap();
        let dec = decrypt_bundle(&enc, "hunter2").unwrap();
        assert_eq!(bundle_to_json(&bundle).unwrap(), bundle_to_json(&dec).unwrap());
    }
}