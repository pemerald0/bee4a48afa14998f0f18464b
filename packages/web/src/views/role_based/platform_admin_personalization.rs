use crate::i18n::{format_product_datetime_text, platform_admin_translation, use_locale, Locale};
use crate::views::role_based::components::DashboardSection;
use api::server_functions::admin_personalization_functions::{
    get_admin_personalization_overview, get_admin_personalization_recovery_preview,
    list_admin_personalization_teachers, regenerate_admin_personalization_job_with_current_policy,
    regenerate_admin_personalization_with_current_policy, retry_admin_personalization_failed_scope,
    retry_admin_personalization_job, set_admin_school_personalization_policy,
    set_admin_teacher_personalization_policy, AdminPersonalizationJobDto,
    AdminPersonalizationMethodDto, AdminPersonalizationOverviewDto,
    AdminPersonalizationRecoveryPreviewRequest, AdminPersonalizationScopeSummaryDto,
    AdminSchoolPersonalizationPolicyDto, AdminTeacherPersonalizationPolicyDto,
    RetryAdminPersonalizationScopeRequest, SetAdminSchoolPersonalizationPolicyRequest,
    SetAdminTeacherPersonalizationPolicyRequest,
};
use dioxus::prelude::*;

// Recovery work is owned by the section rather than the keyed card that
// submitted it. Refreshing or reordering cards cannot cancel the task or
// strand the shared pending state.
#[derive(Clone)]
enum RecoveryAction {
    OriginalScope(RetryAdminPersonalizationScopeRequest),
    RegenerateScope(RetryAdminPersonalizationScopeRequest),
    OriginalJob(String),
    RegenerateJob(String),
}

impl RecoveryAction {
    fn error_key(&self) -> &'static str {
        match self {
            Self::OriginalScope(_) => "platform_admin.personalization.retry_scope_error",
            Self::OriginalJob(_) => "platform_admin.personalization.retry_error",
            Self::RegenerateScope(_) | Self::RegenerateJob(_) => {
                "platform_admin.personalization.regenerate_error"
            }
        }
    }
}

#[derive(Clone)]
struct RecoveryRequest {
    confirmation_key: String,
    action: RecoveryAction,
}

#[derive(Clone)]
struct RecoveryOutcome {
    count: Option<u64>,
    error_key: &'static str,
}

fn t(key: &'static str, locale: Locale) -> String {
    platform_admin_translation(key, locale)
        .unwrap_or(key)
        .to_string()
}

fn yes_no(value: bool, locale: Locale) -> String {
    t(
        if value {
            "platform_admin.personalization.yes"
        } else {
            "platform_admin.personalization.no"
        },
        locale,
    )
}

fn stage_label(stage: &str, locale: Locale) -> String {
    let key = match stage {
        "queued" => "platform_admin.personalization.stage.queued",
        "running" => "platform_admin.personalization.stage.running",
        "paused" => "platform_admin.personalization.stage.paused",
        "authorizing" => "platform_admin.personalization.stage.authorizing",
        "building_student_context" => {
            "platform_admin.personalization.stage.building_student_context"
        }
        "retrieving_context" => "platform_admin.personalization.stage.retrieving_context",
        "ai_gateway" => "platform_admin.personalization.stage.ai_gateway",
        "provider" => "platform_admin.personalization.stage.provider",
        "validating_response" => "platform_admin.personalization.stage.validating_response",
        "saving" => "platform_admin.personalization.stage.saving",
        "ready" | "succeeded" => "platform_admin.personalization.stage.ready",
        "failed" => "platform_admin.personalization.stage.failed",
        "cancelled" => "platform_admin.personalization.stage.cancelled",
        _ => "platform_admin.personalization.gateway_unknown",
    };
    t(key, locale)
}

fn delivery_label(value: &str, locale: Locale) -> String {
    match value {
        "allow_original_fallback" => t("platform_admin.personalization.allow_fallback", locale),
        _ => t(
            "platform_admin.personalization.require_personalized",
            locale,
        ),
    }
}

fn failure_label(code: Option<&str>, locale: Locale) -> String {
    let key = match code {
        Some(
            "gateway_unavailable"
            | "ai_temporarily_unavailable"
            | "gateway_shutting_down"
            | "gateway_transport_timeout"
            | "gateway_transport_connect"
            | "gateway_transport_other",
        ) => "platform_admin.personalization.failure.gateway_unavailable",
        Some("provider_unconfigured" | "llm_disabled") => {
            "platform_admin.personalization.failure.provider_unconfigured"
        }
        Some("rate_limited" | "provider_rate_limited") => {
            "platform_admin.personalization.failure.rate_limited"
        }
        Some("quota_exceeded") => "platform_admin.personalization.failure.quota_exceeded",
        Some("circuit_open") => "platform_admin.personalization.failure.circuit_open",
        Some("invalid_provider_response") => {
            "platform_admin.personalization.failure.invalid_provider_response"
        }
        Some("provider_response_too_large") => {
            "platform_admin.personalization.failure.provider_response_too_large"
        }
        Some("provider_rejected_request") => {
            "platform_admin.personalization.failure.provider_rejected_request"
        }
        Some("invalid_gateway_response") => {
            "platform_admin.personalization.failure.invalid_gateway_response"
        }
        Some("processing_unavailable") => {
            "platform_admin.personalization.failure.processing_unavailable"
        }
        Some("content_rejected") => "platform_admin.personalization.failure.content_rejected",
        Some("authorization_revoked") => {
            "platform_admin.personalization.failure.authorization_revoked"
        }
        Some("policy_disabled") => "platform_admin.personalization.failure.policy_disabled",
        _ => "platform_admin.personalization.failure.other",
    };
    t(key, locale)
}

fn scope_summary(
    summaries: &[AdminPersonalizationScopeSummaryDto],
    school_id: Option<&str>,
    teacher_user_id: Option<&str>,
    assignment_id: Option<&str>,
) -> Option<AdminPersonalizationScopeSummaryDto> {
    summaries
        .iter()
        .find(|summary| {
            summary.school_id.as_deref() == school_id
                && summary.teacher_user_id.as_deref() == teacher_user_id
                && summary.assignment_id.as_deref() == assignment_id
        })
        .cloned()
}

