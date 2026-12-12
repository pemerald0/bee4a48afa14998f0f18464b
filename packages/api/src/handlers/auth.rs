use axum::{
    body::Bytes,
    http::header::{HeaderMap, CONTENT_TYPE},
    response::IntoResponse,
    Extension, Json,
};
use axum_extra::extract::cookie::CookieJar;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};

use crate::account_phone::normalize_phone_number;
use crate::app_state::AppState;
use crate::domain::UserInfo;
use crate::error::AppError;
use crate::session_security::{
    access_cookie, access_removal_cookie, login_rate_limit_key, refresh_cookie,
    refresh_removal_cookie, resolve_active_session, AuthRateLimiter, SessionValidationError,
};

static LOGIN_RATE_LIMITER: Lazy<AuthRateLimiter> = Lazy::new(AuthRateLimiter::default);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthenticatedUser {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
    pub school_id: Option<String>,
    pub exp: usize,
}

impl AuthenticatedUser {
    pub fn user_id(&self) -> &str {
        &self.id
    }
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub user: UserInfo,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub email: String,
    pub role: String,
    pub school_id: Option<String>,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Deserialize)]
struct PasswordGrantResponse {
    access_token: String,
    refresh_token: Option<String>,
}

/// Login handler that sets an HttpOnly cookie session after both Supabase token
/// validation and canonical active-account validation in PostgreSQL.
pub async fn login_handler(
    Extension(state): Extension<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    body: Bytes,
) -> Result<axum::response::Response, (axum::http::StatusCode, String)> {
    use axum::http::StatusCode;
    use axum::response::Redirect;

    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let is_form_submission = content_type.contains("application/x-www-form-urlencoded");

    let request: LoginRequest = if is_form_submission {
        serde_urlencoded::from_bytes(&body)
            .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid login request".to_string()))?
    } else {
        serde_json::from_slice(&body)
            .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid login request".to_string()))?
    };

    let supplied = request.email.trim();
    if supplied.is_empty() || request.password.is_empty() || request.password.len() > 1024 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Sign-in and password are required".to_string(),
        ));
    }

    let (alias, phone) = match login_alias(supplied) {
        Some(alias) => alias,
        None => return Err(invalid_credentials()),
    };
    // Use the existing bucket for malformed/unknown attempts; known email and
    // phone aliases share a single account budget rather than doubling it.
    let alias_key = login_rate_limit_key(IpAddr::V4(Ipv4Addr::UNSPECIFIED), &alias);
    check_login_limit(&alias_key).await?;
    let (account_id, provider_email) = match account_for_alias(&state, &alias, phone).await? {
        Some(account) => account,
        None => {
            LOGIN_RATE_LIMITER.record_failure(alias_key).await;
            return Err(invalid_credentials());
        }
    };
    let rate_key = account_rate_key(account_id);
    check_login_limit(&rate_key).await?;
    let setup = crate::first_login::begin_if_pending(
        &state,
        account_id,
        &request.password,
        jar.clone(),
        is_form_submission,
    )
    .await;
    match setup {
        Ok(Some(response)) => {
            LOGIN_RATE_LIMITER.clear(&rate_key).await;
            LOGIN_RATE_LIMITER.clear(&alias_key).await;
            return Ok(response);
        }
        Ok(None) => {}
        Err(error) => {
            if error.0 == StatusCode::UNAUTHORIZED {
                LOGIN_RATE_LIMITER.record_failure(rate_key).await;
                return Err(invalid_credentials());
            }
            return Err(error);
        }
    }

    let config = &state.supabase_config;
    let url = format!(
        "{}/auth/v1/token?grant_type=password",
        config.url.trim_end_matches('/')
    );

    let response = state
        .services
        .http_client
        .post(&url)
        .header("apikey", &config.publishable_key)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .json(&serde_json::json!({
            "email": provider_email,
            "password": request.password,
        }))
        .send()
        .await
        .map_err(|error| {
            tracing::error!(%error, "Supabase login request failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Authentication service unavailable".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        LOGIN_RATE_LIMITER.record_failure(rate_key).await;
        tracing::warn!(%status, "Supabase rejected login credentials");
        return Err(invalid_credentials());
    }

    let grant = response
        .json::<PasswordGrantResponse>()
        .await
        .map_err(|error| {
            tracing::error!(%error, "Supabase returned an invalid login response");
            (
                StatusCode::BAD_GATEWAY,
                "Authentication service unavailable".to_string(),
            )
        })?;

    let user_info = match verify_and_get_user(&state, &grant.access_token).await {
        Ok(user) => user,
        Err(SessionValidationError::AccountUnavailable) => {
            LOGIN_RATE_LIMITER.record_failure(rate_key).await;
            return Err(invalid_credentials());
        }
        Err(SessionValidationError::DependencyUnavailable) => {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                "Authentication service unavailable".to_string(),
            ));
        }
    };

    if user_info.id != account_id.to_string() {
        LOGIN_RATE_LIMITER.record_failure(rate_key).await;
        return Err(invalid_credentials());
    }
    LOGIN_RATE_LIMITER.clear(&rate_key).await;
    LOGIN_RATE_LIMITER.clear(&alias_key).await;

    let mut jar = jar
        .add(access_cookie(grant.access_token))
        .add(crate::first_login::setup_removal_cookie());
    if let Some(refresh_token_value) = grant.refresh_token.filter(|value| !value.is_empty()) {
        jar = jar.add(refresh_cookie(refresh_token_value));
    }

    tracing::info!(user_id = %user_info.id, role = %user_info.role, "User logged in");

    let no_cache = [(axum::http::header::CACHE_CONTROL, "no-store")];
    if is_form_submission {
        Ok((jar, no_cache, Redirect::to("/dashboard")).into_response())
    } else {
        Ok((jar, no_cache, Json(LoginResponse { user: user_info })).into_response())
    }
}

