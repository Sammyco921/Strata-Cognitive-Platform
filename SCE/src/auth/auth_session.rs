#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub device_id: String,
    pub platform: String,
    pub app_version: String,
}

impl DeviceInfo {
    pub fn local() -> Self {
        DeviceInfo {
            device_id: "local_device".to_string(),
            platform: "macOS".to_string(),
            app_version: "1.0.0".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub session_id: String,
    pub user_id: String,
    pub created_at: u64,
    pub expires_at: u64,
    pub active: bool,
    pub device_info: DeviceInfo,
}

impl AuthSession {
    pub fn is_expired(&self, current_time: u64) -> bool {
        current_time > self.expires_at || !self.active
    }

    pub fn belongs_to(&self, user_id: &str) -> bool {
        self.user_id == user_id
    }
}

pub fn generate_session_id(user_id: &str, timestamp: u64) -> String {
    format!("sess_{}_{}", user_id, timestamp)
}

pub fn default_session_duration_secs() -> u64 {
    86400
}
