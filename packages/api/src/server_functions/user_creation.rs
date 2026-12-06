//! Server functions for creating users with validation

#[cfg(feature = "server")]
use crate::app_state::{extract_server_state, AppState};
#[cfg(feature = "server")]
use crate::services::supabase_auth::SupabaseAdminService;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

/// Response for user creation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserCreationResponse {
    pub success: bool,
    pub message: String,
    pub user_id: Option<String>,
    pub temporary_password: Option<String>,
    pub password_expiry: Option<String>,
    pub supabase_id: Option<String>,
    pub errors: Vec<String>,
}

/// Create a new student with validation
#[server(endpoint = "user_creation/create_student")]
pub async fn create_student_with_validation(
    name: String,
    email: String,
    school_id: String,
    role_id: String,
    parent_id: Option<String>,
    talent_profile_ref: Option<String>,
) -> Result<UserCreationResponse, ServerFnError> {
    Err(ServerFnError::new(
        "Endpoint unavailable; use school user provisioning",
    ))
}

/// Create a new teacher with validation
#[server(endpoint = "user_creation/create_teacher")]
pub async fn create_teacher_with_validation(
    name: String,
    email: String,
    school_id: String,
    role_id: String,
    subject: Option<String>,
) -> Result<UserCreationResponse, ServerFnError> {
    Err(ServerFnError::new(
        "Endpoint unavailable; use school user provisioning",
    ))
}

/// Create a new parent with validation
#[server(endpoint = "user_creation/create_parent")]
pub async fn create_parent_with_validation(
    name: String,
    email: String,
    school_id: String,
    role_id: String,
) -> Result<UserCreationResponse, ServerFnError> {
    Err(ServerFnError::new(
        "Endpoint unavailable; use school user provisioning",
    ))
}

/// Authentication request/response for JWT validation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthValidationRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthValidationResponse {
    pub success: bool,
    pub message: String,
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub errors: Vec<String>,
}

/// Validate JWT token and extract user information
#[server(endpoint = "user_creation/validate_auth")]
pub async fn validate_jwt_token(
    request: AuthValidationRequest,
) -> Result<AuthValidationResponse, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let app_state: AppState = extract_server_state()?;
        let supabase_service = SupabaseAdminService::new(app_state.supabase_config.clone());

        match supabase_service
            .validate_and_extract_user(&request.token)
            .await
        {
            Ok((user_id, email)) => Ok(AuthValidationResponse {
                success: true,
                message: "Token is valid".to_string(),
                user_id: Some(user_id),
                email: Some(email),
                errors: vec![],
            }),
            Err(e) => Ok(AuthValidationResponse {
                success: false,
                message: format!("Invalid token: {}", e),
                user_id: None,
                email: None,
                errors: vec![e.to_string()],
            }),
        }
    }

    #[cfg(not(feature = "server"))]
    {
        // Client-side stub - this should never be called on the client
        Err(ServerFnError::new(
            "This function can only be called on the server",
        ))
    }
}

/// Password reset request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetResponse {
    pub success: bool,
    pub message: String,
    pub errors: Vec<String>,
}

/// Send password reset email
#[server(endpoint = "user_creation/send_password_reset")]
pub async fn send_password_reset(
    request: PasswordResetRequest,
) -> Result<PasswordResetResponse, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let app_state: AppState = extract_server_state()?;
        let supabase_service = SupabaseAdminService::new(app_state.supabase_config.clone());

        match supabase_service.send_password_reset(&request.email).await {
            Ok(_) => Ok(PasswordResetResponse {
                success: true,
                message: "Password reset email sent successfully".to_string(),
                errors: vec![],
            }),
            Err(e) => Ok(PasswordResetResponse {
                success: false,
                message: format!("Failed to send password reset email: {}", e),
                errors: vec![e.to_string()],
            }),
        }
    }

    #[cfg(not(feature = "server"))]
    {
        // Client-side stub - this should never be called on the client
        Err(ServerFnError::new(
            "This function can only be called on the server",
        ))
    }
}
