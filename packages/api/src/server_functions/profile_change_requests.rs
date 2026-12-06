use crate::domain::PcrStatus;
use crate::models::ProfileChangeRequestResponse;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "server")]
use crate::rls_context::AuthorizedPool;
#[cfg(feature = "server")]
use std::sync::Arc;
#[cfg(feature = "server")]
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnProfile {
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
    pub can_request_change: bool,
}

#[cfg(feature = "server")]
async fn actor() -> Result<(Uuid, String, Arc<AuthorizedPool>), ServerFnError> {
    let (session, pool) =
        crate::server_functions::rls_helpers::extract_user_with_full_rls().await?;
    let id = Uuid::parse_str(&session.id).map_err(|_| ServerFnError::new("Unauthorized"))?;
    Ok((id, session.role, pool))
}

#[cfg(feature = "server")]
fn profile_error(error: sqlx::Error) -> ServerFnError {
    let code = error.as_database_error().and_then(|err| err.code());
    let message = match code.as_deref() {
        Some("22023") => "Enter valid changed profile information.",
        Some("23505") => "That email or phone number is unavailable.",
        Some("40001") => {
            "The profile changed after this request. Reject it and ask the user to resubmit."
        }
        Some("42501") => "An active approver in your school is required.",
        _ => "Profile changes are temporarily unavailable.",
    };
    tracing::warn!(sqlstate = ?code, "profile change operation declined");
    ServerFnError::new(message)
}

#[cfg(feature = "server")]
fn normalized_profile_diff(value: serde_json::Value) -> Result<serde_json::Value, ServerFnError> {
    let error = || ServerFnError::new("Enter a valid name, email or phone number.");
    if serde_json::to_vec(&value).map_err(|_| error())?.len() > 16_384 {
        return Err(error());
    }
    let fields = value
        .as_object()
        .filter(|fields| !fields.is_empty())
        .ok_or_else(error)?;
    let mut normalized = serde_json::Map::new();
    for (key, value) in fields {
        let normalized_value = match key.as_str() {
            "name" => {
                let name = value
                    .as_str()
                    .map(str::trim)
                    .filter(|name| {
                        !name.is_empty() && name.len() <= 200 && !name.chars().any(char::is_control)
                    })
                    .ok_or_else(error)?;
                serde_json::Value::String(name.to_string())
            }
            "email" => {
                use validator::ValidateEmail;
                let email = value
                    .as_str()
                    .map(str::trim)
                    .map(str::to_ascii_lowercase)
                    .filter(|email| {
                        email.len() <= 320 && email.is_ascii() && email.validate_email()
                    })
                    .ok_or_else(error)?;
                serde_json::Value::String(email)
            }
            "phone_number" => {
                if value.is_null() {
                    serde_json::Value::Null
                } else {
                    let phone = value
                        .as_str()
                        .and_then(crate::account_phone::normalize_phone_number)
                        .ok_or_else(error)?;
                    serde_json::Value::String(phone)
                }
            }
            _ => return Err(error()),
        };
        normalized.insert(key.to_string(), normalized_value);
    }
    Ok(serde_json::Value::Object(normalized))
}

#[cfg(feature = "server")]
async fn profile_rows(
    pool: &AuthorizedPool,
    inbox: bool,
    id: Option<Uuid>,
) -> Result<Vec<ProfileChangeRequestResponse>, ServerFnError> {
    let rows = sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT * FROM public.list_scoped_profile_changes($1, $2)",
    )
    .bind(inbox)
    .bind(id)
    .fetch_all(pool)
    .await
    .map_err(profile_error)?;
    rows.into_iter()
        .map(|value| {
            serde_json::from_value(value)
                .map_err(|_| ServerFnError::new("Profile changes are temporarily unavailable."))
        })
        .collect()
}

