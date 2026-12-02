#[derive(Debug, Clone, PartialEq)]
pub enum UserRole {
    Owner,
    Admin,
    User,
    ReadOnly,
}

impl UserRole {
    pub fn label(&self) -> &'static str {
        match self {
            UserRole::Owner => "owner",
            UserRole::Admin => "admin",
            UserRole::User => "user",
            UserRole::ReadOnly => "read_only",
        }
    }

    pub fn can_execute(&self) -> bool {
        matches!(self, UserRole::Owner | UserRole::Admin | UserRole::User)
    }
}

#[derive(Debug, Clone)]
pub struct UserIdentity {
    pub user_id: String,
    pub display_name: String,
    pub email: Option<String>,
    pub created_at: u64,
    pub role: UserRole,
}

impl UserIdentity {
    pub fn new(
        user_id: String,
        display_name: String,
        email: Option<String>,
        role: UserRole,
        created_at: u64,
    ) -> Self {
        UserIdentity {
            user_id,
            display_name,
            email,
            created_at,
            role,
        }
    }

    pub fn is_owner(&self) -> bool {
        self.role == UserRole::Owner
    }

    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }
}
