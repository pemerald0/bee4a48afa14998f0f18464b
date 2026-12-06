use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(feature = "server")]
use crate::rls_context::AuthorizedPool;
#[cfg(feature = "server")]
use std::sync::Arc;
#[cfg(feature = "server")]
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentUpdateSchedule {
    pub school_id: String,
    pub enabled: bool,
    pub interval_days: i32,
    pub prompt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveParentUpdateSchedule {
    pub school_id: String,
    pub enabled: bool,
    pub interval_days: i32,
    pub prompt: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentUpdateFeed {
    pub enabled: bool,
    pub school_schedule_enabled: bool,
    pub interactive_consent: bool,
    pub messages: Vec<ParentScheduledMessage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentScheduledMessage {
    pub id: String,
    pub answer: String,
    pub as_of: String,
    pub records_consulted: usize,
}

#[cfg(any(feature = "server", test))]
fn valid_schedule(enabled: bool, interval_days: i32, prompt: &str) -> bool {
    (1..=30).contains(&interval_days)
        && (!enabled || !prompt.trim().is_empty())
        && prompt.chars().count() <= 800
        && !prompt.chars().any(|c| c.is_control() && c != '\n')
}

#[cfg(feature = "server")]
async fn actor(role: &str) -> Result<(Uuid, Arc<AuthorizedPool>), ServerFnError> {
    let (user, pool) = crate::server_functions::rls_helpers::extract_user_with_full_rls().await?;
    if user.role != role {
        return Err(ServerFnError::new("parent_updates.forbidden"));
    }
    let id = Uuid::parse_str(&user.id)
        .map_err(|_| ServerFnError::new("parent_updates.invalid_session"))?;
    Ok((id, pool))
}

#[cfg(feature = "server")]
fn unavailable(error: sqlx::Error) -> ServerFnError {
    let code = error
        .as_database_error()
        .and_then(|error| error.code())
        .unwrap_or_default();
    tracing::warn!(sqlstate = %code, "parent update data access failed");
    ServerFnError::new("parent_updates.unavailable")
}

#[cfg(feature = "server")]
async fn require_linked_child(
    pool: &AuthorizedPool,
    parent_id: Uuid,
    child_id: Uuid,
) -> Result<(), ServerFnError> {
    let linked: bool =
        sqlx::query_scalar("SELECT public.parent_update_linked(public.get_school_id(), $1, $2)")
            .bind(parent_id)
            .bind(child_id)
            .fetch_one(pool)
            .await
            .map_err(unavailable)?;
    if linked {
        Ok(())
    } else {
        Err(ServerFnError::new("parent.child_not_linked"))
    }
}

#[server(endpoint = "admin/parent-updates/schedule")]
pub async fn get_parent_update_schedule(
    school_id: String,
) -> Result<Option<ParentUpdateSchedule>, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (_, pool) = actor("PlatformAdmin").await?;
        let school = Uuid::parse_str(&school_id)
            .map_err(|_| ServerFnError::new("parent_updates.invalid_school"))?;
        let schedule = sqlx::query_as::<_, (bool, i32, String)>(
            "SELECT enabled, interval_days, prompt FROM public.parent_update_schedules WHERE school_id = $1",
        )
        .bind(school)
        .fetch_optional(&*pool)
        .await
        .map_err(unavailable)?;
        Ok(
            schedule.map(|(enabled, interval_days, prompt)| ParentUpdateSchedule {
                school_id: school.to_string(),
                enabled,
                interval_days,
                prompt,
            }),
        )
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("parent_updates.unavailable"))
}

#[server(endpoint = "admin/parent-updates/save-schedule")]
pub async fn save_parent_update_schedule(
    request: SaveParentUpdateSchedule,
) -> Result<ParentUpdateSchedule, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (admin, pool) = actor("PlatformAdmin").await?;
        let school = Uuid::parse_str(&request.school_id)
            .map_err(|_| ServerFnError::new("parent_updates.invalid_school"))?;
        let prompt = request.prompt.trim().replace("\r\n", "\n");
        if !valid_schedule(request.enabled, request.interval_days, &prompt) {
            return Err(ServerFnError::new("parent_updates.invalid_schedule"));
        }
        let changed = sqlx::query(
            r#"
            INSERT INTO public.parent_update_schedules AS sc
                (school_id, enabled, interval_days, prompt)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (school_id) DO UPDATE SET
                enabled = EXCLUDED.enabled,
                interval_days = EXCLUDED.interval_days,
                prompt = EXCLUDED.prompt,
                revision = gen_random_uuid(), changed_at = clock_timestamp()
            WHERE (sc.enabled, sc.interval_days, sc.prompt)
                  IS DISTINCT FROM (EXCLUDED.enabled, EXCLUDED.interval_days, EXCLUDED.prompt)
            "#,
        )
        .bind(school)
        .bind(request.enabled)
        .bind(request.interval_days)
        .bind(&prompt)
        .execute(&*pool)
        .await
        .map_err(unavailable)?;
        if changed.rows_affected() != 0 {
            tracing::info!(admin_id = %admin, school_id = %school, enabled = request.enabled,
                interval_days = request.interval_days, "parent AI schedule changed");
        }
        Ok(ParentUpdateSchedule {
            school_id: school.to_string(),
            enabled: request.enabled,
            interval_days: request.interval_days,
            prompt,
        })
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("parent_updates.unavailable"))
}

