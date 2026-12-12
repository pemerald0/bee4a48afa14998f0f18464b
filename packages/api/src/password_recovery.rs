//! Recovery proofs never mint a login session. All lasting state and limits are
//! shared in PostgreSQL; the browser gets only HttpOnly, purpose-scoped cookies.
use axum::{
    extract::Extension,
    http::{header::CACHE_CONTROL, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use once_cell::sync::Lazy;
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    account_phone::normalize_phone_number,
    app_state::AppState,
    domain::UserInfo,
    first_login::{digest_secret, new_secret, password_is_allowed},
    session_security::{access_removal_cookie, refresh_removal_cookie, SessionValidationError},
};

pub const PATH: &str = "/api/auth/recovery";
const TICKET: &str = "__Secure-edu_recovery";
const SMS: &str = "__Secure-edu_recovery_sms";
static SEND_PERMITS: Semaphore = Semaphore::const_new(8);
static VERIFY_HTTP: Lazy<Result<reqwest::Client, reqwest::Error>> = Lazy::new(|| {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .build()
});

fn cookie(name: &'static str, value: String, minutes: i64) -> Cookie<'static> {
    Cookie::build((name, value))
        .path(PATH)
        .http_only(true)
        .secure(true)
        .same_site(SameSite::Strict)
        .max_age(time::Duration::minutes(minutes))
        .build()
}

fn no_store(response: impl IntoResponse) -> Response {
    ([(CACHE_CONTROL, "no-store")], response).into_response()
}

fn accept_origin(headers: &HeaderMap) -> bool {
    // All mutations require JSON. Also reject cross-origin browser requests
    // (including sibling subdomains) before touching state.
    headers
        .get("sec-fetch-site")
        .is_none_or(|v| v == "same-origin")
}

async fn budget(state: &AppState, name: &str, hits: i32, secs: i32) -> Result<(), StatusCode> {
    let allowed: bool = sqlx::query_scalar("SELECT public.edu_recovery_budget($1,$2,$3)")
        .bind(name)
        .bind(hits)
        .bind(secs)
        .fetch_one(&*state.services.raw_pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if allowed {
        Ok(())
    } else {
        Err(StatusCode::TOO_MANY_REQUESTS)
    }
}

struct SmsProvider {
    sid: String,
    key: String,
    secret: String,
}

#[derive(Deserialize)]
struct Verification {
    sid: String,
    status: String,
    to: String,
}

impl SmsProvider {
    fn enabled() -> Option<Self> {
        let sid = std::env::var("RECOVERY_TWILIO_VERIFY_SERVICE_SID").ok()?;
        let key = std::env::var("RECOVERY_TWILIO_API_KEY_SID").ok()?;
        let secret = std::env::var("RECOVERY_TWILIO_API_KEY_SECRET").ok()?;
        (valid_sid(&sid, "VA") && valid_sid(&key, "SK") && !secret.trim().is_empty())
            .then_some(Self { sid, key, secret })
    }

    async fn request(&self, action: &str, fields: &[(&str, &str)]) -> Option<Verification> {
        let http = VERIFY_HTTP.as_ref().ok()?;
        http.post(format!(
            "https://verify.twilio.com/v2/Services/{}/{action}",
            self.sid
        ))
        .basic_auth(&self.key, Some(&self.secret))
        .form(fields)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()
    }
}

fn valid_sid(value: &str, prefix: &str) -> bool {
    value.len() == 34
        && value.starts_with(prefix)
        && value.as_bytes()[2..].iter().all(u8::is_ascii_hexdigit)
}

#[derive(Deserialize)]
pub struct Start {
    phone: String,
}

pub async fn status(Extension(state): Extension<AppState>, jar: CookieJar) -> Response {
    let verified = match jar.get(TICKET) {
        Some(ticket) => {
            match sqlx::query_scalar::<_, Option<Uuid>>("SELECT public.edu_recovery_ticket($1)")
                .bind(digest_secret(ticket.value()))
                .fetch_one(&*state.services.raw_pool)
                .await
            {
                Ok(id) => id.is_some(),
                Err(_) => return no_store(StatusCode::SERVICE_UNAVAILABLE),
            }
        }
        None => false,
    };
    no_store(Json(
        serde_json::json!({"sms_enabled": SmsProvider::enabled().is_some(), "verified": verified}),
    ))
}

pub async fn start(
    Extension(state): Extension<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(input): Json<Start>,
) -> Response {
    if !accept_origin(&headers) {
        return no_store(StatusCode::FORBIDDEN);
    }
    let Some(phone) = normalize_phone_number(&input.phone) else {
        return no_store(StatusCode::UNPROCESSABLE_ENTITY);
    };
    let Some(provider) = SmsProvider::enabled() else {
        return no_store(StatusCode::SERVICE_UNAVAILABLE);
    };
    if let Err(status) = budget(&state, "sms-send", 60, 600).await {
        return no_store(status);
    }
    let Ok(permit) = SEND_PERMITS.try_acquire() else {
        return no_store(StatusCode::TOO_MANY_REQUESTS);
    };
    let browser = new_secret();
    let browser_digest = digest_secret(&browser);
    // Do not wait on the provider for a known number while immediately returning
    // for an unknown one. Both requests get exactly the same response and cookie.
    tokio::spawn(async move {
        let _permit = permit;
        let reserved = sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_start_sms($1,$2)")
            .bind(&phone)
            .bind(&browser_digest)
            .fetch_one(&*state.services.raw_pool)
            .await;
        if !matches!(reserved, Ok(true)) {
            return;
        }
        let Some(sent) = provider
            .request("Verifications", &[("To", &phone), ("Channel", "sms")])
            .await
        else {
            tracing::warn!("SMS recovery provider did not accept delivery");
            return;
        };
        if sent.status == "pending" && sent.to == phone && valid_sid(&sent.sid, "VE") {
            let _ = sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_bind_sms($1,$2)")
                .bind(browser_digest)
                .bind(sent.sid)
                .fetch_one(&*state.services.raw_pool)
                .await;
        }
    });
    no_store((StatusCode::ACCEPTED, jar.add(cookie(SMS, browser, 5))))
}

#[derive(Deserialize)]
pub struct Proof {
    method: ProofMethod,
    code: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProofMethod {
    Backup,
    Sms,
}

pub fn new_backup_code() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn clean_backup(value: &str) -> Option<String> {
    let code = value.trim();
    (code.len() == 64 && code.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| code.to_ascii_lowercase())
}

fn clean_sms(value: &str) -> Option<String> {
    let digits: Option<String> = value
        .trim()
        .chars()
        .map(|ch| match ch {
            '0'..='9' => Some(ch),
            '۰'..='۹' => char::from_u32(u32::from(ch) - u32::from('۰') + u32::from('0')),
            '٠'..='٩' => char::from_u32(u32::from(ch) - u32::from('٠') + u32::from('0')),
            _ => None,
        })
        .collect();
    digits.filter(|d| d.len() == 6)
}

pub async fn verify(
    Extension(state): Extension<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(input): Json<Proof>,
) -> Response {
    if !accept_origin(&headers) {
        return no_store(StatusCode::FORBIDDEN);
    }
    if let Err(status) = budget(&state, "code-check", 240, 300).await {
        return no_store(status);
    }
    let (proof, sid) = match input.method {
        ProofMethod::Backup => {
            let Some(code) = clean_backup(&input.code) else {
                return no_store(StatusCode::UNAUTHORIZED);
            };
            (digest_secret(&code), None)
        }
        ProofMethod::Sms => {
            let (Some(browser), Some(code), Some(provider)) =
                (jar.get(SMS), clean_sms(&input.code), SmsProvider::enabled())
            else {
                return no_store(StatusCode::UNAUTHORIZED);
            };
            let digest = digest_secret(browser.value());
            let (phone, sid) = match sqlx::query_as::<_, (String, String)>(
                "SELECT phone,sid FROM public.edu_recovery_sms_attempt($1)",
            )
            .bind(&digest)
            .fetch_optional(&*state.services.raw_pool)
            .await
            {
                Ok(Some(row)) => row,
                Ok(None) => return no_store(StatusCode::UNAUTHORIZED),
                Err(_) => return no_store(StatusCode::SERVICE_UNAVAILABLE),
            };
            let Some(checked) = provider
                .request(
                    "VerificationCheck",
                    &[("VerificationSid", &sid), ("Code", &code)],
                )
                .await
            else {
                return no_store(StatusCode::UNAUTHORIZED);
            };
            if checked.sid != sid || checked.to != phone || checked.status != "approved" {
                return no_store(StatusCode::UNAUTHORIZED);
            }
            (digest, Some(sid))
        }
    };
    let ticket = new_secret();
    match sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_prove($1,$2,$3)")
        .bind(proof)
        .bind(sid)
        .bind(digest_secret(&ticket))
        .fetch_one(&*state.services.raw_pool)
        .await
    {
        Ok(true) => no_store((
            StatusCode::NO_CONTENT,
            jar.add(cookie(TICKET, ticket, 10))
                .add(cookie(SMS, String::new(), 0)),
        )),
        Ok(false) => no_store(StatusCode::UNAUTHORIZED),
        Err(_) => no_store(StatusCode::SERVICE_UNAVAILABLE),
    }
}

#[derive(Deserialize)]
pub struct Reset {
    new_password: String,
}

pub async fn complete(
    Extension(state): Extension<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(input): Json<Reset>,
) -> Response {
    if !accept_origin(&headers) {
        return no_store(StatusCode::FORBIDDEN);
    }
    if !password_is_allowed(&input.new_password) {
        return no_store(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let Some(ticket) = jar.get(TICKET) else {
        return no_store(StatusCode::UNAUTHORIZED);
    };
    let Ok(mut tx) = state.services.raw_pool.begin().await else {
        return no_store(StatusCode::SERVICE_UNAVAILABLE);
    };
    let user = match sqlx::query_scalar::<_, Option<Uuid>>("SELECT public.edu_recovery_consume($1)")
        .bind(digest_secret(ticket.value()))
        .fetch_one(&mut *tx)
        .await
    {
        Ok(Some(user)) => user,
        Ok(None) => return no_store(StatusCode::UNAUTHORIZED),
        Err(_) => return no_store(StatusCode::SERVICE_UNAVAILABLE),
    };
    // Update uses a server-only credential and an exact UUID derived from the
    // proof. The provider performs the actual password hashing and revocation.
    let result = tokio::time::timeout(
        Duration::from_secs(8),
        state
            .services
            .supabase_service
            .update_user_password(&user.into(), &input.new_password),
    )
    .await;
    if !matches!(result, Ok(Ok(()))) {
        return no_store(StatusCode::SERVICE_UNAVAILABLE); // roll back only the app transaction
    }
    if tx.commit().await.is_err() {
        return no_store(StatusCode::SERVICE_UNAVAILABLE);
    }
    tracing::info!(user_id = %user, "Password recovered");
    no_store((
        StatusCode::NO_CONTENT,
        jar.add(cookie(TICKET, String::new(), 0))
            .add(cookie(SMS, String::new(), 0))
            .add(access_removal_cookie())
            .add(refresh_removal_cookie())
            .add(crate::first_login::setup_removal_cookie()),
    ))
}

#[derive(Deserialize)]
pub struct Enroll {
    current_password: String,
}

pub async fn enroll(
    Extension(state): Extension<AppState>,
    Extension(user): Extension<UserInfo>,
    headers: HeaderMap,
    Json(input): Json<Enroll>,
) -> Response {
    if !accept_origin(&headers) {
        return no_store(StatusCode::FORBIDDEN);
    }
    let code = new_backup_code();
    match crate::handlers::auth::enroll_recovery_code(
        &state,
        &user,
        &input.current_password,
        digest_secret(&code),
    )
    .await
    {
        Ok(()) => no_store(Json(serde_json::json!({"recovery_code":code}))),
        Err((status, _)) => no_store(status),
    }
}

pub(crate) async fn session_current(
    state: &AppState,
    user: &str,
    issued: Option<i64>,
) -> Result<(), SessionValidationError> {
    let id = Uuid::parse_str(user).map_err(|_| SessionValidationError::AccountUnavailable)?;
    match sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_session_current($1,$2)")
        .bind(id)
        .bind(issued)
        .fetch_one(&*state.services.raw_pool)
        .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(SessionValidationError::AccountUnavailable),
        Err(_) => Err(SessionValidationError::DependencyUnavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_proofs_have_separate_formats_and_cookie_scope() {
        let key = new_backup_code();
        assert_ne!(key, new_backup_code());
        assert_eq!(clean_backup(&key.to_uppercase()), Some(key));
        assert_eq!(clean_sms("۱۲٣456").as_deref(), Some("123456"));
        assert!(clean_backup("123456").is_none());
        assert!(clean_sms("12 345").is_none());
        let ticket = cookie(TICKET, new_secret(), 10);
        assert_eq!(ticket.path(), Some(PATH));
        assert_eq!(ticket.same_site(), Some(SameSite::Strict));
        assert_eq!(ticket.secure(), Some(true));
        assert_eq!(ticket.http_only(), Some(true));
    }
}
