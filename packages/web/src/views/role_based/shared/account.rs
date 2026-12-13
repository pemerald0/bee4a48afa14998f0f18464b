use crate::domain::{SystemRole, User};
use crate::i18n::{format_product_datetime_text, role_label, use_locale, Locale};
use api::domain::PcrStatus;
use api::models::ProfileChangeRequestResponse;
use api::server_functions::profile_change_requests::{
    get_my_profile, get_my_profile_change_requests, request_profile_change,
};
use dioxus::prelude::*;

#[component]
pub fn AccountPage(user: User, profile: bool) -> Element {
    let locale = use_locale();
    let nav = use_navigator();
    let (label, text, icon, other, destination) = if profile {
        (
            "nav.profile",
            "account.profile.summary",
            "person_outline",
            "nav.settings",
            "settings",
        )
    } else {
        (
            "nav.settings",
            "account.settings.summary",
            "settings",
            "nav.profile",
            "profile",
        )
    };
    rsx! {
        section { class: "et-account",
            header { class: "et-account__header",
                span { class: "et-account__icon", "aria-hidden": "true",
                    span { class: "material-icons-outlined", "{icon}" }
                }
                div {
                    h2 { "{locale.t(label)}" }
                    p { "{locale.t(text)}" }
                }
                button {
                    class: "et-account__button et-account__header-link",
                    r#type: "button",
                    onclick: move |_| {
                        nav.push(crate::Route::DashboardSectionRoute { section: destination.to_string() });
                    },
                    "{locale.t(other)}"
                }
            }
            if profile {
                ProfilePanel { user }
            } else {
                SettingsPanel {}
            }
        }
    }
}