#[server(endpoint = "parent/scoped/child/ai-update-feed")]
pub async fn get_parent_update_feed(child_id: String) -> Result<ParentUpdateFeed, ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (parent, pool) = actor("Parent").await?;
        let child = Uuid::parse_str(&child_id)
            .map_err(|_| ServerFnError::new("parent.child_id_invalid"))?;
        require_linked_child(&pool, parent, child).await?;
        let (enabled, school_schedule_enabled) = sqlx::query_as::<_, (bool, bool)>(
            r#"
            SELECT coalesce((
                SELECT sub.enabled FROM public.parent_update_subscriptions sub
                WHERE sub.school_id = public.get_school_id()
                  AND sub.parent_id = $1 AND sub.child_id = $2
            ), false), public.parent_update_schedule_active($2)
            "#,
        )
        .bind(parent)
        .bind(child)
        .fetch_one(&*pool)
        .await
        .map_err(unavailable)?;
        let messages = sqlx::query_as::<_, (Uuid, String, chrono::DateTime<chrono::Utc>, i32)>(
            r#"
            SELECT id, answer, as_of, records_consulted FROM public.parent_update_messages
            WHERE school_id = public.get_school_id() AND parent_id = $1 AND child_id = $2
            ORDER BY created_at DESC, id DESC LIMIT 40
            "#,
        )
        .bind(parent)
        .bind(child)
        .fetch_all(&*pool)
        .await
        .map_err(unavailable)?;
        let interactive_consent = interactive_chat_allowed(&pool, parent, child).await?;
        Ok(ParentUpdateFeed {
            enabled,
            school_schedule_enabled,
            interactive_consent,
            messages: messages
                .into_iter()
                .rev()
                .map(
                    |(id, answer, as_of, records_consulted)| ParentScheduledMessage {
                        id: id.to_string(),
                        answer,
                        as_of: as_of.to_rfc3339(),
                        records_consulted: records_consulted as usize,
                    },
                )
                .collect(),
        })
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("parent_updates.unavailable"))
}

#[server(endpoint = "parent/scoped/child/ai-update-consent")]
pub async fn set_parent_update_subscription(
    child_id: String,
    enabled: bool,
    locale: String,
) -> Result<(), ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (parent, pool) = actor("Parent").await?;
        let child = Uuid::parse_str(&child_id)
            .map_err(|_| ServerFnError::new("parent.child_id_invalid"))?;
        require_linked_child(&pool, parent, child).await?;
        if !matches!(locale.as_str(), "en" | "fa") {
            return Err(ServerFnError::new("parent_updates.invalid_locale"));
        }
        sqlx::query("SELECT public.set_parent_update_consent($1, $2, $3)")
            .bind(child)
            .bind(enabled)
            .bind(&locale)
            .execute(&*pool)
            .await
            .map_err(unavailable)?;
        Ok(())
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("parent_updates.unavailable"))
}

#[cfg(feature = "server")]
pub(crate) async fn interactive_chat_allowed(
    pool: &AuthorizedPool,
    parent: Uuid,
    child: Uuid,
) -> Result<bool, ServerFnError> {
    sqlx::query_scalar("SELECT coalesce((SELECT enabled FROM public.parent_chat_consents         WHERE school_id = public.get_school_id() AND parent_id = $1 AND child_id = $2), false)")
        .bind(parent)
        .bind(child)
        .fetch_one(pool)
        .await
        .map_err(unavailable)
}

#[server(endpoint = "parent/scoped/child/ai-interactive-consent")]
pub async fn set_parent_chat_consent(child_id: String, enabled: bool) -> Result<(), ServerFnError> {
    #[cfg(feature = "server")]
    {
        let (parent, pool) = actor("Parent").await?;
        let child = Uuid::parse_str(&child_id)
            .map_err(|_| ServerFnError::new("parent.child_id_invalid"))?;
        require_linked_child(&pool, parent, child).await?;
        sqlx::query(
            r#"
            INSERT INTO public.parent_chat_consents AS consent (school_id, parent_id, child_id, enabled)
            VALUES (public.get_school_id(), $1, $2, $3)
            ON CONFLICT (school_id, parent_id, child_id)
            DO UPDATE SET enabled = EXCLUDED.enabled, changed_at = clock_timestamp()
            WHERE consent.enabled IS DISTINCT FROM EXCLUDED.enabled
            "#,
        )
        .bind(parent)
        .bind(child)
        .bind(enabled)
        .execute(&*pool)
        .await
        .map_err(unavailable)?;
        Ok(())
    }
    #[cfg(not(feature = "server"))]
    Err(ServerFnError::new("parent_updates.unavailable"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_invalid_intervals_and_unbounded_or_blank_active_prompts() {
        use super::valid_schedule;
        assert!(valid_schedule(true, 3, "Summarize recent schoolwork"));
        assert!(valid_schedule(false, 30, ""));
        assert!(!valid_schedule(true, 3, "   "));
        assert!(!valid_schedule(true, 0, "valid"));
        assert!(!valid_schedule(true, 31, "valid"));
        assert!(valid_schedule(true, 1, &"آ".repeat(800)));
        assert!(!valid_schedule(true, 1, &"آ".repeat(801)));
        assert!(!valid_schedule(false, 1, "\0"));
    }
}