type AuthFailure = (axum::http::StatusCode, String);

fn invalid_credentials() -> AuthFailure {
    (
        axum::http::StatusCode::UNAUTHORIZED,
        "Invalid sign-in or password".into(),
    )
}

fn auth_unavailable() -> AuthFailure {
    (
        axum::http::StatusCode::SERVICE_UNAVAILABLE,
        "Authentication service unavailable".into(),
    )
}

fn account_rate_key(account_id: uuid::Uuid) -> String {
    login_rate_limit_key(IpAddr::V4(Ipv4Addr::UNSPECIFIED), &account_id.to_string())
}

async fn check_login_limit(key: &str) -> Result<(), AuthFailure> {
    LOGIN_RATE_LIMITER.check(key).await.map_err(|limit| {
        tracing::warn!(
            retry_after_seconds = limit.retry_after_seconds,
            "Login rate limit exceeded"
        );
        (
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts. Try again later.".into(),
        )
    })
}

fn login_alias(supplied: &str) -> Option<(String, bool)> {
    if supplied.contains('@') {
        let normalized = supplied.trim().to_ascii_lowercase();
        return (normalized.len() <= 320 && !normalized.chars().any(char::is_whitespace))
            .then_some((normalized, false));
    }
    normalize_phone_number(supplied).map(|number| (number, true))
}

async fn account_for_alias(
    state: &AppState,
    alias: &str,
    phone: bool,
) -> Result<Option<(uuid::Uuid, String)>, AuthFailure> {
    let rows = sqlx::query_as::<_, (uuid::Uuid, String)>(
        "SELECT user_id, provider_email FROM public.edutalent_resolve_login_alias($1, $2)",
    )
    .bind(alias)
    .bind(phone)
    .fetch_all(&*state.services.raw_pool)
    .await
    .map_err(|_| auth_unavailable())?;
    // Duplicates must fail closed, even before the uniqueness migration.
    Ok(match rows.as_slice() {
        [row] => Some(row.clone()),
        _ => None,
    })
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

/// Rotation requires the owner's password as well as a canonical session.
pub(crate) async fn enroll_recovery_code(
    state: &AppState,
    user: &UserInfo,
    password: &str,
    digest: Vec<u8>,
) -> Result<(), AuthFailure> {
    if password.is_empty() || password.len() > 1024 {
        return Err(invalid_credentials());
    }
    let id = uuid::Uuid::parse_str(&user.id).map_err(|_| invalid_credentials())?;
    let key = account_rate_key(id);
    check_login_limit(&key).await?;
    let (_, email) = account_for_alias(state, &user.email.to_ascii_lowercase(), false)
        .await?
        .filter(|(candidate, _)| *candidate == id)
        .ok_or_else(invalid_credentials)?;
    let config = &state.supabase_config;
    let url = format!(
        "{}/auth/v1/token?grant_type=password",
        config.url.trim_end_matches('/')
    );
    let response = state
        .services
        .http_client
        .post(url)
        .header("apikey", &config.publishable_key)
        .json(&serde_json::json!({"email":email,"password":password}))
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|_| auth_unavailable())?;
    if !response.status().is_success() {
        if response.status().is_server_error() {
            return Err(auth_unavailable());
        }
        LOGIN_RATE_LIMITER.record_failure(key).await;
        return Err(invalid_credentials());
    }
    let grant = response
        .json::<PasswordGrantResponse>()
        .await
        .map_err(|_| auth_unavailable())?;
    let verified = verify_and_get_user(state, &grant.access_token)
        .await
        .map_err(|_| invalid_credentials())?;
    if verified.id != user.id {
        return Err(invalid_credentials());
    }
    let enrolled = sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_enroll($1,$2)")
        .bind(id)
        .bind(digest)
        .fetch_one(&*state.services.raw_pool)
        .await
        .map_err(|_| auth_unavailable())?;
    if !enrolled {
        return Err(invalid_credentials());
    }
    LOGIN_RATE_LIMITER.clear(&key).await;
    tracing::info!(user_id = %id, "Recovery code rotated");
    Ok(())
}