#[component]
fn ProfilePanel(user: User) -> Element {
    let locale = use_locale();
    let mut details = use_resource(move || async move { get_my_profile().await });
    let mut history = use_resource(move || async move { get_my_profile_change_requests().await });
    let mut editing = use_signal(|| false);
    let mut sent = use_signal(|| false);
    let mut just_submitted = use_signal(|| false);
    let history_read = history.read();
    let pending = history_read
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|records| {
            records
                .iter()
                .any(|record| record.status == PcrStatus::Pending)
        });

    use_effect(move || {
        if history
            .read()
            .as_ref()
            .and_then(|value| value.as_ref().ok())
            .is_some_and(|records| {
                records
                    .iter()
                    .any(|record| record.status == PcrStatus::Pending)
            })
        {
            just_submitted.set(false);
        }
    });

    rsx! {
        div { class: "et-account__grid", "data-testid": "account-profile",
            section { class: "et-account__card", "aria-labelledby": "account-personal-heading",
                div { class: "et-account__card-title",
                    h3 { id: "account-personal-heading", "{locale.t(\"account.personal\")}" }
                }
                match details.read().as_ref() {
                    None => rsx! { p { class: "et-account__description", role: "status", "{locale.t(\"common.loading\")}" } },
                    Some(Err(_)) => rsx! {
                        p { class: "et-account__notice et-account__notice--error", role: "alert", "{locale.t(\"account.profile.load_error\")}" }
                        button { class: "et-account__button", r#type: "button", onclick: move |_| details.restart(), "{locale.t(\"common.retry\")}" }
                    },
                    Some(Ok(value)) => {
                        let avatar = avatar_initials(&value.name);
                        let phone = value.phone.clone().unwrap_or_default();
                        let can_request = value.can_request_change;
                        rsx! {
                            div { class: "et-account__identity",
                                span { class: "et-account__avatar", "aria-hidden": "true", "{avatar}" }
                                div {
                                    strong { dir: "auto", "{value.name}" }
                                    p { "{role_label(user.role, locale.current())}" }
                                }
                            }
                            dl { class: "et-account__facts",
                                Detail { label: locale.t("account.name"), value: value.name.clone(), direction: "auto" }
                                Detail { label: locale.t("account.phone"), value: phone.clone(), direction: "ltr" }
                                Detail { label: locale.t("account.email"), value: value.email.clone(), direction: "ltr" }
                            }
                            if sent() {
                                p { class: "et-account__notice", role: "status", "{locale.t(\"account.profile.sent\")}" }
                            }
                            if !can_request {
                                p { class: "et-account__description", "{locale.t(\"account.profile.unavailable\")}" }
                            } else if pending == Some(true) || just_submitted() {
                                p { class: "et-account__description", "{locale.t(\"account.profile.pending_exists\")}" }
                            } else if editing() {
                                ProfileEditor {
                                    key: "{value.email}",
                                    name: value.name.clone(),
                                    email: value.email.clone(),
                                    phone,
                                    on_cancel: move |_| editing.set(false),
                                    on_saved: move |_| {
                                        editing.set(false);
                                        sent.set(true);
                                        just_submitted.set(true);
                                        history.restart();
                                    },
                                }
                            } else if pending.is_some() {
                                p { class: "et-account__description",
                                    if user.role == SystemRole::SchoolManager {
                                        "{locale.t(\"account.profile.manager_approval\")}"
                                    } else {
                                        "{locale.t(\"account.profile.approval_hint\")}"
                                    }
                                }
                                button { class: "et-account__button et-account__button--primary",
                                    r#type: "button",
                                    onclick: move |_| { sent.set(false); editing.set(true); },
                                    "{locale.t(\"account.profile.request\")}"
                                }
                            }
                        }
                    }
                }
            }
            section { class: "et-account__card", "aria-labelledby": "account-requests-heading",
                div { class: "et-account__card-title",
                    h3 { id: "account-requests-heading", "{locale.t(\"account.profile.history\")}" }
                    p { "{locale.t(\"account.profile.history_hint\")}" }
                }
                div { class: "et-account__history", "data-testid": "account-request-history",
                    match history_read.as_ref() {
                        None => rsx! { p { role: "status", "{locale.t(\"common.loading\")}" } },
                        Some(Err(_)) => rsx! {
                            p { role: "alert", "{locale.t(\"account.profile.history_error\")}" }
                            button { class: "et-account__button", r#type: "button", onclick: move |_| history.restart(), "{locale.t(\"common.retry\")}" }
                        },
                        Some(Ok(items)) if items.is_empty() => rsx! {
                            p { "{locale.t(\"account.profile.history_empty\")}" }
                        },
                        Some(Ok(items)) => rsx! {
                            ul {
                                for request in items.iter().cloned() {
                                    ChangeHistoryItem { key: "{request.id}", request }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

fn avatar_initials(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|part| part.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if initials.is_empty() {
        "•".to_string()
    } else {
        initials
    }
}

#[component]
fn Detail(label: String, value: String, direction: &'static str) -> Element {
    let locale = use_locale();
    rsx! {
        div { class: "et-account__fact",
            dt { "{label}" }
            dd {
                if value.is_empty() {
                    span { class: "et-account__muted", "{locale.t(\"account.unset\")}" }
                } else {
                    bdi { dir: direction, "{value}" }
                }
            }
        }
    }
}

#[component]
fn ChangeHistoryItem(request: ProfileChangeRequestResponse) -> Element {
    let locale = use_locale();
    let (status_key, status_class) = match request.status {
        PcrStatus::Pending => ("account.profile.pending", "et-account__badge--pending"),
        PcrStatus::Approved => ("account.profile.approved", "et-account__badge--success"),
        PcrStatus::Rejected => ("account.profile.rejected", "et-account__badge--rejected"),
    };
    let date = format_product_datetime_text(&request.created_at.to_rfc3339(), locale.current());
    let changed = [
        ("name", "account.name"),
        ("phone_number", "account.phone"),
        ("email", "account.email"),
    ]
    .into_iter()
    .filter(|(key, _)| request.payload_diff.get(*key).is_some())
    .map(|(_, key)| locale.t(key))
    .collect::<Vec<_>>()
    .join(" · ");
    let approval = match request.approval_role.as_deref() {
        Some("SchoolManager") => Some(role_label(SystemRole::SchoolManager, locale.current())),
        Some("PlatformAdmin") => Some(role_label(SystemRole::PlatformAdmin, locale.current())),
        _ => None,
    };
    rsx! {
        li {
            div { class: "et-account__history-top",
                strong { "{changed}" }
                span { class: "et-account__badge {status_class}", "{locale.t(status_key)}" }
            }
            time { datetime: request.created_at.to_rfc3339(), "{date}" }
            if let Some(role) = approval {
                p { "{locale.t(\"account.profile.review_role\")} {role}" }
            }
            if let Some(reason) = request.rejection_reason.as_deref().filter(|reason| !reason.trim().is_empty()) {
                p { dir: "auto", "{reason}" }
            }
        }
    }
}

/// An empty edit removes a saved number; formatting-only edits are ignored.
fn profile_phone_change(original: &str, edited: &str) -> Result<Option<serde_json::Value>, ()> {
    use api::account_phone::normalize_phone_number;
    let edited = edited.trim();
    if edited == original.trim() {
        return Ok(None);
    }
    if edited.is_empty() {
        return Ok(Some(serde_json::Value::Null));
    }
    let normalized = normalize_phone_number(edited).ok_or(())?;
    if normalize_phone_number(original).as_ref() == Some(&normalized) {
        return Ok(None);
    }
    Ok(Some(serde_json::Value::String(normalized)))
}

#[component]
fn ProfileEditor(
    name: String,
    email: String,
    phone: String,
    on_cancel: EventHandler<()>,
    on_saved: EventHandler<()>,
) -> Element {
    let locale = use_locale();
    let mut edited_name = use_signal(|| name.clone());
    let mut edited_email = use_signal(|| email.clone());
    let mut edited_phone = use_signal(|| phone.clone());
    let mut pending = use_signal(|| false);
    let mut failed = use_signal(|| false);
    let phone_change = profile_phone_change(&phone, &edited_phone());
    let invalid_phone = phone_change.is_err();
    let changed = edited_name().trim() != name
        || edited_email().trim() != email
        || phone_change.ok().flatten().is_some();

    rsx! {
        form { class: "et-account__form", "aria-label": locale.t("account.profile.request"),
            onsubmit: move |event| {
                event.prevent_default();
                if pending() { return; }
                let Ok(phone_change) = profile_phone_change(&phone, &edited_phone()) else { return; };
                let mut fields = serde_json::Map::new();
                if let Some(value) = phone_change { fields.insert("phone_number".to_string(), value); }
                for (key, new, old) in [
                    ("name", edited_name(), name.as_str()),
                    ("email", edited_email(), email.as_str()),
                ] {
                    let trimmed = new.trim();
                    if !trimmed.is_empty() && trimmed != old {
                        fields.insert(key.to_string(), serde_json::Value::String(trimmed.to_string()));
                    }
                }
                if fields.is_empty() { return; }
                pending.set(true);
                failed.set(false);
                spawn(async move {
                    match request_profile_change(serde_json::Value::Object(fields)).await {
                        Ok(_) => on_saved.call(()),
                        Err(_) => failed.set(true),
                    }
                    pending.set(false);
                });
            },
            div { class: "et-account__field",
                label { r#for: "account-edit-name", "{locale.t(\"account.name\")}" }
                input { id: "account-edit-name", autocomplete: "name", maxlength: "200", required: true,
                    value: "{edited_name}", disabled: pending(), oninput: move |event| edited_name.set(event.value()) }
            }
            div { class: "et-account__field",
                label { r#for: "account-edit-phone", "{locale.t(\"account.phone\")}" }
                input { id: "account-edit-phone", r#type: "tel", dir: "ltr", autocomplete: "tel", maxlength: "32",
                    "aria-invalid": if invalid_phone { "true" } else { "false" },
                    "aria-describedby": if invalid_phone { "account-edit-phone-hint account-edit-phone-error" } else { "account-edit-phone-hint" },
                    value: "{edited_phone}", disabled: pending(), oninput: move |event| edited_phone.set(event.value()) }
                p { id: "account-edit-phone-hint", "{locale.t(\"account.profile.phone_hint\")}" }
                if invalid_phone {
                    p { id: "account-edit-phone-error", "{locale.t(\"account.profile.phone_invalid\")}" }
                }
            }
            div { class: "et-account__field",
                label { r#for: "account-edit-email", "{locale.t(\"account.email\")}" }
                input { id: "account-edit-email", r#type: "email", dir: "ltr", autocomplete: "email", maxlength: "320", required: true,
                    value: "{edited_email}", disabled: pending(), oninput: move |event| edited_email.set(event.value()) }
            }
            if failed() {
                p { class: "et-account__notice et-account__notice--error", role: "alert", "{locale.t(\"account.profile.send_error\")}" }
            }
            div { class: "et-account__actions",
                button { class: "et-account__button", r#type: "button", disabled: pending(), onclick: move |_| on_cancel.call(()), "{locale.t(\"common.cancel\")}" }
                button { class: "et-account__button et-account__button--primary", r#type: "submit", disabled: pending() || invalid_phone || !changed,
                    if pending() { "{locale.t(\"common.submitting\")}" } else { "{locale.t(\"account.profile.send\")}" }
                }
            }
        }
    }
}

#[component]
fn SettingsPanel() -> Element {
    let locale = use_locale();
    rsx! {
        div { class: "et-account__grid", "data-testid": "account-settings",
            section { class: "et-account__card", "aria-labelledby": "account-security-heading",
                div { class: "et-account__card-title",
                    span { class: "et-account__eyebrow", "{locale.t(\"account.security\")}" }
                    h3 { id: "account-security-heading", "{locale.t(\"account.password.title\")}" }
                    p { "{locale.t(\"account.password.hint\")}" }
                }
                ChangePasswordForm {}
            }
            section { class: "et-account__card", "aria-labelledby": "account-recovery-heading",
                div { class: "et-account__card-title",
                    h3 { id: "account-recovery-heading", {crate::components::password_recovery::copy(locale.current(), "Account recovery", "بازیابی حساب")} }
                    p { {crate::components::password_recovery::copy(locale.current(),
                        "Keep a one-time backup code for recovery without email or a phone. Generating a new code replaces the old one.",
                        "برای بازیابی بدون ایمیل یا تلفن، یک کد پشتیبان یک‌بارمصرف نگه دارید. ساخت کد جدید، کد قبلی را جایگزین می‌کند.")} }
                }
                crate::components::password_recovery::EnrollRecoveryCode {}
            }
            section { class: "et-account__card", "aria-labelledby": "account-language-heading",
                div { class: "et-account__card-title",
                    h3 { id: "account-language-heading", "{locale.t(\"account.language\")}" }
                    p { "{locale.t(\"account.language.hint\")}" }
                }
                AccountLanguage {}
            }
        }
    }
}

#[component]
fn AccountLanguage() -> Element {
    let mut locale = use_locale();
    rsx! {
        fieldset { class: "et-account__languages",
            legend { class: "sr-only", "{locale.t(\"account.language\")}" }
            for item in Locale::all().iter().copied() {
                label { key: "{item.code()}", class: "et-account__language",
                    input { r#type: "radio", name: "account-display-language", value: item.code(),
                        checked: item == locale.current(),
                        onchange: move |_| locale.set_browser_preference(item),
                    }
                    span { lang: item.code(), dir: item.dir_attr(), "{item.native_name()}" }
                }
            }
        }
    }
}

#[component]
fn ChangePasswordForm() -> Element {
    let locale = use_locale();
    let nav = use_navigator();
    let mut current = use_signal(String::new);
    let mut new = use_signal(String::new);
    let mut confirmation = use_signal(String::new);
    let mut pending = use_signal(|| false);
    let mut feedback = use_signal(|| None::<&'static str>);
    let ready = !current().is_empty() && !new().is_empty() && !confirmation().is_empty();

    rsx! {
        form { class: "et-account__form", "aria-label": locale.t("account.password.title"),
            onsubmit: move |event| {
                event.prevent_default();
                if pending() { return; }
                let current_password = current();
                let new_password = new();
                if new_password != confirmation() {
                    feedback.set(Some("account.password.mismatch"));
                    return;
                }
                if current_password == new_password {
                    feedback.set(Some("account.password.invalid"));
                    return;
                }
                pending.set(true);
                feedback.set(None);
                spawn(async move {
                    let result = submit_password_change(current_password, new_password).await;
                    match result {
                        Ok(()) => {
                            current.set(String::new());
                            new.set(String::new());
                            confirmation.set(String::new());
                            crate::infrastructure::AuthState::clear_user();
                            nav.replace(crate::Route::LoginPage {});
                        }
                        Err(key) => {
                            current.set(String::new());
                            feedback.set(Some(key));
                        }
                    }
                    pending.set(false);
                });
            },
            PasswordField { id: "account-current-password", label: locale.t("account.password.current"), autocomplete: "current-password", value: current, pending: pending() }
            PasswordField { id: "account-new-password", label: locale.t("account.password.new"), autocomplete: "new-password", value: new, pending: pending() }
            PasswordField { id: "account-confirm-password", label: locale.t("account.password.confirm"), autocomplete: "new-password", value: confirmation, pending: pending() }
            if let Some(key) = feedback() {
                p { class: "et-account__notice et-account__notice--error", role: "alert", "{locale.t(key)}" }
            }
            div { class: "et-account__actions",
                button { class: "et-account__button et-account__button--primary", r#type: "submit", disabled: pending() || !ready,
                    if pending() { "{locale.t(\"common.submitting\")}" } else { "{locale.t(\"account.password.title\")}" }
                }
            }
        }
    }
}

#[component]
fn PasswordField(
    id: &'static str,
    label: String,
    autocomplete: &'static str,
    value: Signal<String>,
    pending: bool,
) -> Element {
    rsx! {
        div { class: "et-account__field",
            label { r#for: id, "{label}" }
            input { id, r#type: "password", required: true, autocomplete, dir: "ltr",
                maxlength: "1024", disabled: pending, value: "{value}",
                oninput: move |event| value.set(event.value()) }
        }
    }
}

async fn submit_password_change(
    current_password: String,
    new_password: String,
) -> Result<(), &'static str> {
    #[cfg(target_arch = "wasm32")]
    {
        let request = gloo_net::http::Request::post("/api/auth/change-password")
            .json(&serde_json::json!({ "current_password": current_password, "new_password": new_password }))
            .map_err(|_| "account.password.unavailable")?;
        let response = request
            .send()
            .await
            .map_err(|_| "account.password.unavailable")?;
        match response.status() {
            204 => Ok(()),
            400 | 422 => Err("account.password.invalid"),
            401 => Err("account.password.incorrect"),
            _ => Err("account.password.unavailable"),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (current_password, new_password);
        Err("account.password.unavailable")
    }
}

#[cfg(test)]
mod tests {
    use super::{avatar_initials, profile_phone_change};

    #[test]
    fn profile_phone_edits_distinguish_removal_formatting_and_invalid_input() {
        assert_eq!(profile_phone_change("", " "), Ok(None));
        assert_eq!(
            profile_phone_change("+989123456789", "۰۹۱۲۳۴۵۶۷۸۹"),
            Ok(None)
        );
        assert_eq!(
            profile_phone_change("+989123456789", ""),
            Ok(Some(serde_json::Value::Null))
        );
        assert_eq!(
            profile_phone_change("", "۰۹۱۲۳۴۵۶۷۸۹"),
            Ok(Some(serde_json::json!("+989123456789")))
        );
        assert_eq!(profile_phone_change("", "not a phone"), Err(()));
    }

    #[test]
    fn avatars_support_western_and_persian_names() {
        assert_eq!("EA", avatar_initials("  Edutalent Account "));
        assert_eq!("عر", avatar_initials("علی رضایی"));
    }
}