#[server(endpoint = "profile/get_my_profile")]
pub async fn get_my_profile() -> Result<OwnProfile, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (id, _, pool) = actor().await?;
        let (name, email, phone, can_request_change) = sqlx::query_as::<_, (String, String, Option<String>, bool)>(
            "SELECT name, email, phone_number, public.profile_request_approval_role() IS NOT NULL FROM public.users WHERE id=$1 AND is_active",
        )
        .bind(id).fetch_one(&*pool).await.map_err(profile_error)?;
        Ok(OwnProfile {
            name,
            email,
            phone,
            can_request_change,
        })
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("Server-only function"))
}

#[server(endpoint = "profile/get_my_change_requests")]
pub async fn get_my_profile_change_requests(
) -> Result<Vec<ProfileChangeRequestResponse>, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (_, _, pool) = actor().await?;
        profile_rows(&pool, false, None).await
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("Server-only function"))
}

#[server(endpoint = "profile/request_change")]
pub async fn request_profile_change(
    payload_diff: serde_json::Value,
) -> Result<ProfileChangeRequestResponse, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (_, role, pool) = actor().await?;
        if !matches!(
            role.as_str(),
            "Parent" | "Student" | "Teacher" | "SchoolManager"
        ) {
            return Err(ServerFnError::new(
                "An active approver in your school is required.",
            ));
        }
        let payload = normalized_profile_diff(payload_diff)?;
        let id = sqlx::query_scalar::<_, Uuid>("SELECT public.submit_scoped_profile_change($1)")
            .bind(payload)
            .fetch_one(&*pool)
            .await
            .map_err(profile_error)?;
        profile_rows(&pool, false, Some(id))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| ServerFnError::new("Profile change result is unavailable."))
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("Server-only function"))
}

#[server(endpoint = "profile/get_pending_requests")]
pub async fn get_pending_requests() -> Result<Vec<ProfileChangeRequestResponse>, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (_, role, pool) = actor().await?;
        if !matches!(role.as_str(), "SchoolManager" | "PlatformAdmin") {
            return Err(ServerFnError::new("You cannot review profile changes."));
        }
        profile_rows(&pool, true, None).await
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("Server-only function"))
}

#[server(endpoint = "profile/decide_change")]
pub async fn decide_profile_change(
    request_id: String,
    status: PcrStatus,
    _rejection_reason: Option<String>,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "server")]
    {
        if status == PcrStatus::Pending {
            return Err(ServerFnError::new("Decision must approve or reject."));
        }
        let (_, role, pool) = actor().await?;
        if !matches!(role.as_str(), "SchoolManager" | "PlatformAdmin") {
            return Err(ServerFnError::new("You cannot review profile changes."));
        }
        let id =
            Uuid::parse_str(&request_id).map_err(|_| ServerFnError::new("Invalid request ID."))?;
        let changed =
            sqlx::query_scalar::<_, bool>("SELECT public.decide_scoped_profile_change($1, $2, $3)")
                .bind(id)
                .bind(status)
                .bind(_rejection_reason.map(|reason| reason.trim().to_string()))
                .fetch_one(&*pool)
                .await
                .map_err(profile_error)?;
        if !changed {
            return Err(ServerFnError::new(
                "This request is not available for decision.",
            ));
        }
        Ok(())
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("Server-only function"))
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn profile_diff_only_accepts_normalized_public_contact_fields() {
        let result = normalized_profile_diff(json!({"name":" Student ","email":" PERSON@EXAMPLE.TEST ","phone_number":"۰۹۱۲۳۴۵۶۷۸۹"})).unwrap();
        assert_eq!(
            result,
            json!({"name":"Student","email":"person@example.test","phone_number":"+989123456789"})
        );
        assert_eq!(
            normalized_profile_diff(json!({"phone_number": null})).unwrap(),
            json!({"phone_number":null})
        );
        for forbidden in [
            "role_id",
            "school_id",
            "is_active",
            "metadata",
            "status",
            "decided_by",
            "password",
        ] {
            assert!(normalized_profile_diff(json!({(forbidden): "not allowed"})).is_err());
        }
    }
}
