//! Permission model for the Control Layer.
//!
//! Three-tier permission system:
//! - ReadOnly: auto-granted, no user interaction needed
//! - UserConfirmed: requires explicit user approval
//! - SystemCritical: requires elevated approval / multi-factor
//!
//! Permissions are never assumed or cached implicitly.
//! Every permission decision is logged as a ControlEvent.

use std::collections::BTreeMap;

/// Permission sensitivity tier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PermissionTier {
    /// File reads, system inspection, web search — auto-granted.
    ReadOnly,
    /// File modifications, app launching, downloads — user must confirm.
    UserConfirmed,
    /// System changes, destructive operations, config overrides.
    SystemCritical,
}

impl PermissionTier {
    pub fn label(&self) -> &'static str {
        match self {
            PermissionTier::ReadOnly => "read_only",
            PermissionTier::UserConfirmed => "user_confirmed",
            PermissionTier::SystemCritical => "system_critical",
        }
    }

    /// Returns true if this tier subsumes `other` (i.e., a grant for this
    /// tier covers all lower tiers).
    pub fn subsumes(&self, other: &PermissionTier) -> bool {
        self >= other
    }
}

/// A single permission grant.
#[derive(Debug, Clone)]
pub struct Permission {
    /// Glob pattern for the resource, e.g. "~/Documents/*".
    pub resource_pattern: String,
    /// The action category this permission applies to.
    pub action_category: String,
    /// The tier at which this permission was granted.
    pub tier: PermissionTier,
    /// Logical sequence number when granted.
    pub granted_at_sequence: u64,
    /// Optional expiry (sequence number after which this permission is invalid).
    pub expires_at_sequence: Option<u64>,
}

/// State of a permission check.
#[derive(Debug, Clone)]
pub enum PermissionState {
    Granted {
        permission_id: String,
        tier: PermissionTier,
    },
    Pending {
        request_id: String,
        tier: PermissionTier,
    },
}

/// Response to a permission request.
#[derive(Debug, Clone)]
pub enum PermissionResponse {
    Granted {
        request_id: String,
        tier: PermissionTier,
    },
    Denied(String),
    Pending {
        request_id: String,
        tier: PermissionTier,
    },
}

/// A permission request awaiting user response.
#[derive(Debug, Clone)]
pub struct PendingRequest {
    pub request_id: String,
    pub resource_pattern: String,
    pub action_category: String,
    pub tier: PermissionTier,
}

#[derive(Debug, Clone)]
pub struct PermissionRequest {
    pub action_category: String,
    pub resource_pattern: String,
    pub required_tier: PermissionTier,
}

impl From<&crate::platform::capability::CapabilityNode> for PermissionRequest {
    fn from(node: &crate::platform::capability::CapabilityNode) -> Self {
        PermissionRequest {
            action_category: node.id.clone(),
            resource_pattern: node.intent_tag.0.clone(),
            required_tier: node.required_permission.clone(),
        }
    }
}

/// The permission manager.
///
/// Owns the grant store and pending requests.
/// All state is deterministic — no system time, no hidden state.
#[derive(Debug)]
pub struct PermissionManager {
    grants: BTreeMap<String, Permission>,
    pending: BTreeMap<String, PendingRequest>,
    sequence_counter: u64,
}

impl PermissionManager {
    pub fn new() -> Self {
        PermissionManager {
            grants: BTreeMap::new(),
            pending: BTreeMap::new(),
            sequence_counter: 0,
        }
    }

    /// Check whether a capability request has permission.
    ///
    /// Returns `Ok(PermissionState::Granted)` if a matching grant exists.
    /// Returns `Ok(PermissionState::Pending)` if a request is already open.
    /// Returns `Err(...)` if no grant exists and no request is pending.
    pub fn check(
        &mut self,
        request: &PermissionRequest,
    ) -> Result<PermissionState, crate::platform::control::DenialReason> {
        // Auto-grant for ReadOnly tier
        if request.required_tier <= PermissionTier::ReadOnly {
            let id = format!("perm_auto_{}", self.sequence_counter);
            self.sequence_counter += 1;
            return Ok(PermissionState::Granted {
                permission_id: id,
                tier: PermissionTier::ReadOnly,
            });
        }

        // Check existing grants (pattern match)
        for grant in self.grants.values() {
            if request.resource_pattern.contains(&grant.resource_pattern)
                || grant.resource_pattern == "*"
                || request.resource_pattern == grant.resource_pattern
            {
                if grant.tier >= request.required_tier {
                    return Ok(PermissionState::Granted {
                        permission_id: grant.action_category.clone(),
                        tier: grant.tier.clone(),
                    });
                }
            }
        }

        // Check if already pending
        for pending_req in self.pending.values() {
            if pending_req.resource_pattern == request.resource_pattern {
                return Ok(PermissionState::Pending {
                    request_id: pending_req.request_id.clone(),
                    tier: pending_req.tier.clone(),
                });
            }
        }

        Err(crate::platform::control::DenialReason::PermissionNotGranted(
            format!("{} on {}", request.action_category, request.resource_pattern),
        ))
    }

    /// Request permission for an action.
    ///
    /// Creates a pending request and returns a response.
    pub fn request(
        &mut self,
        request: &PermissionRequest,
    ) -> PermissionResponse {
        // Auto-grant ReadOnly
        if request.required_tier <= PermissionTier::ReadOnly {
            let id = format!("perm_auto_{}", self.sequence_counter);
            self.sequence_counter += 1;
            return PermissionResponse::Granted {
                request_id: id,
                tier: PermissionTier::ReadOnly,
            };
        }

        let request_id = format!("perm_req_{}", self.sequence_counter);
        self.sequence_counter += 1;

        self.pending.insert(
            request_id.clone(),
            PendingRequest {
                request_id: request_id.clone(),
                resource_pattern: request.resource_pattern.clone(),
                action_category: request.action_category.clone(),
                tier: request.required_tier.clone(),
            },
        );

        PermissionResponse::Pending {
            request_id,
            tier: request.required_tier.clone(),
        }
    }

    /// Grant a pending permission request.
    pub fn grant(&mut self, request_id: &str) {
        if let Some(pending) = self.pending.remove(request_id) {
            let id = format!("perm_{}", self.sequence_counter);
            self.sequence_counter += 1;
            self.grants.insert(
                id,
                Permission {
                    resource_pattern: pending.resource_pattern,
                    action_category: pending.action_category,
                    tier: pending.tier,
                    granted_at_sequence: self.sequence_counter,
                    expires_at_sequence: None,
                },
            );
        }
    }

    /// Deny a pending permission request.
    pub fn deny(&mut self, request_id: &str) {
        self.pending.remove(request_id);
    }

    /// List all active grants.
    pub fn list_grants(&self) -> Vec<&Permission> {
        self.grants.values().collect()
    }

    /// List all pending requests.
    pub fn list_pending(&self) -> Vec<&PendingRequest> {
        self.pending.values().collect()
    }

    /// Revoke a previously granted permission.
    pub fn revoke(&mut self, permission_id: &str) {
        self.grants.remove(permission_id);
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}
