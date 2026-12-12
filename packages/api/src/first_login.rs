//! Password setup exchanges a one-time slip for a short-lived capability, never
//! for an authenticated session. Neither secret is persisted in plaintext.
use axum::{
    extract::Extension,
    http::{header::CACHE_CONTROL, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;
use uuid::Uuid;

use crate::{
    app_state::AppState,
    domain::UserId,
    session_security::{access_removal_cookie, refresh_removal_cookie},
};

const SETUP_COOKIE: &str = "__Secure-edu_first_login";
const SETUP_PATH: &str = "/api/auth/first-login";
const SETUP_MINUTES: i64 = 15;
type LoginError = (StatusCode, String);

pub(crate) fn digest_secret(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

pub(crate) fn new_secret() -> String {
    format!(
        "Et!{}{}9a",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

fn setup_cookie(value: String, valid: bool) -> Cookie<'static> {
    let mut cookie = Cookie::new(SETUP_COOKIE, value);
    cookie.set_http_only(true);
    cookie.set_secure(true);
    cookie.set_same_site(SameSite::Strict);
    cookie.set_path(SETUP_PATH);
    cookie.set_max_age(time::Duration::minutes(if valid {
        SETUP_MINUTES
    } else {
        0
    }));
    cookie
}

pub fn setup_removal_cookie() -> Cookie<'static> {
    setup_cookie(String::new(), false)
}

fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(crate) fn no_store_server_function() {
    if let Some(ctx) = dioxus::fullstack::FullstackContext::current() {
        ctx.add_response_header(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
}

fn unavailable(error: sqlx::Error) -> LoginError {
    tracing::warn!(code = ?error.as_database_error().and_then(|e| e.code()), "first login repository unavailable");
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "Authentication service unavailable".into(),
    )
}

fn unauthorized() -> LoginError {
    (
        StatusCode::UNAUTHORIZED,
        "Invalid sign-in credentials".into(),
    )
}

pub async fn begin_if_pending(
    state: &AppState,
    user_id: Uuid,
    supplied: &str,
    jar: CookieJar,
    is_form_submission: bool,
) -> Result<Option<Response>, LoginError> {
    let setup_secret = new_secret();
    let result = sqlx::query_scalar::<_, i32>("SELECT public.first_login_begin($1,$2,$3)")
        .bind(user_id)
        .bind(digest_secret(supplied))
        .bind(digest_secret(&setup_secret))
        .fetch_one(&*state.services.raw_pool)
        .await
        .map_err(unavailable)?;
    match result {
        0 => Ok(None),
        2 => {
            let jar = jar
                .add(access_removal_cookie())
                .add(refresh_removal_cookie())
                .add(setup_cookie(setup_secret, true));
            let response = if is_form_submission {
                (jar, Redirect::to("/?setup=1")).into_response()
            } else {
                (
                    StatusCode::ACCEPTED,
                    jar,
                    Json(serde_json::json!({"setup_required":true})),
                )
                    .into_response()
            };
            Ok(Some(no_store(response)))
        }
        _ => Err(unauthorized()),
    }
}

pub async fn first_login_status(Extension(state): Extension<AppState>, jar: CookieJar) -> Response {
    let setup_not_required = || Json(serde_json::json!({"setup_required":false}));
    let Some(cookie) = jar.get(SETUP_COOKIE) else {
        return no_store(setup_not_required().into_response());
    };
    match sqlx::query_scalar::<_, bool>("SELECT public.first_login_setup_exists($1)")
        .bind(digest_secret(cookie.value()))
        .fetch_one(&*state.services.raw_pool)
        .await
    {
        Ok(true) => no_store(StatusCode::NO_CONTENT.into_response()),
        Ok(false) => {
            no_store((jar.add(setup_removal_cookie()), setup_not_required()).into_response())
        }
        Err(error) => no_store(unavailable(error).into_response()),
    }
}

#[derive(Deserialize)]
pub struct CompleteFirstLogin {
    new_password: String,
    #[serde(default)]
    save_recovery_code: bool,
}

pub(crate) fn password_is_allowed(password: &str) -> bool {
    password.chars().count() >= 12
        && password.len() <= 72
        && !password.trim().is_empty()
        && !password.chars().any(char::is_control)
}

async fn complete(
    state: &AppState,
    setup_value: &str,
    new_password: &str,
    save_recovery_code: bool,
) -> Result<Option<String>, LoginError> {
    if !password_is_allowed(new_password) {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "Choose a new password of at least 12 characters and at most 72 bytes".into(),
        ));
    }
    let setup_digest = digest_secret(setup_value);
    let mut tx = state.services.raw_pool.begin().await.map_err(unavailable)?;
    let user_id =
        sqlx::query_scalar::<_, Option<Uuid>>("SELECT public.first_login_lock_setup($1,$2)")
            .bind(&setup_digest)
            .bind(digest_secret(new_password))
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?;
    let Some(user_id) = user_id else {
        let still_active =
            sqlx::query_scalar::<_, bool>("SELECT public.first_login_setup_exists($1)")
                .bind(&setup_digest)
                .fetch_one(&mut *tx)
                .await
                .map_err(unavailable)?;
        return Err(if still_active {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Choose a different new password".into(),
            )
        } else {
            unauthorized()
        });
    };
    // Keep the exact credential row locked across the bounded provider write.
    // If the provider or SQL fails, the app never sees a claimed account.
    let provider = &state.services.supabase_service;
    let user = UserId::from(user_id);
    tokio::time::timeout(
        Duration::from_secs(8),
        provider.update_user_password(&user, new_password),
    )
    .await
    .map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Password setup unavailable".into(),
        )
    })?
    .map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Password setup unavailable".into(),
        )
    })?;
    let consumed = sqlx::query_scalar::<_, bool>("SELECT public.first_login_finish($1,$2)")
        .bind(user_id)
        .bind(&setup_digest)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
    if !consumed {
        return Err(unauthorized());
    }
    let recovery_code = if save_recovery_code {
        let code = crate::password_recovery::new_backup_code();
        let enrolled = sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_enroll($1,$2)")
            .bind(user_id)
            .bind(digest_secret(&code))
            .fetch_one(&mut *tx)
            .await
            .map_err(unavailable)?;
        if !enrolled {
            return Err(unauthorized());
        }
        Some(code)
    } else {
        None
    };
    tx.commit().await.map_err(unavailable)?;
    Ok(recovery_code)
}

