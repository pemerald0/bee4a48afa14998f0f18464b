use crate::application::{AppAuthService, AuthHooks};
use crate::components::first_login::{has_pending_setup, FirstLoginForm};
use crate::components::password_recovery::RecoveryForm;
use crate::domain::{AuthCredentials, AuthResult};
use crate::i18n::{use_locale, LanguageSwitcher};
use crate::infrastructure::auth_provider::AuthState;
use crate::ui::{Button, ButtonSize, Dialog, FeedbackTone, InlineAlert, PasswordField, TextField};
use crate::Route;
use dioxus::prelude::*;

const EXPERIENCE_2026_CSS: Asset = asset!("/assets/experience-2026.css");

#[component]
pub fn LoginPage() -> Element {
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut email_error = use_signal(|| None::<String>);
    let mut password_error = use_signal(|| None::<String>);
    let mut form_error = use_signal(|| None::<String>);
    let mut is_loading = use_signal(|| false);
    // SSR fields must not accept input before their controlled-value handlers
    // are mounted, or hydration can replace browser-entered credentials.
    let mut client_ready = use_signal(|| false);
    let mut show_recovery = use_signal(|| false);
    let mut setup_required = use_signal(|| false);
    let mut setup_complete = use_signal(|| false);
    let nav = use_navigator();
    let locale = use_locale();

    let is_authenticated = AuthHooks::use_is_authenticated();
    use_effect(move || {
        spawn(async move {
            if has_pending_setup().await {
                AuthState::clear_user();
                setup_required.set(true);
            }
            client_ready.set(true);
        });
    });
    use_effect(move || {
        if is_authenticated && !setup_required() {
            nav.replace(Route::DashboardRoute {});
        }
    });

    let t_welcome_back = locale.t("auth.welcome_back");
    let t_login_subtitle = locale.t("auth.login_subtitle");
    let t_email_label = locale.t("auth.sign_in_identifier");
    let t_password_label = locale.t("auth.password");
    let t_forgot_password = locale.t("auth.forgot_password");
    let t_sign_in = locale.t("auth.sign_in");
    let t_signing_in = locale.t("auth.signing_in");
    let t_protected_by = locale.t("auth.protected_by");
    let t_invalid_credentials = locale.t("auth.invalid_sign_in");
    let t_email_required = locale.t("auth.sign_in_identifier_required");
    let t_email_invalid = locale.t("auth.sign_in_identifier_invalid");
    let t_password_required = locale.t("auth.password_required");
    let t_account_inactive = locale.t("auth.account_inactive");
    let t_account_locked = locale.t("auth.account_locked");
    let t_email_not_confirmed = locale.t("auth.email_not_confirmed");
    let t_service_unavailable = locale.t("auth.service_unavailable");

    rsx! {
        document::Stylesheet { href: EXPERIENCE_2026_CSS }
        div { class: "et-auth-shell",
            aside { class: "et-auth-context", "aria-label": "EduTalent",
                div { class: "et-auth-context__brand",
                    span { class: "et-auth-context__mark",
                        span { class: "material-icons-outlined", "aria-hidden": "true", "school" }
                    }
                    span { "EduTalent" }
                }
                div { class: "et-auth-context__story",
                    h1 { class: "et-auth-context__headline", "{locale.t(\"auth.context_headline\")}" }
                    p { class: "et-auth-context__copy", "{locale.t(\"auth.context_copy\")}" }
                }
                p { class: "et-auth-context__footnote", "{locale.t(\"auth.offline_note\")}" }
            }

            main { class: "et-auth-panel",
                div { class: "et-auth-mobile-brand",
                    span { class: "material-icons-outlined", "aria-hidden": "true", "school" }
                    span { "EduTalent" }
                }
                div { class: "et-auth-panel__top",
                    LanguageSwitcher { class: "et-auth-language".to_string() }
                }

                div { class: "et-auth-form-wrap",
                    if setup_required() {
                        FirstLoginForm {
                            on_complete: move |_| {
                                password.set(String::new());
                                setup_required.set(false);
                                setup_complete.set(true);
                            },
                            on_cancel: move |_| {
                                password.set(String::new());
                                setup_required.set(false);
                            },
                        }
                    } else {
                    h1 { class: "et-auth-title", "{t_welcome_back}" }
                    p { class: "et-auth-subtitle", "{t_login_subtitle}" }
                    if setup_complete() {
                        p { role: "status", class: "et-auth-subtitle", {locale.t("auth.first_login_saved")} }
                    }
                    form {
                        class: "et-auth-form",
                        action: "/api/auth/login",
                        method: "POST",
                        novalidate: true,
                        "aria-busy": (!client_ready() || is_loading()).to_string(),
                        onsubmit: move |event| {
                            event.prevent_default();
                            if !client_ready() || is_loading() {
                                return;
                            }

                            let email_value = email().trim().to_string();
                            let password_value = password();
                            let mut invalid = false;

                            email_error.set(None);
                            password_error.set(None);
                            form_error.set(None);

                            if email_value.is_empty() {
                                email_error.set(Some(t_email_required.clone()));
                                invalid = true;
                             } else if !email_value.contains('@')
                                && api::account_phone::normalize_phone_number(&email_value).is_none() {
                                email_error.set(Some(t_email_invalid.clone()));
                                invalid = true;
                            }

                            if password_value.is_empty() {
                                password_error.set(Some(t_password_required.clone()));
                                invalid = true;
                            }

                            if invalid {
                                return;
                            }

                            is_loading.set(true);
                            let invalid_credentials = t_invalid_credentials.clone();
                            let account_inactive = t_account_inactive.clone();
                            let account_locked = t_account_locked.clone();
                            let email_not_confirmed = t_email_not_confirmed.clone();
                            let service_unavailable = t_service_unavailable.clone();

                            spawn(async move {
                                let credentials = AuthCredentials {
                                    email: email_value,
                                    password: password_value,
                                };

                                match AppAuthService::login(credentials).await {
                                    AuthResult::Success(_) => {
                                        is_loading.set(false);
                                        nav.replace(Route::DashboardRoute {});
                                    }
                                    AuthResult::InvalidCredentials => {
                                        is_loading.set(false);
                                        form_error.set(Some(invalid_credentials));
                                    }
                                    AuthResult::AccountInactive => {
                                        is_loading.set(false);
                                        form_error.set(Some(account_inactive));
                                    }
                                    AuthResult::AccountLocked => {
                                        is_loading.set(false);
                                        form_error.set(Some(account_locked));
                                    }
                                    AuthResult::EmailNotConfirmed => {
                                        is_loading.set(false);
                                        form_error.set(Some(email_not_confirmed));
                                    }
                                    AuthResult::TemporaryPassword(_) => {
                                        setup_complete.set(false);
                                        AuthState::clear_user();
                                        password.set(String::new());
                                        setup_required.set(true);
                                        is_loading.set(false);
                                    }
                                    AuthResult::ServerError(_) => {
                                        is_loading.set(false);
                                        form_error.set(Some(service_unavailable));
                                    }
                                }
                            });
                        },

                        TextField {
                            label: t_email_label,
                            value: email(),
                            name: "email".to_string(),
                            input_type: "text".to_string(),
                            autocomplete: "username".to_string(),
                            placeholder: locale.t("auth.sign_in_identifier_placeholder"),
                            required: true,
                            disabled: !client_ready() || is_loading(),
                            error: email_error(),
                            on_change: move |value| {
                                email.set(value);
                                email_error.set(None);
                                form_error.set(None);
                            },
                        }

                        div {
                            PasswordField {
                                label: t_password_label,
                                value: password(),
                                name: "password".to_string(),
                                autocomplete: "current-password".to_string(),
                                reveal_label: locale.t("auth.reveal_password"),
                                hide_label: locale.t("auth.hide_password"),
                                required: true,
                                disabled: !client_ready() || is_loading(),
                                error: password_error(),
                                on_change: move |value| {
                                    password.set(value);
                                    password_error.set(None);
                                    form_error.set(None);
                                },
                            }
                            button {
                                class: "et-auth-help",
                                r#type: "button",
                                disabled: !client_ready() || is_loading(),
                                onclick: move |_| {
                                    password.set(String::new());
                                    setup_complete.set(false);
                                    show_recovery.set(true);
                                },
                                "{t_forgot_password}"
                            }
                        }

                        if let Some(message) = form_error() {
                            InlineAlert {
                                message,
                                tone: FeedbackTone::Danger,
                            }
                        }

                        Button {
                            label: if is_loading() { t_signing_in.clone() } else { t_sign_in.clone() },
                            button_type: "submit".to_string(),
                            size: ButtonSize::Lg,
                            pending: is_loading(),
                            disabled: !client_ready() || is_loading(),
                            icon: "arrow_forward".to_string(),
                        }
                    }

                    }
                    div { class: "et-auth-footer", "{t_protected_by}" }
                }
            }
        }
        Dialog {
            open: show_recovery(),
            title: t_forgot_password,
            close_label: locale.t("common.close"),
            on_close: move |_| show_recovery.set(false),
            children: rsx! { RecoveryForm { on_close: move |_| show_recovery.set(false) } },
        }
    }
}
