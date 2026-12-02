use crate::platform::model::capability::tier::CapabilityTier;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ContextWindowClass {
    Small,
    Medium,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CapabilityProfile {
    pub tier: CapabilityTier,
    pub latency_budget_ms: u64,
    pub reasoning_depth: u8,
    pub tool_support: bool,
    pub context_window_class: ContextWindowClass,
    pub downgrade_allowed: bool,
}

impl CapabilityProfile {
    pub fn light() -> Self {
        CapabilityProfile {
            tier: CapabilityTier::Light,
            latency_budget_ms: 100,
            reasoning_depth: 3,
            tool_support: false,
            context_window_class: ContextWindowClass::Small,
            downgrade_allowed: false,
        }
    }

    pub fn medium() -> Self {
        CapabilityProfile {
            tier: CapabilityTier::Medium,
            latency_budget_ms: 500,
            reasoning_depth: 5,
            tool_support: true,
            context_window_class: ContextWindowClass::Medium,
            downgrade_allowed: true,
        }
    }

    pub fn heavy() -> Self {
        CapabilityProfile {
            tier: CapabilityTier::Heavy,
            latency_budget_ms: 2000,
            reasoning_depth: 9,
            tool_support: true,
            context_window_class: ContextWindowClass::Large,
            downgrade_allowed: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_light_profile() {
        let p = CapabilityProfile::light();
        assert_eq!(p.tier, CapabilityTier::Light);
        assert!(!p.tool_support);
        assert!(!p.downgrade_allowed);
    }

    #[test]
    fn test_medium_profile() {
        let p = CapabilityProfile::medium();
        assert_eq!(p.tier, CapabilityTier::Medium);
        assert!(p.tool_support);
        assert!(p.downgrade_allowed);
    }

    #[test]
    fn test_heavy_profile() {
        let p = CapabilityProfile::heavy();
        assert_eq!(p.tier, CapabilityTier::Heavy);
        assert!(p.tool_support);
        assert_eq!(p.reasoning_depth, 9);
    }
}
