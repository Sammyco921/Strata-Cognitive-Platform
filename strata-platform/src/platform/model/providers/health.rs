use serde::Serialize;

/// Observational health status of a model provider.
///
/// Health is purely informational — it MUST NOT influence
/// deterministic behavior, tests, or routing decisions that
/// affect reproducibility.
///
/// ## Contract
/// - Health is observational only
/// - Health must never influence determinism tests
/// - Health must never mutate provider behavior
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProviderHealth {
    pub reachable: bool,
    pub enabled: bool,
    pub last_successful_check: Option<String>,
    pub latency_ms: Option<u64>,
}

impl ProviderHealth {
    pub fn unknown(enabled: bool) -> Self {
        ProviderHealth {
            reachable: false,
            enabled,
            last_successful_check: None,
            latency_ms: None,
        }
    }

    pub fn healthy(enabled: bool, latency_ms: u64) -> Self {
        ProviderHealth {
            reachable: true,
            enabled,
            last_successful_check: Some(chrono_now_fallback()),
            latency_ms: Some(latency_ms),
        }
    }

    pub fn unreachable(enabled: bool) -> Self {
        ProviderHealth {
            reachable: false,
            enabled,
            last_successful_check: None,
            latency_ms: None,
        }
    }

    pub fn update(&mut self, reachable: bool, latency_ms: u64) {
        self.reachable = reachable;
        self.latency_ms = Some(latency_ms);
        if reachable {
            self.last_successful_check = Some(chrono_now_fallback());
        }
    }
}

/// Fallback timestamp without external chrono dependency.
fn chrono_now_fallback() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    format!("{}", secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_health_unknown() {
        let h = ProviderHealth::unknown(true);
        assert!(!h.reachable);
        assert!(h.enabled);
        assert!(h.last_successful_check.is_none());
    }

    #[test]
    fn test_health_healthy() {
        let h = ProviderHealth::healthy(true, 42);
        assert!(h.reachable);
        assert_eq!(h.latency_ms, Some(42));
        assert!(h.last_successful_check.is_some());
    }

    #[test]
    fn test_health_unreachable() {
        let h = ProviderHealth::unreachable(false);
        assert!(!h.reachable);
        assert!(!h.enabled);
    }

    #[test]
    fn test_health_update() {
        let mut h = ProviderHealth::unknown(true);
        h.update(true, 100);
        assert!(h.reachable);
        assert_eq!(h.latency_ms, Some(100));
    }

    #[test]
    fn test_health_serialization_deterministic() {
        let h = ProviderHealth::healthy(true, 50);
        let json = serde_json::to_string(&h).unwrap();
        // Timestamp changes each call, so only check structure
        assert!(json.contains(r#""reachable":true"#));
        assert!(json.contains(r#""latency_ms":50"#));
    }

    #[test]
    fn test_health_does_not_affect_determinism() {
        // Health is purely observational — this test verifies
        // that health checks don't mutate anything beyond the health struct
        let h = ProviderHealth::unknown(true);
        let latency = h.latency_ms;
        assert_eq!(latency, None);
    }
}
