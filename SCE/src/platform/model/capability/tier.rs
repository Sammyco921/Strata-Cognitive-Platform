use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CapabilityTier {
    Light,
    Medium,
    Heavy,
}

impl CapabilityTier {
    pub fn label(&self) -> &'static str {
        match self {
            CapabilityTier::Light => "light",
            CapabilityTier::Medium => "medium",
            CapabilityTier::Heavy => "heavy",
        }
    }

    pub fn escalate(&self) -> CapabilityTier {
        match self {
            CapabilityTier::Light => CapabilityTier::Medium,
            CapabilityTier::Medium => CapabilityTier::Heavy,
            CapabilityTier::Heavy => CapabilityTier::Heavy,
        }
    }

    pub fn deescalate(&self) -> CapabilityTier {
        match self {
            CapabilityTier::Light => CapabilityTier::Light,
            CapabilityTier::Medium => CapabilityTier::Light,
            CapabilityTier::Heavy => CapabilityTier::Medium,
        }
    }

    pub fn all() -> Vec<CapabilityTier> {
        vec![
            CapabilityTier::Light,
            CapabilityTier::Medium,
            CapabilityTier::Heavy,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_ordering() {
        assert!(CapabilityTier::Light < CapabilityTier::Medium);
        assert!(CapabilityTier::Medium < CapabilityTier::Heavy);
    }

    #[test]
    fn test_escalate() {
        assert_eq!(CapabilityTier::Light.escalate(), CapabilityTier::Medium);
        assert_eq!(CapabilityTier::Medium.escalate(), CapabilityTier::Heavy);
        assert_eq!(CapabilityTier::Heavy.escalate(), CapabilityTier::Heavy);
    }

    #[test]
    fn test_deescalate() {
        assert_eq!(CapabilityTier::Light.deescalate(), CapabilityTier::Light);
        assert_eq!(CapabilityTier::Medium.deescalate(), CapabilityTier::Light);
        assert_eq!(CapabilityTier::Heavy.deescalate(), CapabilityTier::Medium);
    }

    #[test]
    fn test_label() {
        assert_eq!(CapabilityTier::Light.label(), "light");
        assert_eq!(CapabilityTier::Medium.label(), "medium");
        assert_eq!(CapabilityTier::Heavy.label(), "heavy");
    }

    #[test]
    fn test_all_returns_three() {
        assert_eq!(CapabilityTier::all().len(), 3);
    }
}
