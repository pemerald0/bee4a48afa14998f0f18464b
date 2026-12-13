use crate::i18n::{use_locale, Locale};
use crate::ui::{Button, ButtonSize, FeedbackTone, InlineAlert, PasswordField};
use dioxus::prelude::*;

const SETUP_ENDPOINT: &str = "/api/auth/first-login";

pub async fn has_pending_setup() -> bool {
    gloo_net::http::Request::get(SETUP_ENDPOINT)
        .send()
        .await
        .is_ok_and(|response| response.status() == 204)
}

fn copy(locale: Locale, en: &'static str, fa: &'static str) -> &'static str {
    if locale == Locale::Fa {
        fa
    } else {
        en
    }
}

#[component]
pub fn FirstLoginForm(on_complete: EventHandler<()>, on_cancel: EventHandler<()>) -> Element {
    let locale = use_locale().current();
    let mut password = use_signal(String::new);
    let mut confirmation = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut save_recovery = use_signal(|| false);
    let mut issued_code = use_signal(|| None::<String>);
    let mut feedback = use_signal(|| None::<&'static str>);
    rsx! {
        h1 { class: "et-auth-title", {copy(locale, "Set your password", "رمز عبور خود را تعیین کنید")} }
        p { class: "et-auth-subtitle", {copy(locale,
            "Your temporary credential can only start setup. Create your own password to sign in.",
            "رمز موقت فقط برای شروع راه‌اندازی است. برای ورود، رمز عبور خودتان را تعیین کنید.",
        )} }
        if let Some(code) = issued_code() {
            super::password_recovery::RecoveryCodeDisplay { code }
            Button { label: copy(locale, "I saved the code. Continue to sign-in", "کد را ذخیره کردم؛ ادامه به ورود").to_owned(),
                size: ButtonSize::Lg, onclick: move |_| { issued_code.set(None); on_complete.call(()); } }
        } else {
        form {
            class: "et-auth-form",
            "aria-busy": busy(),
            onsubmit: move |event: FormEvent| {
                event.prevent_default();
                if busy() { return; }
                let new_password = password();
                if new_password.chars().count() < 12
                    || new_password.len() > 72
                    || new_password.trim().is_empty()
                    || new_password.chars().any(char::is_control)
                {
                    feedback.set(Some(copy(locale,
                        "Use at least 12 characters and no more than 72 bytes.",
                        "رمز عبور باید دست‌کم ۱۲ نویسه و حداکثر ۷۲ بایت داشته باشد.",
                    )));
                    return;
                }
                if new_password != confirmation() {
                    feedback.set(Some(copy(locale, "The passwords do not match.", "رمزهای عبور یکسان نیستند.")));
                    return;
                }
                busy.set(true);
                feedback.set(None);
                let save_recovery_code = save_recovery();
                spawn(async move {
                    let response = match gloo_net::http::Request::post(SETUP_ENDPOINT)
                        .json(&serde_json::json!({"new_password": new_password, "save_recovery_code": save_recovery_code})) {
                        Ok(request) => request.send().await.ok(),
                        Err(_) => None,
                    };
                    busy.set(false);
                    if let Some(result) = response.as_ref() {
                        if result.status() == 200 {
                            password.set(String::new());
                            confirmation.set(String::new());
                            match result.json::<super::password_recovery::RecoverySecret>().await {
                                Ok(value) => issued_code.set(Some(value.recovery_code)),
                                Err(_) => on_complete.call(()),
                            }
                            return;
                        }
                    }
                    match response.map(|response| response.status()) {
                        Some(204) => {
                            password.set(String::new());
                            confirmation.set(String::new());
                            on_complete.call(());
                        }
                        Some(401 | 403) => feedback.set(Some(copy(locale,
                            "This setup has expired or was replaced. Ask your school for a new temporary credential.",
                            "مهلت راه‌اندازی تمام شده یا رمز موقت جایگزین شده است. از مدرسه رمز موقت جدید بخواهید.",
                        ))),
                        Some(422) => feedback.set(Some(copy(locale,
                            "Choose a new password that is different from your temporary credential and meets the requirements.",
                            "رمز عبور جدیدی متفاوت از رمز موقت و مطابق شرایط انتخاب کنید.",
                        ))),
                        _ => feedback.set(Some(copy(locale,
                            "The password could not be saved. Please try again.",
                            "ذخیرهٔ رمز عبور ممکن نشد. دوباره تلاش کنید.",
                        ))),
                    }
                });
            },
            PasswordField {
                label: copy(locale, "New password", "رمز عبور جدید").to_owned(),
                value: password(),
                name: "first-login-password".to_owned(),
                autocomplete: "new-password".to_owned(),
                reveal_label: copy(locale, "Show password", "نمایش رمز عبور").to_owned(),
                hide_label: copy(locale, "Hide password", "پنهان‌کردن رمز عبور").to_owned(),
                required: true,
                disabled: busy(),
                on_change: move |value| { password.set(value); feedback.set(None); },
            }
            PasswordField {
                label: copy(locale, "Confirm new password", "تأیید رمز عبور جدید").to_owned(),
                value: confirmation(),
                name: "first-login-password-confirmation".to_owned(),
                autocomplete: "new-password".to_owned(),
                reveal_label: copy(locale, "Show password", "نمایش رمز عبور").to_owned(),
                hide_label: copy(locale, "Hide password", "پنهان‌کردن رمز عبور").to_owned(),
                required: true,
                disabled: busy(),
                on_change: move |value| { confirmation.set(value); feedback.set(None); },
            }
            label { class: "et-auth-recovery-option",
                input { r#type: "checkbox", checked: save_recovery(), disabled: busy(),
                    onchange: move |event| save_recovery.set(event.checked()) }
                span { {copy(locale, "Create a one-time recovery code to save offline (optional)",
                    "ساخت کد بازیابی یک‌بارمصرف برای نگهداری آفلاین (اختیاری)")} }
            }
            if let Some(message) = feedback() {
                InlineAlert { message: message.to_owned(), tone: FeedbackTone::Danger }
            }
            Button {
                label: copy(locale, "Save password", "ذخیرهٔ رمز عبور").to_owned(),
                button_type: "submit".to_owned(),
                size: ButtonSize::Lg,
                pending: busy(),
                disabled: busy(),
            }
            button {
                class: "et-auth-help",
                r#type: "button",
                disabled: busy(),
                onclick: move |_| {
                    password.set(String::new());
                    confirmation.set(String::new());
                    on_cancel.call(());
                },
                {copy(locale, "Back to sign-in", "بازگشت به ورود")}
            }
        }
        }
    }
}