#[component]
fn QueueSummaryStrip(summary: Option<AdminPersonalizationScopeSummaryDto>) -> Element {
    let locale = use_locale().current();
    let Some(summary) = summary else {
        return rsx! {};
    };

    rsx! {
        div { class: "space-y-2",
            dl { class: "grid grid-cols-2 gap-2 text-sm sm:grid-cols-3 xl:grid-cols-6",
                CompactField { label: t("platform_admin.personalization.current_executions", locale), value: summary.total.to_string() }
                CompactField { label: stage_label("queued", locale), value: summary.queued.to_string() }
                CompactField { label: stage_label("running", locale), value: summary.running.to_string() }
                CompactField { label: stage_label("succeeded", locale), value: summary.succeeded.to_string() }
                CompactField { label: stage_label("failed", locale), value: summary.failed.to_string() }
                CompactField { label: stage_label("cancelled", locale), value: summary.cancelled.to_string() }
            }
            p { class: "text-sm text-gray-600 dark:text-gray-300",
                {t("platform_admin.personalization.historical_executions", locale)}
                ": "
                bdi { "{summary.historical}" }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct RecoveryTarget {
    school_id: Option<String>,
    teacher_user_id: Option<String>,
    assignment_id: Option<String>,
    job_id: Option<String>,
    label: String,
    candidates: i64,
    original_policy: Option<String>,
}

impl RecoveryTarget {
    fn scope(&self) -> RetryAdminPersonalizationScopeRequest {
        RetryAdminPersonalizationScopeRequest {
            school_id: self.school_id.clone(),
            teacher_user_id: self.teacher_user_id.clone(),
            assignment_id: self.assignment_id.clone(),
        }
    }

    fn preview_request(&self, regenerate: bool) -> AdminPersonalizationRecoveryPreviewRequest {
        AdminPersonalizationRecoveryPreviewRequest {
            job_id: self.job_id.clone(),
            scope: if self.job_id.is_some() {
                RetryAdminPersonalizationScopeRequest::default()
            } else {
                self.scope()
            },
            regenerate,
        }
    }

    fn confirmation_key(&self, regenerate: bool) -> String {
        if regenerate {
            regeneration_confirmation_key(
                &self.school_id,
                &self.teacher_user_id,
                &self.assignment_id,
                &self.job_id,
                &None,
            )
        } else {
            original_retry_confirmation_key(
                &self.school_id,
                &self.teacher_user_id,
                &self.assignment_id,
                &self.job_id,
            )
        }
    }

    fn action(&self, regenerate: bool) -> RecoveryAction {
        match (&self.job_id, regenerate) {
            (Some(id), false) => RecoveryAction::OriginalJob(id.clone()),
            (Some(id), true) => RecoveryAction::RegenerateJob(id.clone()),
            (None, false) => RecoveryAction::OriginalScope(self.scope()),
            (None, true) => RecoveryAction::RegenerateScope(self.scope()),
        }
    }
}

fn nonempty_id(value: String) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

#[component]
fn RecoveryPanel(
    schools: Vec<AdminSchoolPersonalizationPolicyDto>,
    summaries: Vec<AdminPersonalizationScopeSummaryDto>,
    jobs: Vec<AdminPersonalizationJobDto>,
    stale: bool,
) -> Element {
    let locale = use_locale().current();
    let busy = use_context::<Signal<bool>>();
    let mut confirmation = use_context::<Signal<Option<String>>>();
    let mut mode = use_signal(String::new);
    let mut school = use_signal(|| "__choose__".to_string());
    let mut teacher = use_signal(String::new);
    let mut assignment = use_signal(String::new);
    let mut selected_job = use_signal(String::new);
    let mut expanded_job = use_signal(String::new);
    let mut status = use_signal(String::new);

    let school_id = if school() == "__choose__" {
        None
    } else {
        nonempty_id(school())
    };
    let teacher_id = nonempty_id(teacher());
    let assignment_id = nonempty_id(assignment());
    // Use exact summary scopes, not the bounded recent-job list, to enumerate
    // teacher and assignment IDs. Names are optional display hints only.
    let teachers: Vec<_> = summaries
        .iter()
        .filter(|s| {
            school_id.is_some()
                && s.school_id == school_id
                && s.teacher_user_id.is_some()
                && s.assignment_id.is_none()
        })
        .filter_map(|s| s.teacher_user_id.clone())
        .map(|id| {
            let name = jobs
                .iter()
                .find(|j| {
                    j.teacher_user_id == id && Some(j.school_id.as_str()) == school_id.as_deref()
                })
                .map(|j| j.teacher_name.clone())
                .unwrap_or_else(|| id.clone());
            (id, name)
        })
        .collect();
    let assignments: Vec<_> = summaries
        .iter()
        .filter(|s| {
            teacher_id.is_some()
                && s.school_id == school_id
                && s.teacher_user_id == teacher_id
                && s.assignment_id.is_some()
        })
        .filter_map(|s| s.assignment_id.clone())
        .map(|id| {
            let name = jobs
                .iter()
                .find(|j| j.assignment_id == id)
                .map(|j| j.assignment_title.clone())
                .unwrap_or_else(|| id.clone());
            (id, name)
        })
        .collect();

    let selected_status = status();
    let filtered_jobs: Vec<_> = jobs
        .iter()
        .filter(|job| {
            school_id.as_ref().is_none_or(|id| &job.school_id == id)
                && teacher_id
                    .as_ref()
                    .is_none_or(|id| &job.teacher_user_id == id)
                && assignment_id
                    .as_ref()
                    .is_none_or(|id| &job.assignment_id == id)
                && match selected_status.as_str() {
                    "" => true,
                    "historical" => !job.is_current,
                    state => job.is_current && job.status == state,
                }
        })
        .cloned()
        .collect();

    let target = match mode().as_str() {
        "job" => filtered_jobs
            .iter()
            .find(|j| j.job_id == selected_job())
            .map(|j| RecoveryTarget {
                school_id: Some(j.school_id.clone()),
                teacher_user_id: Some(j.teacher_user_id.clone()),
                assignment_id: Some(j.assignment_id.clone()),
                job_id: Some(j.job_id.clone()),
                label: format!(
                    "{} · {} · {} · {}",
                    j.school_name, j.teacher_name, j.assignment_title, j.student_reference
                ),
                candidates: i64::from(
                    j.is_current && matches!(j.status.as_str(), "failed" | "cancelled"),
                ),
                original_policy: Some(format!(
                    "{} · {} v{} · {}",
                    j.llm_profile_id, j.policy_scope, j.policy_version, j.model_name
                )),
            }),
        "scope" if school() != "__choose__" => scope_summary(
            &summaries,
            school_id.as_deref(),
            teacher_id.as_deref(),
            assignment_id.as_deref(),
        )
        .map(|s| {
            let school_name = school_id
                .as_ref()
                .map(|id| {
                    schools
                        .iter()
                        .find(|p| &p.school_id == id)
                        .map(|p| p.school_name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .unwrap_or_else(|| {
                    t(
                        "platform_admin.personalization.retry_scope_all_schools",
                        locale,
                    )
                });
            let mut parts = vec![school_name];
            if let Some(id) = &teacher_id {
                parts.push(
                    teachers
                        .iter()
                        .find(|(value, _)| value == id)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| id.clone()),
                );
            }
            if let Some(id) = &assignment_id {
                parts.push(
                    assignments
                        .iter()
                        .find(|(value, _)| value == id)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| id.clone()),
                );
            }
            RecoveryTarget {
                school_id: school_id.clone(),
                teacher_user_id: teacher_id.clone(),
                assignment_id: assignment_id.clone(),
                job_id: None,
                label: parts.join(" · "),
                candidates: s.failed + s.cancelled,
                original_policy: None,
            }
        }),
        _ => None,
    };

    rsx! {
        div { class: "space-y-4",
            section { class: "et-ui-card min-w-0 space-y-3 p-4", "data-testid": "admin-job-filters",
                h3 { class: "font-semibold", {t("platform_admin.personalization.job_filters", locale)} }
                p { class: "text-sm", {t("platform_admin.personalization.job_filter_hint", locale)} }
                div { class: "grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4",
                    label { class: "block min-w-0 text-sm font-medium",
                        {t("platform_admin.personalization.schools", locale)}
                        select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            "data-testid": "admin-recovery-school",
                            value: "{school}",
                            disabled: busy(),
                            onchange: move |event| {
                                confirmation.set(None);
                                selected_job.set(String::new());
                                expanded_job.set(String::new());
                                school.set(event.value());
                                teacher.set(String::new());
                                assignment.set(String::new());
                            },
                            option { value: "__choose__", {t("platform_admin.personalization.recovery_choose", locale)} }
                            option { value: "", {t("platform_admin.personalization.retry_scope_all_schools", locale)} }
                            for item in schools.iter() {
                                option { key: "{item.school_id}", value: "{item.school_id}", "{item.school_name}" }
                            }
                        }
                    }
                    label { class: "block min-w-0 text-sm font-medium",
                        {t("platform_admin.personalization.teachers", locale)}
                        select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            "data-testid": "admin-recovery-teacher",
                            value: "{teacher}",
                            disabled: busy() || school_id.is_none(),
                            onchange: move |event| {
                                confirmation.set(None);
                                selected_job.set(String::new());
                                expanded_job.set(String::new());
                                teacher.set(event.value());
                                assignment.set(String::new());
                            },
                            option { value: "", {t("platform_admin.personalization.recovery_all", locale)} }
                            for (id, name) in teachers.iter() {
                                option { key: "{id}", value: "{id}", "{name}" }
                            }
                        }
                    }
                    label { class: "block min-w-0 text-sm font-medium",
                        {t("platform_admin.personalization.retry_scope_assignment", locale)}
                        select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            "data-testid": "admin-recovery-assignment",
                            value: "{assignment}",
                            disabled: busy() || teacher_id.is_none(),
                            onchange: move |event| {
                                confirmation.set(None);
                                selected_job.set(String::new());
                                expanded_job.set(String::new());
                                assignment.set(event.value());
                            },
                            option { value: "", {t("platform_admin.personalization.recovery_all", locale)} }
                            for (id, name) in assignments.iter() {
                                option { key: "{id}", value: "{id}", "{name}" }
                            }
                        }
                    }
                    label { class: "block min-w-0 text-sm font-medium",
                        {t("platform_admin.personalization.status", locale)}
                        select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            "data-testid": "admin-job-status-filter",
                            value: "{status}",
                            disabled: busy(),
                            onchange: move |event| {
                                confirmation.set(None);
                                selected_job.set(String::new());
                                expanded_job.set(String::new());
                                status.set(event.value());
                            },
                            option { value: "", {t("platform_admin.personalization.recovery_all", locale)} }
                            for state in ["queued", "running", "succeeded", "failed", "cancelled"] {
                                option { value: "{state}", {stage_label(state, locale)} }
                            }
                            option { value: "historical", {t("platform_admin.personalization.historical_executions", locale)} }
                        }
                    }
                }
            }
            section { class: "et-ui-card min-w-0 space-y-3 p-4", id: "admin-personalization-recovery", "data-testid": "admin-recovery-panel",
            h3 { class: "text-lg font-semibold", {t("platform_admin.personalization.recovery_title", locale)} }
            label { class: "block text-sm font-medium",
                {t("platform_admin.personalization.recovery_context", locale)}
                select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                    "data-testid": "admin-recovery-context",
                    value: "{mode}",
                    disabled: busy(),
                    onchange: move |event| {
                        confirmation.set(None);
                        mode.set(event.value());
                    },
                    option { value: "", {t("platform_admin.personalization.recovery_choose", locale)} }
                    option { value: "job", {t("platform_admin.personalization.recovery_job", locale)} }
                    option { value: "scope", {t("platform_admin.personalization.recovery_scope", locale)} }
                }
            }
            if mode() == "job" {
                label { class: "block text-sm font-medium",
                    {t("platform_admin.personalization.recovery_job", locale)}
                    select { class: "mt-1 min-h-[44px] w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                        "data-testid": "admin-recovery-job",
                        value: "{selected_job}",
                        disabled: busy(),
                        onchange: move |event| {
                            confirmation.set(None);
                            let id = event.value();
                            selected_job.set(id.clone());
                            expanded_job.set(id);
                        },
                        option { value: "", {t("platform_admin.personalization.recovery_choose", locale)} }
                        for job in filtered_jobs.iter() {
                            option { key: "{job.job_id}", value: "{job.job_id}",
                                {format!("{} · {} · {} · {}", job.assignment_title, job.school_name, job.student_reference, stage_label(&job.status, locale))}
                            }
                        }
                    }
                }
            }
            if mode() == "scope" {
                p { class: "text-sm", {t("platform_admin.personalization.recovery_scope_hint", locale)} }
            }
            if stale {
                p { class: "text-sm", {t("platform_admin.personalization.overview_stale", locale)} }
            } else if let Some(target) = target {
                RecoveryActions { target }
            } else if !mode().is_empty() {
                p { class: "text-sm", {t("platform_admin.personalization.recovery_choose", locale)} }
            }
            }
            if filtered_jobs.is_empty() {
                div { class: "et-ui-card p-4 text-sm", {t("platform_admin.personalization.job_filter_empty", locale)} }
            } else {
                div { class: "space-y-2", "data-testid": "admin-job-list",
                    for job in filtered_jobs.iter() {
                        PersonalizationJobCard {
                            key: "{job.job_id}",
                            job: job.clone(),
                            expanded: expanded_job() == job.job_id,
                            on_inspect: move |id: String| {
                                if !busy() {
                                    confirmation.set(None);
                                    if expanded_job() == id {
                                        expanded_job.set(String::new());
                                    } else {
                                        expanded_job.set(id.clone());
                                        selected_job.set(id);
                                        mode.set("job".to_string());
                                    }
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RecoveryActions(target: RecoveryTarget) -> Element {
    let locale = use_locale().current();
    let busy = use_context::<Signal<bool>>();
    let mut confirmation = use_context::<Signal<Option<String>>>();
    let original_key = target.confirmation_key(false);
    let regenerate_key = target.confirmation_key(true);
    let original_open = original_key.clone();
    let regenerate_open = regenerate_key.clone();
    let allow_regeneration = target.job_id.is_some() || target.school_id.is_some();

    rsx! {
        div { class: "rounded-lg border border-gray-200 p-3 space-y-3 dark:border-gray-700",
            p { class: "text-sm font-medium break-words", "data-testid": "admin-recovery-target",
                bdi { "{target.label}" }
            }
            p { class: "text-sm",
                {t("platform_admin.personalization.recovery_candidates", locale)}
                ": "
                bdi { "{target.candidates}" }
            }
            if let Some(policy) = target.original_policy.as_ref() {
                p { class: "text-sm break-words",
                    {t("platform_admin.personalization.profile", locale)}
                    ": "
                    bdi { "{policy}" }
                }
            }
            if target.candidates > 0 {
                div { class: "flex flex-wrap gap-2", "data-testid": "admin-recovery-actions",
                    button { r#type: "button",
                        class: "et-ui-button et-ui-button--primary et-ui-button--lg",
                        id: "admin-recovery-original-trigger",
                        "aria-expanded": confirmation().as_deref() == Some(original_key.as_str()),
                        disabled: busy(),
                        onclick: move |_| {
                            if !busy() {
                                confirmation.set(Some(original_open.clone()));
                            }
                        },
                        {t("platform_admin.personalization.recovery_original", locale)}
                    }
                    if allow_regeneration {
                        button { r#type: "button",
                            class: "et-ui-button et-ui-button--secondary et-ui-button--lg",
                            id: "admin-recovery-regenerate-trigger",
                            "aria-expanded": confirmation().as_deref() == Some(regenerate_key.as_str()),
                            disabled: busy(),
                            onclick: move |_| {
                                if !busy() {
                                    confirmation.set(Some(regenerate_open.clone()));
                                }
                            },
                            {t("platform_admin.personalization.regenerate_current", locale)}
                        }
                    }
                }
                if confirmation().as_deref() == Some(original_key.as_str()) {
                    RecoveryConfirmation { key: "{original_key}", target: target.clone(), regenerate: false }
                } else if allow_regeneration && confirmation().as_deref() == Some(regenerate_key.as_str()) {
                    RecoveryConfirmation { key: "{regenerate_key}", target: target.clone(), regenerate: true }
                }
            } else {
                p { class: "text-sm", {t("platform_admin.personalization.recovery_no_candidates", locale)} }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct RecoveryPreviewRevision(Signal<u64>);

#[derive(Clone, Copy)]
struct RecoveryOverviewLoading(Signal<bool>);

fn focus_recovery_trigger(regenerate: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let id = if regenerate {
            "admin-recovery-regenerate-trigger"
        } else {
            "admin-recovery-original-trigger"
        };
        if let Some(button) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id(id))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = button.focus();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = regenerate;
}

#[component]
fn RecoveryConfirmation(target: RecoveryTarget, regenerate: bool) -> Element {
    let locale = use_locale().current();
    let mut busy = use_context::<Signal<bool>>();
    let mut confirmation = use_context::<Signal<Option<String>>>();
    let mut recovery_request = use_context::<Signal<Option<RecoveryRequest>>>();
    let key = target.confirmation_key(regenerate);
    let request = target.preview_request(regenerate);
    let revision = use_context::<RecoveryPreviewRevision>().0;
    let overview_loading = use_context::<RecoveryOverviewLoading>().0;
    let mut preview = use_resource(move || {
        let request = request.clone();
        let requested_revision = revision();
        async move {
            (
                requested_revision,
                get_admin_personalization_recovery_preview(request).await,
            )
        }
    });
    let preview_result = preview
        .read()
        .as_ref()
        .filter(|(value, _)| *value == revision())
        .map(|(_, result)| result.clone());
    let can_confirm = !overview_loading()
        && preview_result.as_ref().is_some_and(|result| {
            result
                .as_ref()
                .is_ok_and(|data| data.count > 0 && data.gateway_ready)
        });
    let confirm_label = if regenerate {
        "platform_admin.personalization.regenerate_confirm_label"
    } else {
        "platform_admin.personalization.retry_scope_confirm_label"
    };

    rsx! {
        div { class: "et-admin-regeneration-confirm rounded-lg border border-amber-300 bg-amber-50 p-3 text-sm text-gray-900 dark:bg-gray-900 dark:text-gray-100",
            role: "alertdialog",
            tabindex: "-1",
            "aria-label": t(confirm_label, locale),
            onmounted: move |element| async move {
                let _ = element.data().set_focus(true).await;
            },
            onkeydown: move |event| {
                if event.key() == Key::Escape && !busy() {
                    event.stop_propagation();
                    confirmation.set(None);
                    focus_recovery_trigger(regenerate);
                }
            },
            p { class: "font-medium break-words", bdi { "{target.label}" } }
            p { class: "mt-2",
                if regenerate {
                    {t("platform_admin.personalization.regenerate_confirm", locale)}
                } else {
                    {t("platform_admin.personalization.retry_scope_confirm", locale)}
                }
            }
            match preview_result.as_ref() {
                None => rsx! {
                    p { role: "status", class: "mt-2", {t("platform_admin.personalization.loading", locale)} }
                },
                Some(Err(_)) => rsx! {
                    p { role: "alert", class: "mt-2", {t("platform_admin.personalization.recovery_preview_error", locale)} }
                    button { r#type: "button", class: "et-ui-button et-ui-button--secondary et-ui-button--lg",
                        onclick: move |_| preview.restart(),
                        {t("platform_admin.personalization.refresh", locale)}
                    }
                },
                Some(Ok(data)) => rsx! {
                    div { class: "mt-3 space-y-2", "data-testid": "admin-recovery-preview",
                        p { class: "font-semibold",
                            {t("platform_admin.personalization.recovery_eligible", locale)}
                            ": "
                            bdi { "data-testid": "admin-recovery-preview-count", "{data.count}" }
                        }
                        if data.count == 0 {
                            p { {t("platform_admin.personalization.recovery_no_eligible", locale)} }
                        }
                        if !data.gateway_ready {
                            p { role: "alert", {t("platform_admin.personalization.recovery_gateway_unavailable", locale)} }
                        }
                        for (index, group) in data.groups.iter().enumerate() {
                            div { key: "{index}", class: "rounded border border-gray-300 p-2 dark:border-gray-700",
                                p { class: "font-medium", {t("platform_admin.personalization.recovery_original_policy", locale)} " · " bdi { "{group.count}" } }
                                p { class: "break-words",
                                    bdi { "{group.original_profile} · {group.original_model} · {group.original_scope} v{group.original_version}" }
                                    " · "
                                    {delivery_label(&group.original_delivery, locale)}
                                }
                                if regenerate {
                                    p { class: "mt-2 font-medium", {t("platform_admin.personalization.recovery_current_policy", locale)} }
                                    p { class: "break-words",
                                        bdi { {format!("{} · {} · {} v{}", group.current_profile, group.current_model.as_deref().unwrap_or("—"), group.current_scope, group.current_version)} }
                                        " · "
                                        {delivery_label(&group.current_delivery, locale)}
                                    }
                                }
                            }
                        }
                    }
                },
            }
            p { class: "mt-2", {t("platform_admin.personalization.recovery_cost", locale)} }
            div { class: "mt-3 flex flex-wrap gap-2",
                button { r#type: "button",
                    class: "et-ui-button et-ui-button--secondary et-ui-button--lg",
                    disabled: busy(),
                    onclick: move |_| {
                        confirmation.set(None);
                        focus_recovery_trigger(regenerate);
                    },
                    {t("platform_admin.personalization.cancel", locale)}
                }
                button { r#type: "button",
                    class: "et-ui-button et-ui-button--primary et-ui-button--lg",
                    disabled: busy() || !can_confirm,
                    onclick: move |_| {
                        if busy() || confirmation().as_deref() != Some(key.as_str()) {
                            return;
                        }
                        let eligible = !overview_loading()
                            && preview.read().as_ref().is_some_and(|(value, result)| {
                                *value == revision()
                                    && result.as_ref().is_ok_and(|data| data.count > 0 && data.gateway_ready)
                            });
                        if !eligible {
                            return;
                        }
                        busy.set(true);
                        recovery_request.set(Some(RecoveryRequest {
                            confirmation_key: key.clone(),
                            action: target.action(regenerate),
                        }));
                    },
                    if busy() {
                        {t("platform_admin.personalization.retrying", locale)}
                    } else {
                        {t(confirm_label, locale)}
                    }
                }
            }
        }
    }
}

fn original_retry_confirmation_key(
    school_id: &Option<String>,
    teacher_user_id: &Option<String>,
    assignment_id: &Option<String>,
    confirmation_owner: &Option<String>,
) -> String {
    format!(
        "original:{}",
        regeneration_confirmation_key(
            school_id,
            teacher_user_id,
            assignment_id,
            &None,
            confirmation_owner,
        )
    )
}

fn regeneration_confirmation_key(
    school_id: &Option<String>,
    teacher_user_id: &Option<String>,
    assignment_id: &Option<String>,
    job_id: &Option<String>,
    confirmation_owner: &Option<String>,
) -> String {
    // The owner affects only which card renders a dialog; retry requests keep
    // their existing school/teacher/assignment scope semantics.
    format!("{school_id:?}:{teacher_user_id:?}:{assignment_id:?}:{job_id:?}:{confirmation_owner:?}")
}

fn overview_has_active_jobs(data: &AdminPersonalizationOverviewDto) -> bool {
    data.summaries
        .iter()
        .find(|summary| {
            summary.school_id.is_none()
                && summary.teacher_user_id.is_none()
                && summary.assignment_id.is_none()
        })
        .is_some_and(|summary| summary.queued > 0 || summary.running > 0)
}

#[cfg(target_arch = "wasm32")]
fn admin_document_visible() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| {
            js_sys::Reflect::get(document.as_ref(), &"hidden".into())
                .ok()
                .and_then(|hidden| hidden.as_bool())
        })
        .is_some_and(|hidden| !hidden)
}

#[component]
pub fn PlatformPersonalizationSection() -> Element {
    let locale = use_locale().current();
    // Persistent across overview/resource refreshes and keyed policy card mounts.
    // The same scope can only have one pending new-execution confirmation.
    let mut active_confirmation = use_signal(|| None::<String>);
    use_context_provider(|| active_confirmation);
    // All recovery intents share one section-owned single-flight lock. Policy
    // saves retain their independent state; recovery cannot overlap recovery.
    let mut recovery_pending = use_signal(|| false);
    use_context_provider(|| recovery_pending);
    let mut recovery_request = use_signal(|| None::<RecoveryRequest>);
    use_context_provider(|| recovery_request);
    let mut recovery_outcome = use_signal(|| None::<RecoveryOutcome>);
    let mut selected_school = use_signal(|| None::<(String, String)>);
    // Explicit refresh generation makes the school-selection fetch deterministic.
    // Relying only on implicit resource dependency tracking can leave the resource
    // at its initial empty result when a school is selected after first render.
    let mut teacher_refresh_generation = use_signal(|| 0_u64);
    let mut last_saved_policy = use_signal(|| None::<(String, String, i32)>);
    // Preserve the last successful snapshot through refreshes. All refresh
    // triggers coalesce here; a read is never restarted while one is in flight.
    let mut last_overview = use_signal(|| None::<(AdminPersonalizationOverviewDto, String)>);
    let mut overview_loading = use_signal(|| true);
    use_context_provider(|| RecoveryOverviewLoading(overview_loading));
    let mut preview_revision = use_signal(|| 0_u64);
    use_context_provider(|| RecoveryPreviewRevision(preview_revision));
    let mut overview_error = use_signal(|| false);
    let mut refresh_requested = use_signal(|| false);
    let mut poll_epoch = use_signal(|| 0_u64);
    let mut overview = use_resource(move || async move {
        match get_admin_personalization_overview().await {
            Ok(data) => {
                last_overview.set(Some((data, chrono::Utc::now().to_rfc3339())));
                overview_error.set(false);
            }
            Err(_) => {
                overview_error.set(true);
                active_confirmation.set(None);
            }
        }
        overview_loading.set(false);
    });
    use_effect(move || {
        if refresh_requested() && !overview_loading() {
            refresh_requested.set(false);
            overview_loading.set(true);
            if active_confirmation.peek().is_some() {
                let next_revision = preview_revision.peek().saturating_add(1);
                preview_revision.set(next_revision);
            }
            overview.restart();
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        use gloo_timers::future::TimeoutFuture;
        let mut polling = use_signal(|| false);
        let mut started_epoch = use_signal(|| None::<u64>);
        use_effect(move || {
            let active = last_overview
                .read()
                .as_ref()
                .is_some_and(|(data, _)| overview_has_active_jobs(data));
            if !active {
                if started_epoch().is_some() {
                    started_epoch.set(None);
                }
                return;
            }
            let epoch = poll_epoch();
            if polling() || started_epoch() == Some(epoch) {
                return;
            }
            started_epoch.set(Some(epoch));
            polling.set(true);
            spawn(async move {
                // Bounded observation window, with slower reads as work
                // continues. A manual/focus refresh starts a new window.
                for delay in [
                    1_000_u32, 2_000, 4_000, 5_000, 5_000, 5_000, 5_000, 5_000, 10_000, 10_000,
                    10_000, 10_000, 10_000, 10_000, 10_000, 10_000, 10_000,
                ] {
                    TimeoutFuture::new(delay).await;
                    let active = last_overview
                        .read()
                        .as_ref()
                        .is_some_and(|(data, _)| overview_has_active_jobs(data));
                    if !active {
                        break;
                    }
                    // Do not replace a pending confirmation or overlap a read.
                    // Errors retain the last checked timestamp and back off.
                    if admin_document_visible()
                        && !overview_loading()
                        && !recovery_pending()
                        && active_confirmation().is_none()
                    {
                        refresh_requested.set(true);
                    }
                }
                polling.set(false);
            });
        });

        use wasm_bindgen::{closure::Closure, JsCast};
        let listeners = use_hook(move || {
            let window = web_sys::window()?;
            let document = window.document()?;
            let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                if admin_document_visible() {
                    if !recovery_pending() {
                        refresh_requested.set(true);
                    }
                    poll_epoch.set(poll_epoch().saturating_add(1));
                }
            });
            window
                .add_event_listener_with_callback("focus", listener.as_ref().unchecked_ref())
                .ok()?;
            if document
                .add_event_listener_with_callback(
                    "visibilitychange",
                    listener.as_ref().unchecked_ref(),
                )
                .is_err()
            {
                let _ = window.remove_event_listener_with_callback(
                    "focus",
                    listener.as_ref().unchecked_ref(),
                );
                return None;
            }
            Some(std::rc::Rc::new((window, document, listener)))
        });
        use_drop(move || {
            if let Some(listeners) = listeners {
                let (window, document, callback) = listeners.as_ref();
                let _ = window.remove_event_listener_with_callback(
                    "focus",
                    callback.as_ref().unchecked_ref(),
                );
                let _ = document.remove_event_listener_with_callback(
                    "visibilitychange",
                    callback.as_ref().unchecked_ref(),
                );
            }
        });
    }

    use_effect(move || {
        let Some(request) = recovery_request() else {
            return;
        };
        recovery_request.set(None);
        recovery_outcome.set(None);
        spawn(async move {
            let error_key = request.action.error_key();
            let result = match request.action {
                RecoveryAction::OriginalScope(scope) => {
                    retry_admin_personalization_failed_scope(scope).await
                }
                RecoveryAction::RegenerateScope(scope) => {
                    regenerate_admin_personalization_with_current_policy(scope).await
                }
                RecoveryAction::OriginalJob(job_id) => {
                    retry_admin_personalization_job(job_id).await.map(|()| 1)
                }
                RecoveryAction::RegenerateJob(job_id) => {
                    regenerate_admin_personalization_job_with_current_policy(job_id)
                        .await
                        .map(|()| 1)
                }
            };
            if active_confirmation().as_deref() == Some(request.confirmation_key.as_str()) {
                active_confirmation.set(None);
            }
            recovery_outcome.set(Some(RecoveryOutcome {
                count: result.ok(),
                error_key,
            }));
            // Even an ambiguous transport failure is reconciled by a fresh
            // authorized read. Never automatically repeat a mutation.
            refresh_requested.set(true);
            poll_epoch.set(poll_epoch().saturating_add(1));
            recovery_pending.set(false);
        });
    });
    let mut teachers = use_resource(move || {
        let _generation = teacher_refresh_generation();
        let selected = selected_school();
        async move {
            match selected {
                Some((school_id, _)) => list_admin_personalization_teachers(school_id).await,
                None => Ok(Vec::new()),
            }
        }
    });

    rsx! {
        DashboardSection {
            title: t("platform_admin.personalization.title", locale),
            description: Some(t("platform_admin.personalization.description", locale)),
            children: rsx! {
                div { class: "et-admin-personalization space-y-6",
                    div { class: "flex flex-wrap items-center justify-between gap-3",
                        if let Some((_, checked_at)) = last_overview.read().as_ref() {
                            p { class: "text-sm", "data-testid": "admin-overview-last-checked",
                                {t("platform_admin.personalization.overview_last_checked", locale)}
                                ": "
                                bdi { "data-checked-at": "{checked_at}", {format_product_datetime_text(checked_at, locale)} }
                            }
                        }
                        button {
                            r#type: "button",
                            class: "et-ui-button et-ui-button--secondary et-ui-button--lg",
                            disabled: overview_loading() || recovery_pending(),
                            onclick: move |_| {
                                refresh_requested.set(true);
                                poll_epoch.set(poll_epoch().saturating_add(1));
                                if selected_school().is_some() {
                                    teacher_refresh_generation
                                        .set(teacher_refresh_generation().saturating_add(1));
                                }
                            },
                            {t("platform_admin.personalization.refresh", locale)}
                        }
                    }

                    if let Some(outcome) = recovery_outcome() {
                        if let Some(count) = outcome.count {
                            p { class: "et-ui-card p-3 text-sm", role: "status", "data-testid": "admin-recovery-result",
                                if count == 0 {
                                    {t("platform_admin.personalization.recovery_zero", locale)}
                                } else {
                                    {t("platform_admin.personalization.recovery_count", locale)}
                                    ": "
                                    bdi { "{count}" }
                                }
                            }
                        } else {
                            p { class: "et-ui-card p-3 text-sm text-red-700 dark:text-red-300", role: "alert", "data-testid": "admin-recovery-result",
                                {t(outcome.error_key, locale)}
                            }
                        }
                    }

                    if overview_error() {
                        div { class: "rounded-lg bg-red-50 p-4 text-sm text-red-700 dark:bg-red-900/20 dark:text-red-200", role: "alert",
                            p { {t("platform_admin.personalization.load_error", locale)} }
                            if last_overview.read().is_some() {
                                p { {t("platform_admin.personalization.overview_stale", locale)} }
                            }
                        }
                    }
                    match last_overview.read().as_ref() {
                        None => rsx! {
                            if overview_loading() {
                                p { class: "text-gray-500", role: "status",
                                    {t("platform_admin.personalization.loading", locale)}
                                }
                            }
                        },
                        Some((data, _)) => rsx! {
                            CapabilityPanel { capability: data.capability.clone() }

                            section { class: "et-ui-card space-y-3 p-5",
                                div { class: "flex flex-wrap items-center justify-between gap-3",
                                    h2 { class: "text-lg font-semibold text-gray-900 dark:text-white",
                                        {t("platform_admin.personalization.queue_summary", locale)}
                                    }
                                }
                                div { "aria-live": "polite", "data-testid": "admin-current-queue",
                                    QueueSummaryStrip {
                                        summary: scope_summary(&data.summaries, None, None, None),
                                    }
                                }
                            }

                            if let Some((school_name, saved_profile, version)) = last_saved_policy() {
                                p { class: "rounded-lg border border-green-300 px-3 py-2 text-sm", role: "status",
                                    {format!("{}: {} · {} · v{}", t("platform_admin.personalization.persisted_profile", locale), school_name, saved_profile, version)}
                                }
                            }
                            details { class: "et-ui-card p-4 space-y-4", "data-testid": "admin-personalization-policies",
                                summary { class: "min-h-[44px] cursor-pointer font-semibold",
                                    {t("platform_admin.personalization.policies_section", locale)}
                                }
                            section { class: "space-y-3",
                                h2 { class: "text-lg font-semibold text-gray-900 dark:text-white",
                                    {t("platform_admin.personalization.schools", locale)}
                                }
                                div { class: "et-admin-policy-grid grid grid-cols-1 gap-4 xl:grid-cols-2",
                                    for policy in data.schools.iter() {
                                        SchoolPolicyCard {
                                            key: "{policy.school_id}-{policy.policy_version}",
                                            policy: policy.clone(),
                                            methods: data.methods.clone(),
                                            summary: scope_summary(
                                                &data.summaries,
                                                Some(policy.school_id.as_str()),
                                                None,
                                                None,
                                            ),
                                            on_saved: move |saved: AdminSchoolPersonalizationPolicyDto| {
                                                last_saved_policy.set(Some((
                                                    saved.school_name,
                                                    saved.llm_profile_id,
                                                    saved.policy_version,
                                                )));
                                                active_confirmation.set(None);
                                                refresh_requested.set(true);
                                                poll_epoch.set(poll_epoch().saturating_add(1));
                                                if selected_school().is_some() {
                                                    teacher_refresh_generation
                                                        .set(teacher_refresh_generation().saturating_add(1));
                                                }
                                            },
                                            on_manage_teachers: move |selection| {
                                                selected_school.set(Some(selection));
                                                teacher_refresh_generation
                                                    .set(teacher_refresh_generation().saturating_add(1));
                                            },
                                        }
                                    }
                                }
                            }

                            if let Some((_, school_name)) = selected_school() {
                                section { class: "space-y-3",
                                    div { class: "flex flex-wrap items-center justify-between gap-2",
                                        h2 { class: "text-lg font-semibold text-gray-900 dark:text-white",
                                            {format!("{} · {}", t("platform_admin.personalization.teachers", locale), school_name)}
                                        }
                                        button {
                                            r#type: "button",
                                            class: "rounded-lg border border-gray-300 px-3 py-1.5 text-sm dark:border-gray-700",
                                            onclick: move |_| selected_school.set(None),
                                            "×"
                                        }
                                    }
                                    match teachers.read().as_ref() {
                                        None => rsx! {
                                            p { class: "text-sm text-gray-500", {t("platform_admin.personalization.loading", locale)} }
                                        },
                                        Some(Err(_)) => rsx! {
                                            p { class: "text-sm text-red-600", role: "alert", {t("platform_admin.personalization.load_error", locale)} }
                                        },
                                        Some(Ok(items)) if items.is_empty() => rsx! {
                                            div { class: "et-ui-card p-5 text-sm text-gray-500",
                                                {t("platform_admin.personalization.no_teachers", locale)}
                                            }
                                        },
                                        Some(Ok(items)) => rsx! {
                                            div { class: "et-admin-policy-grid grid grid-cols-1 gap-4 xl:grid-cols-2",
                                                for item in items.iter() {
                                                    TeacherPolicyCard {
                                                        key: "{item.teacher_id}-{item.override_version}-{item.effective_version}-{item.effective_enabled}-{item.effective_paused}-{item.effective_llm_profile_id}-{item.effective_delivery_policy}",
                                                        policy: item.clone(),
                                                        methods: data.methods.clone(),
                                                        summary: scope_summary(
                                                            &data.summaries,
                                                            Some(item.school_id.as_str()),
                                                            Some(item.teacher_user_id.as_str()),
                                                            None,
                                                        ),
                                                        on_saved: move |_| {
                                                            teacher_refresh_generation
                                                                .set(teacher_refresh_generation().saturating_add(1));
                                                            active_confirmation.set(None);
                                                            refresh_requested.set(true);
                                                            poll_epoch.set(poll_epoch().saturating_add(1));
                                                        },
                                                    }
                                                }
                                            }
                                        },
                                    }
                                }
                            }

                            }

                            section { class: "space-y-3",
                                h2 { class: "text-lg font-semibold text-gray-900 dark:text-white",
                                    {t("platform_admin.personalization.jobs", locale)}
                                }
                                RecoveryPanel {
                                    schools: data.schools.clone(),
                                    summaries: data.summaries.clone(),
                                    jobs: data.recent_jobs.clone(),
                                    stale: overview_error(),
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

#[component]
fn CapabilityPanel(
    capability: api::server_functions::admin_personalization_functions::AdminPersonalizationCapabilityDto,
) -> Element {
    let locale = use_locale().current();
    let gateway_state = if capability.gateway_reachable {
        t("platform_admin.personalization.reachable", locale)
    } else {
        t("platform_admin.personalization.unreachable", locale)
    };
    let gateway_class = if capability.gateway_reachable {
        "bg-green-100 text-green-800 dark:bg-green-900/30 dark:text-green-200"
    } else {
        "bg-red-100 text-red-800 dark:bg-red-900/30 dark:text-red-200"
    };

    rsx! {
        section { class: "et-ui-card p-5",
            div { class: "flex flex-wrap items-center justify-between gap-3",
                h2 { class: "text-lg font-semibold text-gray-900 dark:text-white",
                    {t("platform_admin.personalization.capability", locale)}
                }
                span { class: "rounded-full px-2.5 py-1 text-xs font-semibold {gateway_class}",
                    {format!("{}: {}", t("platform_admin.personalization.gateway", locale), gateway_state)}
                }
            }
            dl { class: "mt-3 grid grid-cols-1 gap-2 text-sm sm:grid-cols-3",
                CompactField { label: t("platform_admin.personalization.configured", locale), value: if capability.gateway_reachable { yes_no(capability.configured, locale) } else { t("platform_admin.personalization.gateway_unknown", locale) } }
                CompactField { label: t("platform_admin.personalization.circuit", locale), value: capability.circuit }
                CompactField { label: t("platform_admin.personalization.last_provider_verified", locale), value: capability.last_provider_verified_at.map(|value| format_product_datetime_text(&value, locale)).unwrap_or_else(|| t("platform_admin.personalization.gateway_unknown", locale)) }
            }
            details { class: "mt-3 border-t border-gray-200 pt-2 dark:border-gray-700",
                summary { class: "min-h-[44px] cursor-pointer font-medium",
                    {t("platform_admin.personalization.capability_details", locale)}
                }
                dl { class: "grid grid-cols-1 gap-2 text-sm sm:grid-cols-2",
                    CompactField { label: t("platform_admin.personalization.mode", locale), value: capability.llm_mode }
                    CompactField { label: t("platform_admin.personalization.profile", locale), value: capability.llm_profile }
                    CompactField { label: t("platform_admin.personalization.provider", locale), value: capability.provider }
                    CompactField { label: t("platform_admin.personalization.model", locale), value: capability.model }
                }
            }
        }
    }
}

#[component]
fn SchoolPolicyCard(
    policy: AdminSchoolPersonalizationPolicyDto,
    methods: Vec<AdminPersonalizationMethodDto>,
    summary: Option<AdminPersonalizationScopeSummaryDto>,
    on_saved: EventHandler<AdminSchoolPersonalizationPolicyDto>,
    on_manage_teachers: EventHandler<(String, String)>,
) -> Element {
    let locale = use_locale().current();
    let initial_enabled = policy.enabled;
    let initial_paused = policy.paused;
    let initial_profile = policy.llm_profile_id.clone();
    let initial_delivery = policy.delivery_policy.clone();
    let initial_specialization_instructions = policy.specialization_instructions.clone();
    let school_id = policy.school_id.clone();
    let school_name = policy.school_name.clone();

    let mut enabled = use_signal(move || initial_enabled);
    let mut paused = use_signal(move || initial_paused);
    let mut profile = use_signal(move || initial_profile);
    let mut delivery = use_signal(move || initial_delivery);
    let mut specialization_instructions = use_signal(move || initial_specialization_instructions);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| false);

    rsx! {
        article { class: "et-ui-card et-admin-policy-card p-5",
            div { class: "flex flex-wrap items-start justify-between gap-3",
                div {
                    h3 { class: "font-semibold text-gray-900 dark:text-white", "{policy.school_name}" }
                    p { class: "mt-1 text-xs text-gray-500",
                        {format!("{} · v{}", t("platform_admin.personalization.effective", locale), policy.policy_version)}
                    }
                    p { class: "mt-1 break-all text-sm", "data-testid": "saved-school-profile",
                        {t("platform_admin.personalization.saved_profile", locale)}
                        ": "
                        bdi { "{policy.llm_profile_id}" }
                    }
                }
                button {
                    r#type: "button",
                    class: "rounded-lg border border-gray-300 px-3 py-1.5 text-sm font-medium dark:border-gray-700",
                    onclick: move |_| on_manage_teachers.call((school_id.clone(), school_name.clone())),
                    {t("platform_admin.personalization.manage_teachers", locale)}
                }
            }

            div { class: "mt-4 space-y-3",
                QueueSummaryStrip { summary }
            }

            div { class: "et-admin-policy-fields mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2",
                label { class: "flex items-center gap-2 text-sm",
                    input {
                        r#type: "checkbox",
                        checked: enabled(),
                        disabled: busy(),
                        onchange: move |event| enabled.set(event.checked()),
                    }
                    span { {t("platform_admin.personalization.enabled", locale)} }
                }
                label { class: "flex items-center gap-2 text-sm",
                    input {
                        r#type: "checkbox",
                        checked: paused(),
                        disabled: busy(),
                        onchange: move |event| paused.set(event.checked()),
                    }
                    span { {t("platform_admin.personalization.paused", locale)} }
                }
                label { class: "text-sm",
                    span { class: "mb-1 block font-medium", {t("platform_admin.personalization.profile", locale)} }
                    select {
                        class: "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                        value: "{profile}",
                        disabled: busy(),
                        onchange: move |event| profile.set(event.value()),
                        if !methods.iter().any(|method| method.profile_id == profile()) {
                            option {
                                value: "{profile}",
                                selected: true,
                                {format!("{} · {}", profile(), t("platform_admin.personalization.profile_not_available", locale))}
                            }
                        }
                        for method in methods.iter() {
                            option {
                                value: "{method.profile_id}",
                                selected: profile() == method.profile_id,
                                "{method.profile_id} · {method.model}"
                            }
                        }
                    }
                }
                label { class: "text-sm",
                    span { class: "mb-1 block font-medium", {t("platform_admin.personalization.delivery", locale)} }
                    select {
                        class: "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                        value: "{delivery}",
                        disabled: busy(),
                        onchange: move |event| delivery.set(event.value()),
                        option { value: "require_personalized", {t("platform_admin.personalization.require_personalized", locale)} }
                        option { value: "allow_original_fallback", {t("platform_admin.personalization.allow_fallback", locale)} }
                    }
                }
                label { class: "text-sm sm:col-span-2",
                    span { class: "mb-1 block font-medium", {t("platform_admin.personalization.specialization_instructions", locale)} }
                    textarea {
                        class: "min-h-32 w-full rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900",
                        value: "{specialization_instructions}",
                        maxlength: "4000",
                        disabled: busy(),
                        oninput: move |event| specialization_instructions.set(event.value()),
                    }
                    span { class: "mt-1 block text-xs text-gray-500",
                        {t("platform_admin.personalization.specialization_instructions_help", locale)}
                    }
                }
            }
            if error() {
                p { class: "mt-3 text-sm text-red-600", role: "alert",
                    {t("platform_admin.personalization.save_error", locale)}
                }
            }
            button {
                r#type: "button",
                class: "mt-4 rounded-lg bg-primary px-4 py-2 text-sm font-semibold text-white disabled:opacity-50",
                disabled: busy(),
                onclick: move |_| {
                    if busy() {
                        return;
                    }
                    busy.set(true);
                    error.set(false);
                    let request = SetAdminSchoolPersonalizationPolicyRequest {
                        school_id: policy.school_id.clone(),
                        enabled: enabled(),
                        paused: paused(),
                        llm_profile_id: profile(),
                        delivery_policy: delivery(),
                        specialization_instructions: specialization_instructions(),
                    };
                    spawn(async move {
                        match set_admin_school_personalization_policy(request).await {
                            Ok(saved) => {
                                // Use the persisted server-authoritative profile,
                                // not the prior browser selection or old job snapshot.
                                profile.set(saved.llm_profile_id.clone());
                                on_saved.call(saved);
                            }
                            Err(_) => error.set(true),
                        }
                        busy.set(false);
                    });
                },
                if busy() {
                    {t("platform_admin.personalization.saving", locale)}
                } else {
                    {t("platform_admin.personalization.save", locale)}
                }
            }
        }
    }
}

#[component]
fn TeacherPolicyCard(
    policy: AdminTeacherPersonalizationPolicyDto,
    methods: Vec<AdminPersonalizationMethodDto>,
    summary: Option<AdminPersonalizationScopeSummaryDto>,
    on_saved: EventHandler,
) -> Element {
    let locale = use_locale().current();
    let initial_mode = policy.mode.clone();
    let initial_enabled = policy.enabled_override.unwrap_or(policy.effective_enabled);
    let initial_paused = policy.paused_override.unwrap_or(policy.effective_paused);
    let initial_profile = policy
        .llm_profile_id_override
        .clone()
        .unwrap_or_else(|| policy.effective_llm_profile_id.clone());
    let initial_delivery = policy
        .delivery_policy_override
        .clone()
        .unwrap_or_else(|| policy.effective_delivery_policy.clone());

    let mut mode = use_signal(move || initial_mode);
    let mut enabled = use_signal(move || initial_enabled);
    let mut paused = use_signal(move || initial_paused);
    let mut profile = use_signal(move || initial_profile);
    let mut delivery = use_signal(move || initial_delivery);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| false);

    rsx! {
        article { class: "et-ui-card et-admin-policy-card p-5",
            h3 { class: "font-semibold text-gray-900 dark:text-white", "{policy.teacher_name}" }
            p { class: "mt-1 text-xs text-gray-500", "data-testid": "effective-teacher-policy",
                {format!(
                    "{}: {} · {} · {}",
                    t("platform_admin.personalization.effective", locale),
                    policy.effective_scope,
                    policy.effective_llm_profile_id,
                    delivery_label(&policy.effective_delivery_policy, locale),
                )}
            }

            div { class: "mt-4 space-y-3",
                QueueSummaryStrip { summary }
            }

            label { class: "mt-4 block text-sm",
                span { class: "mb-1 block font-medium", {t("platform_admin.personalization.teachers", locale)} }
                select {
                    class: "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                    value: "{mode}",
                    disabled: busy(),
                    onchange: move |event| mode.set(event.value()),
                    option { value: "inherit", selected: mode() == "inherit", {t("platform_admin.personalization.inherit", locale)} }
                    option { value: "override", selected: mode() == "override", {t("platform_admin.personalization.override", locale)} }
                }
            }

            if mode() == "override" {
                div { class: "et-admin-policy-fields mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2",
                    label { class: "flex items-center gap-2 text-sm",
                        input {
                            r#type: "checkbox",
                            checked: enabled(),
                            disabled: busy(),
                            onchange: move |event| enabled.set(event.checked()),
                        }
                        span { {t("platform_admin.personalization.enabled", locale)} }
                    }
                    label { class: "flex items-center gap-2 text-sm",
                        input {
                            r#type: "checkbox",
                            checked: paused(),
                            disabled: busy(),
                            onchange: move |event| paused.set(event.checked()),
                        }
                        span { {t("platform_admin.personalization.paused", locale)} }
                    }
                    label { class: "text-sm",
                        span { class: "mb-1 block font-medium", {t("platform_admin.personalization.profile", locale)} }
                        select {
                            class: "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            value: "{profile}",
                            disabled: busy(),
                            onchange: move |event| profile.set(event.value()),
                            if !methods.iter().any(|method| method.profile_id == profile()) {
                                option {
                                    value: "{profile}",
                                    selected: true,
                                    {format!("{} · {}", profile(), t("platform_admin.personalization.profile_not_available", locale))}
                                }
                            }
                            for method in methods.iter() {
                                option {
                                    value: "{method.profile_id}",
                                    selected: profile() == method.profile_id,
                                    "{method.profile_id} · {method.model}"
                                }
                            }
                        }
                    }
                    label { class: "text-sm",
                        span { class: "mb-1 block font-medium", {t("platform_admin.personalization.delivery", locale)} }
                        select {
                            class: "w-full rounded-lg border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900",
                            value: "{delivery}",
                            disabled: busy(),
                            onchange: move |event| delivery.set(event.value()),
                            option { value: "require_personalized", {t("platform_admin.personalization.require_personalized", locale)} }
                            option { value: "allow_original_fallback", {t("platform_admin.personalization.allow_fallback", locale)} }
                        }
                    }
                }
            }

            if error() {
                p { class: "mt-3 text-sm text-red-600", role: "alert",
                    {t("platform_admin.personalization.save_error", locale)}
                }
            }
            button {
                r#type: "button",
                class: "mt-4 rounded-lg bg-primary px-4 py-2 text-sm font-semibold text-white disabled:opacity-50",
                disabled: busy(),
                onclick: move |_| {
                    if busy() {
                        return;
                    }
                    busy.set(true);
                    error.set(false);
                    let override_mode = mode() == "override";
                    let request = SetAdminTeacherPersonalizationPolicyRequest {
                        teacher_id: policy.teacher_id.clone(),
                        mode: mode(),
                        enabled_override: override_mode.then(|| enabled()),
                        paused_override: override_mode.then(|| paused()),
                        llm_profile_id_override: override_mode.then(|| profile()),
                        delivery_policy_override: override_mode.then(|| delivery()),
                    };
                    spawn(async move {
                        match set_admin_teacher_personalization_policy(request).await {
                            Ok(_) => on_saved.call(()),
                            Err(_) => error.set(true),
                        }
                        busy.set(false);
                    });
                },
                if busy() {
                    {t("platform_admin.personalization.saving", locale)}
                } else {
                    {t("platform_admin.personalization.save", locale)}
                }
            }
        }
    }
}

#[component]
fn PersonalizationJobCard(
    job: AdminPersonalizationJobDto,
    expanded: bool,
    on_inspect: EventHandler<String>,
) -> Element {
    let locale = use_locale().current();
    let busy = use_context::<Signal<bool>>();
    let job_id = job.job_id.clone();
    let last_event = job
        .completed_at
        .as_deref()
        .or(job.heartbeat_at.as_deref())
        .or(job.started_at.as_deref())
        .unwrap_or(&job.created_at);
    let first_provider_attempt = job
        .gateway_failures
        .iter()
        .filter(|failure| {
            matches!(
                failure.provider_dispatch_state.as_str(),
                "attempted" | "responded"
            )
        })
        .min_by(|a, b| {
            a.recorded_at
                .cmp(&b.recorded_at)
                .then_with(|| a.request_id.cmp(&b.request_id))
        })
        .map(|failure| failure.request_id.clone());
    let mut ordered_failures: Vec<_> = job.gateway_failures.iter().collect();
    if let Some(id) = &first_provider_attempt {
        if let Some(index) = ordered_failures.iter().position(|f| &f.request_id == id) {
            let first = ordered_failures.remove(index);
            ordered_failures.insert(0, first);
        }
    }
    let next_action_key = if !job.is_current {
        "platform_admin.personalization.next_history"
    } else {
        match (job.status.as_str(), job.processing_stage.as_str()) {
            ("queued", "paused") => "platform_admin.personalization.next_paused",
            ("queued" | "running", _) => "platform_admin.personalization.next_wait",
            ("failed" | "cancelled", _) => "platform_admin.personalization.next_recovery",
            ("succeeded", _) => "platform_admin.personalization.next_ready",
            _ => "platform_admin.personalization.next_unknown",
        }
    };
    let prompt_tokens = job
        .prompt_tokens
        .map(|value| value.to_string())
        .unwrap_or_else(|| "—".to_string());
    let completion_tokens = job
        .completion_tokens
        .map(|value| value.to_string())
        .unwrap_or_else(|| "—".to_string());
    let total_tokens = job
        .total_tokens
        .map(|value| value.to_string())
        .unwrap_or_else(|| "—".to_string());

    rsx! {
        article { class: "et-ui-card min-w-0 p-4 break-words", "data-testid": "admin-personalization-job",
            div { class: "flex flex-wrap items-start justify-between gap-3",
                div {
                    h3 { class: "font-semibold text-gray-900 dark:text-white", "{job.assignment_title}" }
                    p { class: "mt-1 text-sm text-gray-500", "{job.school_name} · {job.teacher_name}" }
                    p { class: "mt-1 text-xs text-gray-600 dark:text-gray-300",
                        {t("platform_admin.personalization.student_ref", locale)}
                        ": "
                        bdi { "{job.student_reference}" }
                    }
                }
                div { class: "flex flex-wrap gap-2",
                    span { class: "rounded-full bg-gray-100 px-2.5 py-1 text-xs font-semibold dark:bg-gray-800",
                        {format!("{}: {}", t("platform_admin.personalization.status", locale), stage_label(&job.status, locale))}
                    }
                    if !job.is_current {
                        span { class: "rounded-full bg-gray-100 px-2.5 py-1 text-xs font-semibold dark:bg-gray-800",
                            {t("platform_admin.personalization.recovery_historical", locale)}
                        }
                    }
                    span { class: "rounded-full bg-blue-50 px-2.5 py-1 text-xs font-semibold text-blue-800 dark:bg-blue-900/20 dark:text-blue-200",
                        {format!("{}: {}", t("platform_admin.personalization.stage", locale), stage_label(&job.processing_stage, locale))}
                    }
                }
            }

            div { class: "mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-sm",
                p { class: "break-words", bdi { "{job.model_name}" } }
                p {
                    {t("platform_admin.personalization.attempts", locale)}
                    ": "
                    bdi { "{job.attempt_count}" }
                }
                p {
                    {t("platform_admin.personalization.last_event", locale)}
                    ": "
                    bdi { {format_product_datetime_text(last_event, locale)} }
                }
            }
            button { r#type: "button",
                class: "et-ui-button et-ui-button--secondary et-ui-button--lg mt-3",
                "data-testid": "admin-job-details-toggle",
                "aria-expanded": "{expanded}",
                "aria-controls": "admin-job-details-{job.job_id}",
                disabled: busy(),
                onclick: move |_| on_inspect.call(job_id.clone()),
                if expanded {
                    {t("platform_admin.personalization.job_hide_details", locale)}
                } else {
                    {t("platform_admin.personalization.job_view_details", locale)}
                }
            }
            if expanded {
                div { id: "admin-job-details-{job.job_id}", class: "mt-3 border-t border-gray-200 pt-3 dark:border-gray-700",
            dl { class: "mt-4 grid grid-cols-1 gap-3 text-sm sm:grid-cols-2 xl:grid-cols-4",
                CompactField {
                    label: t("platform_admin.personalization.profile", locale),
                    value: format!("{} · {} · {}", job.llm_profile_id, job.llm_provider, job.model_name),
                }
                CompactField {
                    label: t("platform_admin.personalization.delivery", locale),
                    value: format!("{} v{} · {}", job.policy_scope, job.policy_version, delivery_label(&job.delivery_policy, locale)),
                }
                CompactField {
                    label: t("platform_admin.personalization.generation", locale),
                    value: format!("v{}", job.execution_generation),
                }
                CompactField {
                    label: t("platform_admin.personalization.attempts", locale),
                    value: job.attempt_count.to_string(),
                }
                CompactField {
                    label: t("platform_admin.personalization.tokens", locale),
                    value: format!("{prompt_tokens} / {completion_tokens} / {total_tokens}"),
                }
            }

            if let Some(previous) = job.supersedes_job_id.as_ref() {
                p { class: "mt-2 break-all text-xs text-gray-500", dir: "ltr",
                    {format!("{}: {}", t("platform_admin.personalization.previous_execution", locale), previous)}
                }
            }
            section { class: "mt-4 rounded-lg border border-gray-200 p-3 text-sm dark:border-gray-700",
                p { class: "font-medium", {t("platform_admin.personalization.next_action", locale)} }
                p { class: "mt-1", "data-testid": "admin-job-next-action", {t(next_action_key, locale)} }
                h4 { class: "mt-4 font-medium", {t("platform_admin.personalization.execution_timeline", locale)} }
                ol { class: "mt-2 space-y-2", "data-testid": "admin-job-timeline",
                    for (label, timestamp) in [
                        ("platform_admin.personalization.created_at", Some(job.created_at.as_str())),
                        ("platform_admin.personalization.started_at", job.started_at.as_deref()),
                        ("platform_admin.personalization.heartbeat_at", job.heartbeat_at.as_deref()),
                        ("platform_admin.personalization.completed_at", job.completed_at.as_deref()),
                    ] {
                        li { class: "flex flex-wrap items-baseline justify-between gap-2 border-b border-gray-200 pb-2 dark:border-gray-700",
                            span { {t(label, locale)} }
                            if let Some(timestamp) = timestamp {
                                bdi { class: "break-all", "data-recorded-at": "{timestamp}",
                                    {format_product_datetime_text(timestamp, locale)}
                                }
                            } else {
                                span { class: "text-sm", {t("platform_admin.personalization.gateway_unknown", locale)} }
                            }
                        }
                    }
                }
                details { class: "mt-3",
                    summary { class: "min-h-[44px] cursor-pointer font-medium", {t("platform_admin.personalization.diagnostic_job_id", locale)} }
                    p { class: "break-all", "data-testid": "admin-job-reference", bdi { "{job.job_id}" } }
                    CopyDiagnosticReference { reference: job.job_id.clone(), job_reference: true }
                }
            }

            details { class: "mt-4 rounded-lg border border-gray-200 p-3 text-sm dark:border-gray-700",
                summary { class: "min-h-[44px] cursor-pointer font-medium",
                    {t("platform_admin.personalization.context", locale)}
                }
                dl { class: "mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3",
                    CompactField {
                        label: t("platform_admin.personalization.talent", locale),
                        value: job.talent_profile_present.map(|value| yes_no(value, locale)).unwrap_or_else(|| "—".to_string()),
                    }
                    CompactField {
                        label: t("platform_admin.personalization.teacher_reports", locale),
                        value: job.teacher_report_count.map(|value| value.to_string()).unwrap_or_else(|| "—".to_string()),
                    }
                    CompactField {
                        label: t("platform_admin.personalization.performance", locale),
                        value: job.performance_context_present.map(|value| yes_no(value, locale)).unwrap_or_else(|| "—".to_string()),
                    }
                    CompactField {
                        label: t("platform_admin.personalization.class_chunks", locale),
                        value: job.class_material_chunk_count.map(|value| value.to_string()).unwrap_or_else(|| "—".to_string()),
                    }
                    CompactField {
                        label: t("platform_admin.personalization.knowledge_chunks", locale),
                        value: job.governed_knowledge_chunk_count.map(|value| value.to_string()).unwrap_or_else(|| "—".to_string()),
                    }
                    CompactField {
                        label: t("platform_admin.personalization.changed", locale),
                        value: job.generated_content_changed.map(|value| yes_no(value, locale)).unwrap_or_else(|| "—".to_string()),
                    }
                }
            }

            if job.last_error_code.is_some() {
                div { class: "mt-4 rounded-lg bg-red-50 p-3 text-sm text-red-800 dark:bg-red-900/20 dark:text-red-200",
                    p { class: "font-medium", {t("platform_admin.personalization.error", locale)} }
                    p { class: "mt-1", "{failure_label(job.last_error_code.as_deref(), locale)}" }
                    details { class: "mt-2",
                        summary { class: "min-h-[44px] cursor-pointer", {t("platform_admin.personalization.diagnostic_details", locale)} }
                        p { class: "mt-2 break-all",
                            {t("platform_admin.personalization.diagnostic_code", locale)}
                            ": "
                            bdi { "{job.last_error_code.as_deref().unwrap_or(\"—\")}" }
                        }
                        p { class: "mt-1 break-all",
                            {t("platform_admin.personalization.diagnostic_job_id", locale)}
                            ": "
                            bdi { "{job.job_id}" }
                        }
                    }
                }
            }

            if !job.gateway_failures.is_empty() {
                details { class: "mt-4 rounded-lg border border-gray-200 p-3 text-sm dark:border-gray-700",
                    summary { class: "min-h-[44px] cursor-pointer font-medium",
                        {t("platform_admin.personalization.gateway_history", locale)}
                    }
                    p { class: "mt-2 text-xs text-gray-500",
                        {t("platform_admin.personalization.gateway_history_hint", locale)}
                    }
                    for failure in ordered_failures.iter() {
                        div { key: "{failure.request_id}", "data-testid": "gateway-failure-record", class: "mt-3 border-t border-gray-200 pt-3 dark:border-gray-700",
                            if first_provider_attempt.as_deref() == Some(failure.request_id.as_str()) {
                                p { class: "font-semibold", "data-testid": "first-provider-attempt",
                                    {t("platform_admin.personalization.first_provider_attempt", locale)}
                                }
                            }
                            p { class: "font-medium", "{failure_label(Some(&failure.diagnostic_code), locale)}" }
                            dl { class: "mt-2 grid grid-cols-1 gap-2 sm:grid-cols-2",
                                CompactField { label: t("platform_admin.personalization.diagnostic_code", locale), value: failure.diagnostic_code.clone() }
                                CompactField { label: t("platform_admin.personalization.gateway_request_id", locale), value: failure.request_id.clone() }
                                CompactField { label: t("platform_admin.personalization.gateway_recorded", locale), value: failure.recorded_at.clone() }
                                CompactField { label: t("platform_admin.personalization.gateway_http_status", locale), value: failure.gateway_http_status.map(|status| status.to_string()).unwrap_or_else(|| t("platform_admin.personalization.gateway_unknown", locale)) }
                                CompactField { label: t("platform_admin.personalization.gateway_elapsed_ms", locale), value: failure.gateway_elapsed_ms.to_string() }
                                CompactField { label: t("platform_admin.personalization.gateway_attempt", locale), value: format!("v{} / {}", failure.execution_generation, failure.attempt_number) }
                                CompactField { label: t("platform_admin.personalization.gateway_operation", locale), value: if failure.operation == "personalization_chat" { t("platform_admin.personalization.gateway_operation_chat", locale) } else { t("platform_admin.personalization.gateway_unknown", locale) } }
                                CompactField { label: t("platform_admin.personalization.gateway_failure_stage", locale), value: stage_label(&failure.stage, locale) }
                                CompactField { label: t("platform_admin.personalization.gateway_retry_delay", locale), value: failure.retry_after_seconds.map(|seconds| seconds.to_string()).unwrap_or_else(|| "—".to_string()) }
                                CompactField { label: t("platform_admin.personalization.gateway_dispatch", locale), value: t(match failure.provider_dispatch_state.as_str() { "blocked" => "platform_admin.personalization.gateway_blocked", "attempted" => "platform_admin.personalization.gateway_attempted", "responded" => "platform_admin.personalization.gateway_responded", _ => "platform_admin.personalization.gateway_unknown" }, locale) }
                                CompactField { label: t("platform_admin.personalization.gateway_provider_reason", locale), value: failure.provider_failure_reason.clone().unwrap_or_else(|| "—".to_string()) }
                                CompactField { label: t("platform_admin.personalization.gateway_provider_status", locale), value: failure.upstream_http_status.map(|status| status.to_string()).unwrap_or_else(|| t("platform_admin.personalization.gateway_unknown", locale)) }
                                CompactField { label: t("platform_admin.personalization.gateway_provider_attempts", locale), value: failure.provider_transport_attempts.map(|count| count.to_string()).unwrap_or_else(|| "—".to_string()) }
                                CompactField { label: t("platform_admin.personalization.gateway_retry_at", locale), value: failure.scheduled_retry_at.clone().unwrap_or_else(|| "—".to_string()) }
                            }
                            CopyDiagnosticReference { reference: failure.request_id.clone() }
                        }
                    }
                }
            }
                }
            }
        }
    }
}

#[component]
fn CopyDiagnosticReference(reference: String, #[props(default)] job_reference: bool) -> Element {
    let locale = use_locale().current();
    let mut outcome = use_signal(|| None::<bool>);
    rsx! {
        button {
            r#type: "button",
            class: "et-ui-button et-ui-button--secondary et-ui-button--lg mt-2",
            onclick: move |_| {
                #[cfg(target_arch = "wasm32")]
                {
                    use wasm_bindgen::JsCast;
                    let reference = reference.clone();
                    spawn(async move {
                        let clipboard = web_sys::window()
                            .and_then(|window| js_sys::Reflect::get(window.navigator().as_ref(), &"clipboard".into()).ok())
                            .and_then(|value| value.dyn_into::<web_sys::Clipboard>().ok());
                        let copied = match clipboard {
                            Some(clipboard) => wasm_bindgen_futures::JsFuture::from(
                                clipboard.write_text(&reference),
                            )
                            .await
                            .is_ok(),
                            None => false,
                        };
                        outcome.set(Some(copied));
                    });
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let _ = &reference;
                    outcome.set(Some(false));
                }
            },
            {t(if job_reference { "platform_admin.personalization.copy_job_reference" } else { "platform_admin.personalization.copy_reference" }, locale)}
        }
        if let Some(copied) = outcome() {
            p { role: "status", class: "mt-1 text-xs",
                {t(match (job_reference, copied) { (true, true) => "platform_admin.personalization.job_reference_copied", (true, false) => "platform_admin.personalization.job_reference_copy_failed", (false, true) => "platform_admin.personalization.reference_copied", (false, false) => "platform_admin.personalization.reference_copy_failed" }, locale)}
            }
        }
    }
}

#[component]
fn CompactField(label: String, value: String) -> Element {
    rsx! {
        div { class: "rounded-lg bg-gray-50 px-3 py-2 dark:bg-gray-900/40",
            dt { class: "text-xs font-medium text-gray-500", "{label}" }
            dd { class: "mt-1 break-words font-medium text-gray-900 dark:text-white", dir: "auto", "{value}" }
        }
    }
}

#[cfg(test)]
mod regeneration_confirmation_tests {
    use super::{original_retry_confirmation_key, regeneration_confirmation_key};

    #[test]
    fn original_retry_confirmation_is_bound_to_scope_owner_and_intent() {
        let school = Some("school-a".to_string());
        let owner = Some("job-a".to_string());
        let original = original_retry_confirmation_key(&school, &None, &None, &owner);
        assert_ne!(
            original,
            regeneration_confirmation_key(&school, &None, &None, &None, &owner)
        );
        assert_ne!(
            original,
            original_retry_confirmation_key(&school, &None, &None, &None)
        );
        assert_ne!(
            original,
            original_retry_confirmation_key(&None, &None, &None, &owner)
        );
    }

    #[test]
    fn recent_jobs_for_same_assignment_use_distinct_confirmation_owners() {
        let school = Some("school-a".to_string());
        let teacher = Some("teacher-a".to_string());
        let assignment = Some("assignment-a".to_string());
        let no_job = None;
        let a = regeneration_confirmation_key(
            &school,
            &teacher,
            &assignment,
            &no_job,
            &Some("job-1".to_string()),
        );
        let b = regeneration_confirmation_key(
            &school,
            &teacher,
            &assignment,
            &no_job,
            &Some("job-2".to_string()),
        );
        assert_ne!(
            a, b,
            "only the clicked job card should own the confirmation"
        );
        assert_eq!(
            a,
            regeneration_confirmation_key(
                &school,
                &teacher,
                &assignment,
                &no_job,
                &Some("job-1".to_string()),
            ),
            "refresh must preserve the selected owner"
        );
    }
}

#[cfg(test)]
mod stage_label_tests {
    use super::*;

    #[test]
    fn unknown_stage_is_not_reported_as_queued() {
        for locale in [Locale::En, Locale::Fa] {
            assert_eq!(
                stage_label("unrecognized_stage", locale),
                t("platform_admin.personalization.gateway_unknown", locale)
            );
            assert_ne!(
                stage_label("unrecognized_stage", locale),
                stage_label("queued", locale)
            );
        }
    }
}