pub async fn complete_first_login(
    Extension(state): Extension<AppState>,
    jar: CookieJar,
    Json(request): Json<CompleteFirstLogin>,
) -> Response {
    let Some(cookie) = jar.get(SETUP_COOKIE) else {
        return no_store(unauthorized().into_response());
    };
    match complete(
        &state,
        cookie.value(),
        &request.new_password,
        request.save_recovery_code,
    )
    .await
    {
        Ok(code) => {
            let jar = jar
                .add(setup_removal_cookie())
                .add(access_removal_cookie())
                .add(refresh_removal_cookie());
            match code {
                Some(code) => {
                    no_store((jar, Json(serde_json::json!({"recovery_code":code}))).into_response())
                }
                None => no_store((jar, StatusCode::NO_CONTENT).into_response()),
            }
        }
        Err(error) => no_store(error.into_response()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_cookie_cannot_be_used_as_a_dashboard_session() {
        let cookie = setup_cookie(new_secret(), true);
        assert_eq!(cookie.path(), Some(SETUP_PATH));
        assert_eq!(cookie.http_only(), Some(true));
        assert_eq!(cookie.secure(), Some(true));
        assert_eq!(cookie.same_site(), Some(SameSite::Strict));
        assert_eq!(setup_removal_cookie().path(), cookie.path());
    }

    #[test]
    fn secrets_are_independent_and_have_finite_password_policy() {
        let first = new_secret();
        let second = new_secret();
        assert_ne!(digest_secret(&first), digest_secret(&second));
        assert_eq!(digest_secret(&first).len(), 32);
        assert!(password_is_allowed(&first));
        assert!(!password_is_allowed("short"));
        assert!(!password_is_allowed(&" ".repeat(12)));
        assert!(!password_is_allowed(&"آ".repeat(40)));
    }
}