/// Reauthenticate the canonical user for a password-only change. Profile approval
/// is not involved, and the fresh verification token is never returned to the browser.
pub async fn change_password_handler(
    Extension(state): Extension<AppState>,
    Extension(user): Extension<UserInfo>,
    jar: CookieJar,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<axum::response::Response, AuthFailure> {
    use axum::http::StatusCode;

    if request.current_password.is_empty()
        || request.current_password.len() > 1024
        || request.current_password == request.new_password
        || !crate::first_login::password_is_allowed(&request.new_password)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Use a different password that meets the requirements".into(),
        ));
    }
    let account_id = uuid::Uuid::parse_str(&user.id).map_err(|_| invalid_credentials())?;
    let rate_key = account_rate_key(account_id);
    check_login_limit(&rate_key).await?;
    let (canonical_id, provider_email) =
        account_for_alias(&state, &user.email.to_ascii_lowercase(), false)
            .await?
            .ok_or_else(invalid_credentials)?;
    if canonical_id != account_id {
        return Err(invalid_credentials());
    }

    let config = &state.supabase_config;
    let auth_url = format!("{}/auth/v1", config.url.trim_end_matches('/'));
    let http = &state.services.http_client;
    let response = http
        .post(format!("{auth_url}/token?grant_type=password"))
        .header("apikey", &config.publishable_key)
        .json(&serde_json::json!({ "email": provider_email, "password": request.current_password }))
        .send()
        .await
        .map_err(|_| auth_unavailable())?;
    if !response.status().is_success() {
        if response.status().is_server_error() {
            return Err(auth_unavailable());
        }
        LOGIN_RATE_LIMITER.record_failure(rate_key).await;
        return Err(invalid_credentials());
    }
    let grant = response
        .json::<PasswordGrantResponse>()
        .await
        .map_err(|_| auth_unavailable())?;
    let verified = verify_and_get_user(&state, &grant.access_token)
        .await
        .map_err(|error| match error {
            SessionValidationError::AccountUnavailable => invalid_credentials(),
            SessionValidationError::DependencyUnavailable => auth_unavailable(),
        })?;
    if verified.id != user.id {
        return Err(invalid_credentials());
    }

    // Use the self-service provider API with this freshly issued, identity-bound
    // token instead of elevating the request to a service-role reset.
    let result = http
        .put(format!("{auth_url}/user"))
        .header("apikey", &config.publishable_key)
        .bearer_auth(&grant.access_token)
        .json(&serde_json::json!({ "password": request.new_password }))
        .send()
        .await
        .map_err(|_| auth_unavailable())?;
    if !result.status().is_success() {
        return Err(if result.status().is_server_error() {
            auth_unavailable()
        } else {
            (
                StatusCode::BAD_REQUEST,
                "The authentication provider rejected the new password".into(),
            )
        });
    }
    // A provider password update invalidates prior refresh sessions according to
    // provider policy. Request global signout as well, then clear this browser.
    let revoked = http
        .post(format!("{auth_url}/logout?scope=global"))
        .header("apikey", &config.publishable_key)
        .bearer_auth(&grant.access_token)
        .send()
        .await
        .is_ok_and(|response| response.status().is_success());
    if !revoked {
        tracing::warn!("Additional provider sign-out could not be confirmed after password change");
    }
    LOGIN_RATE_LIMITER.clear(&rate_key).await;
    let jar = jar
        .add(access_removal_cookie())
        .add(refresh_removal_cookie());
    Ok((
        jar,
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        StatusCode::NO_CONTENT,
    )
        .into_response())
}

pub async fn logout_handler(jar: CookieJar) -> impl IntoResponse {
    let jar = jar
        .add(access_removal_cookie())
        .add(refresh_removal_cookie())
        .add(crate::first_login::setup_removal_cookie());
    (jar, Json(serde_json::json!({"message": "Logged out"})))
}

async fn verify_and_get_user(
    state: &AppState,
    token: &str,
) -> Result<UserInfo, SessionValidationError> {
    let claims = state
        .services
        .supabase_service
        .validate_jwt_token(token)
        .await
        .map_err(map_token_validation_error)?;
    let (user_id, _) = state
        .services
        .supabase_service
        .extract_user_from_token(&claims)
        .map_err(map_token_validation_error)?;
    crate::password_recovery::session_current(
        state,
        &user_id,
        claims.get("iat").and_then(serde_json::Value::as_i64),
    )
    .await?;
    resolve_active_session(state, &user_id)
        .await
        .map(|session| session.user)
}

fn map_token_validation_error(error: AppError) -> SessionValidationError {
    match error {
        AppError::Unauthorized(_) | AppError::Authentication(_) | AppError::Jwt(_) => {
            SessionValidationError::AccountUnavailable
        }
        _ => SessionValidationError::DependencyUnavailable,
    }
}
