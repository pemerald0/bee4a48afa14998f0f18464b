//! Recovery proofs never mint a login session. All lasting state and limits are
//! shared in PostgreSQL; the browser gets only HttpOnly, purpose-scoped cookies.
use axum::{
    extract::{ConnectInfo, Extension},
    http::{header::CACHE_CONTROL, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use hmac::{Hmac, Mac};
use once_cell::sync::Lazy;
use rand::{rngs::OsRng, Rng};
use serde::Deserialize;
use sha2::Sha256;
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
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
static SMS_HTTP: Lazy<Result<reqwest::Client, reqwest::Error>> = Lazy::new(|| {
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

fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted_proxy: bool) -> IpAddr {
    let peer = match peer {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(peer, IpAddr::V4),
        _ => peer,
    };
    // Only the private ingress may supply this header; Caddy overwrites it.
    if trusted_proxy && matches!(peer, IpAddr::V4(v4) if v4.is_private()) {
        if let Some(ip) = headers
            .get("x-edutalent-client-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
        {
            return ip;
        }
    }
    peer
}

fn network_bucket(operation: &str, ip: IpAddr) -> String {
    let ip = match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or_else(
            || IpAddr::V6((u128::from(v6) & (u128::MAX << 64)).into()),
            IpAddr::V4,
        ),
        _ => ip,
    };
    format!("{operation}:{ip}")
}

async fn budget(
    state: &AppState,
    peer: SocketAddr,
    headers: &HeaderMap,
    name: &str,
    hits: i32,
    secs: i32,
) -> Result<(), StatusCode> {
    let ip = client_ip(
        peer.ip(),
        headers,
        std::env::var("RECOVERY_TRUST_PRIVATE_INGRESS").as_deref() == Ok("true"),
    );
    let name = network_bucket(name, ip);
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

const FARAZ_PATTERN_URL: &str = "https://api.iranpayamak.com/ws/v1/sms/pattern";

struct SmsProvider {
    key: reqwest::header::HeaderValue,
    line: String,
    pattern: String,
    mac_key: [u8; 32],
}

#[derive(Deserialize)]
struct DeliveryResponse {
    status: String,
}

fn mac_key(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(bytes)
}

fn sms_digest(key: &[u8; 32], browser: &[u8], code: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("fixed-length HMAC key");
    mac.update(b"edutalent/password-recovery/sms/v1\0");
    mac.update(browser);
    mac.update(code.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn sms_browser_secret(jar: &CookieJar) -> String {
    jar.get(SMS)
        .and_then(|c| clean_backup(c.value()))
        .unwrap_or_else(new_backup_code)
}

fn sms_browser_digest(key: &[u8; 32], browser: &str, phone: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("fixed-length HMAC key");
    mac.update(b"edutalent/password-recovery/browser/v1\0");
    mac.update(&digest_secret(browser));
    mac.update(phone.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn iran_mobile(phone: &str) -> Option<String> {
    let number = phone.strip_prefix("+98")?;
    (number.len() == 10 && number.starts_with('9') && number.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("0{number}"))
}

impl SmsProvider {
    fn enabled() -> Option<Self> {
        let secret = std::env::var("RECOVERY_FARAZSMS_API_KEY").ok()?;
        let line = std::env::var("RECOVERY_FARAZSMS_LINE_NUMBER").ok()?;
        let pattern = std::env::var("RECOVERY_FARAZSMS_PATTERN_CODE").ok()?;
        let mac_key = mac_key(&std::env::var("RECOVERY_SMS_HMAC_KEY_HEX").ok()?)?;
        if secret.trim().is_empty()
            || line.is_empty()
            || line.len() > 20
            || !line.bytes().all(|b| b.is_ascii_digit())
            || pattern.is_empty()
            || pattern.len() > 80
            || !pattern
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }
        let mut key = reqwest::header::HeaderValue::from_str(&secret).ok()?;
        key.set_sensitive(true);
        Some(Self {
            key,
            line,
            pattern,
            mac_key,
        })
    }

    fn payload(&self, recipient: &str, code: &str) -> serde_json::Value {
        serde_json::json!({
            "code": self.pattern, "attributes": {"code": code}, "recipient": recipient,
            "line_number": self.line, "number_format": "english"
        })
    }

    async fn send(&self, recipient: &str, code: &str) -> Option<()> {
        let http = SMS_HTTP.as_ref().ok()?;
        let response = http
            .post(FARAZ_PATTERN_URL)
            .header("Api-Key", self.key.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .json(&self.payload(recipient, code))
            .send()
            .await
            .ok()?;
        if response.status() != StatusCode::CREATED {
            return None;
        }
        let result: DeliveryResponse = response.json().await.ok()?;
        (result.status == "success").then_some(())
    }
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
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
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
    let Some(recipient) = iran_mobile(&phone) else {
        return no_store(StatusCode::UNPROCESSABLE_ENTITY);
    };
    let Some(provider) = SmsProvider::enabled() else {
        return no_store(StatusCode::SERVICE_UNAVAILABLE);
    };
    if let Err(status) = budget(&state, peer, &headers, "sms-send", 8, 600).await {
        return no_store(status);
    }
    let Ok(permit) = SEND_PERMITS.try_acquire() else {
        return no_store(StatusCode::TOO_MANY_REQUESTS);
    };
    let browser = sms_browser_secret(&jar);
    let browser_digest = sms_browser_digest(&provider.mac_key, &browser, &phone);
    // Do not wait on the provider for a known number while immediately returning
    // for an unknown one. Both requests get exactly the same response and cookie.
    tokio::spawn(async move {
        let _permit = permit;
        let code = format!("{:06}", OsRng.gen_range(0..1_000_000u32));
        let code_digest = sms_digest(&provider.mac_key, &browser_digest, &code);
        let reserved =
            sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_start_sms($1,$2,$3)")
                .bind(&phone)
                .bind(&browser_digest)
                .bind(&code_digest)
                .fetch_one(&*state.services.raw_pool)
                .await;
        if !matches!(reserved, Ok(true)) {
            return;
        }
        if provider.send(&recipient, &code).await.is_none() {
            tracing::warn!("SMS recovery provider did not accept delivery");
            return;
        }
        let _ = sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_bind_sms($1,$2)")
            .bind(browser_digest)
            .bind(code_digest)
            .fetch_one(&*state.services.raw_pool)
            .await;
    });
    no_store((StatusCode::ACCEPTED, jar.add(cookie(SMS, browser, 5))))
}

#[derive(Deserialize)]
pub struct Proof {
    method: ProofMethod,
    code: String,
    phone: Option<String>,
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
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(input): Json<Proof>,
) -> Response {
    if !accept_origin(&headers) {
        return no_store(StatusCode::FORBIDDEN);
    }
    let (proof, code_digest) = match input.method {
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
            let Some(phone) = input.phone.as_deref().and_then(normalize_phone_number) else {
                return no_store(StatusCode::UNAUTHORIZED);
            };
            let browser_digest = sms_browser_digest(&provider.mac_key, browser.value(), &phone);
            let code_digest = sms_digest(&provider.mac_key, &browser_digest, &code);
            (browser_digest, Some(code_digest))
        }
    };
    if let Err(status) = budget(&state, peer, &headers, "code-check", 120, 300).await {
        return no_store(status);
    }
    let ticket = new_secret();
    match sqlx::query_scalar::<_, bool>("SELECT public.edu_recovery_prove($1,$2,$3)")
        .bind(proof)
        .bind(code_digest)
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
    // JWT 'iat' has whole-second precision. Keep the inclusive cutoff for
    // old tokens, but do not invite sign-in until the next issuance second.
    // Wait after commit so no connection or lock is held during the pause.
    tokio::time::sleep(Duration::from_secs(1)).await;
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
    fn faraz_contract_and_keyed_codes_are_bound_to_one_browser() {
        let digest = |id: &str, code: &str| sms_digest(&[17; 32], &digest_secret(id), code);
        assert_ne!(digest("a", "000001"), digest("b", "000001"));
        assert_ne!(digest("a", "000001"), digest("a", "000002"));
        assert!(mac_key("weak").is_none());
        assert_eq!(mac_key(&"aa".repeat(32)), Some([0xaa; 32]));
        assert_eq!(iran_mobile("+989120000000").as_deref(), Some("09120000000"));
        assert!(iran_mobile("+12025550110").is_none());
        let provider = SmsProvider {
            key: reqwest::header::HeaderValue::from_static("test"),
            line: "5000000000".into(),
            pattern: "example".into(),
            mac_key: [17; 32],
        };
        assert_eq!(
            provider.payload("09120000000", "000001"),
            serde_json::json!({
                "code":"example","attributes":{"code":"000001"},"recipient":"09120000000",
                "line_number":"5000000000","number_format":"english"
            })
        );
    }

    #[test]
    fn client_budgets_ignore_untrusted_headers_and_group_ipv6_subnets() {
        let mut headers = HeaderMap::new();
        headers.insert("x-edutalent-client-ip", "198.51.100.33".parse().unwrap());
        let proxy = "172.20.0.4".parse().unwrap();
        let other = "203.0.113.5".parse().unwrap();
        assert_eq!(client_ip(proxy, &headers, false), proxy);
        assert_eq!(client_ip(other, &headers, true), other);
        assert_eq!(
            client_ip(proxy, &headers, true),
            "198.51.100.33".parse::<IpAddr>().unwrap()
        );
        assert_ne!(
            network_bucket("verify", proxy),
            network_bucket("verify", other)
        );
        let v6 = |ip: &str| network_bucket("verify", ip.parse().unwrap());
        assert_eq!(v6("2001:db8:31:4::1"), v6("2001:db8:31:4::2"));
        assert_ne!(v6("2001:db8:31:4::1"), v6("2001:db8:31:5::1"));
    }

    #[test]
    fn sms_resend_keeps_binding_but_different_numbers_do_not_share_it() {
        let key = [17; 32];
        let browser = sms_browser_secret(&CookieJar::new());
        let jar = CookieJar::new().add(cookie(SMS, browser.clone(), 5));
        assert_eq!(sms_browser_secret(&jar), browser);
        let binding = sms_browser_digest(&key, &browser, "+989120000000");
        assert_eq!(binding, sms_browser_digest(&key, &browser, "+989120000000"));
        assert_ne!(binding, sms_browser_digest(&key, &browser, "+989120000001"));
        assert_ne!(
            binding,
            sms_browser_digest(&key, &new_secret(), "+989120000000")
        );
    }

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
