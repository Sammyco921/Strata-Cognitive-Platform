use serde::{Deserialize, Serialize};

/// Configuration for the Strata Platform HTTP service.
/// All fields are deterministic and serializable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub host: String,
    pub port: u16,
    pub read_only: bool,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        ServiceConfig {
            host: "127.0.0.1".to_string(),
            port: 8080,
            read_only: true,
        }
    }
}

/// Request body for the POST /chat endpoint.
#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub input: String,
}
