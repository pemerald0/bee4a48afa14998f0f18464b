use crate::i18n::{use_locale, Locale};
use crate::ui::{Button, ButtonSize, FeedbackTone, InlineAlert, PasswordField};
use dioxus::prelude::*;

pub(crate) const PATH: &str = "/api/auth/recovery";

pub(crate) fn copy(locale: Locale, en: &'static str, fa: &'static str) -> &'static str {
    if locale == Locale::Fa {
        fa
    } else {
        en
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Choose,
    Sms,
    Code,
    Password,
    Done,
}

#[derive(serde::Deserialize)]
struct Capabilities {
    sms_enabled: bool,
    verified: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct RecoverySecret {
    pub recovery_code: String,
}

async fn get_capabilities() -> Option<Capabilities> {
    gloo_net::http::Request::get(PATH)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()
}

pub(crate) fn valid_password(value: &str) -> bool {
    value.chars().count() >= 12
        && value.len() <= 72
        && !value.trim().is_empty()
        && !value.chars().any(char::is_control)
}

#[component]
fn Message(text: String) -> Element {
    rsx! { InlineAlert { message: text, tone: FeedbackTone::Danger } }
}

#[component]
pub(crate) fn RecoveryCodeDisplay(code: String) -> Element {
    let loc = use_locale().current();
    rsx! {
        div { class: "et-auth-recovery-secret", role: "status",
            strong { {copy(loc, "Save this one-time recovery code", "این کد یک‌بارمصرف بازیابی را نگه دارید")} }
            p { {copy(loc, "Copy it into your password manager or keep it somewhere safe offline. It won’t be shown again. Anyone with this code can reset your password.",
                "کد را در مدیر رمز عبور یا جای امن آفلاین نگه دارید. دوباره نمایش داده نمی‌شود. هرکس آن را داشته باشد می‌تواند رمز عبور شما را بازنشانی کند.")} }
            code { dir: "ltr", "{code}" }
        }
    }
}

#[component]
pub(crate) fn RecoveryForm(on_close: EventHandler<()>) -> Element {
    let loc = use_locale().current();
    let mut step = use_signal(|| Step::Choose);
    let mut sms_enabled = use_signal(|| false);
    let mut ready = use_signal(|| false);
    let mut sms_method = use_signal(|| false);
    let mut id = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut secret = use_signal(String::new);
    let mut confirmation = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<&'static str>);

    use_effect(move || {
        spawn(async move {
            if let Some(config) = get_capabilities().await {
                sms_enabled.set(config.sms_enabled);
                if config.verified {
                    step.set(Step::Password);
                }
            }
            ready.set(true);
        });
    });

    // The heading stays mounted between steps. React to step transitions
    // explicitly so replacing the focused control never drops keyboard focus.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        use wasm_bindgen::JsCast;
        if step() == Step::Choose {
            return;
        }
        let heading = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("et-password-recovery-step"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(heading) = heading {
            let _ = heading.focus();
        }
    });

    let title = match step() {
        Step::Choose => copy(loc, "Recover your account", "بازیابی حساب"),
        Step::Sms => copy(loc, "Send a text message", "ارسال پیامک"),
        Step::Code if sms_method() => {
            copy(loc, "Enter the text message code", "کد پیامک را وارد کنید")
        }
        Step::Code => copy(
            loc,
            "Enter your saved recovery code",
            "کد بازیابی ذخیره‌شده را وارد کنید",
        ),
        Step::Password => copy(loc, "Set a new password", "تعیین رمز عبور جدید"),
        Step::Done => copy(loc, "Password reset", "رمز عبور بازنشانی شد"),
    };

    rsx! {
        h2 {
            id: "et-password-recovery-step",
            class: "et-auth-title",
            tabindex: "-1",
            "{title}"
        }
        if !ready() {
            p { role: "status", class: "et-auth-subtitle", {copy(loc, "Loading recovery options…", "در حال بارگیری گزینه‌های بازیابی…")} }
        } else if step() == Step::Choose {
            div { class: "et-auth-form",
                if sms_enabled() {
                    Button { label: copy(loc, "Text my verified phone", "ارسال پیامک به شمارهٔ تأییدشده").to_owned(), size: ButtonSize::Lg,
                        onclick: move |_| { sms_method.set(true); step.set(Step::Sms); } }
                }
                Button { label: copy(loc, "Use a saved recovery code", "استفاده از کد بازیابی ذخیره‌شده").to_owned(), size: ButtonSize::Lg,
                    onclick: move |_| { sms_method.set(false); step.set(Step::Code); } }
                p { class: "et-auth-subtitle",
                    {copy(loc, "No recovery method available to you? Contact your school to verify your identity.",
                        "به هیچ روش بازیابی دسترسی ندارید؟ برای احراز هویت با مدرسه تماس بگیرید.")}
                }
            }
        } else if step() == Step::Done {
            p { role: "status", class: "et-auth-subtitle",
                {copy(loc, "Sign in with your new password. Then save a fresh recovery code in Settings.",
                    "با رمز جدید وارد شوید و سپس یک کد بازیابی تازه در تنظیمات ذخیره کنید.")}
            }
        } else {
            form {
                class: "et-auth-form", "aria-busy": busy(),
                onsubmit: move |event| {
                    event.prevent_default();
                    if busy() { return; }
                    let (endpoint, payload) = match step() {
                        Step::Sms => ("/api/auth/recovery/send", serde_json::json!({"phone":id()})),
                        Step::Code => ("/api/auth/recovery/verify", serde_json::json!({"method": if sms_method() {"sms"} else {"backup"}, "code":code(), "phone": if sms_method() {Some(id())} else {None}})),
                        Step::Password => {
                            let password = secret();
                            if !valid_password(&password) || confirmation() != password {
                                error.set(Some(copy(loc, "Enter matching passwords with at least 12 characters and no more than 72 bytes.",
                                    "دو رمز یکسان با دست‌کم ۱۲ نویسه و حداکثر ۷۲ بایت وارد کنید.")));
                                return;
                            }
                            ("/api/auth/recovery/complete", serde_json::json!({"new_password":password}))
                        },
                        _ => return,
                    };
                    let previous = step();
                    busy.set(true);
                    error.set(None);
                    spawn(async move {
                        let status = match gloo_net::http::Request::post(endpoint).json(&payload) {
                            Ok(request) => request.send().await.ok().map(|r| r.status()),
                            Err(_) => None,
                        };
                        busy.set(false);
                        match (previous,status) {
                            (Step::Sms,Some(202)) => step.set(Step::Code),
                            (Step::Code,Some(204)) => { id.set(String::new()); code.set(String::new()); step.set(Step::Password); },
                            (Step::Password,Some(204)) => {
                                secret.set(String::new()); confirmation.set(String::new());
                                crate::infrastructure::AuthState::clear_user();
                                step.set(Step::Done);
                            }
                            (Step::Password, Some(401)) => {
                                secret.set(String::new()); confirmation.set(String::new()); step.set(Step::Choose);
                                error.set(Some(copy(loc, "This reset expired. Verify your recovery method again.", "مهلت بازنشانی پایان یافت. روش بازیابی را دوباره تأیید کنید.")));
                            }
                            (_,Some(429)) => error.set(Some(copy(loc, "Too many requests. Wait a few minutes and try again.", "درخواست‌ها بیش از حد مجاز است. چند دقیقهٔ دیگر تلاش کنید."))),
                            (Step::Sms,Some(422)) => error.set(Some(copy(loc, "Enter a valid Iranian mobile number.", "شماره موبایل معتبر ایران را وارد کنید."))),
                            (Step::Code,Some(401)) => error.set(Some(copy(loc, "That code is invalid or expired.", "این کد نامعتبر است یا مهلت آن پایان یافته است."))),
                            _ => error.set(Some(copy(loc, "Recovery is temporarily unavailable. Try again shortly.", "بازیابی موقتاً در دسترس نیست. کمی بعد دوباره تلاش کنید."))),
                        }
                    });
                },
                if step() == Step::Sms {
                    label { r#for: "recovery-phone", {copy(loc, "Verified phone number", "شمارهٔ تلفن تأییدشده")} }
                    input { class: "et-ui-input", id: "recovery-phone", r#type: "tel", inputmode: "tel", autocomplete: "tel", dir: "ltr",
                        required: true, maxlength: "32", disabled: busy(), value: id(),
                        oninput: move |e| { id.set(e.value()); error.set(None); } }
                } else if step() == Step::Code {
                    if sms_method() {
                        p { role: "status", class: "et-auth-subtitle",
                            {copy(loc, "If this number is eligible, a code will arrive by text. It expires in five minutes.",
                                "اگر این شماره شرایط لازم را داشته باشد، کد از طریق پیامک می‌رسد و تا پنج دقیقه اعتبار دارد.")}
                        }
                    }
                    label { r#for: "recovery-code", {copy(loc, "Recovery code", "کد بازیابی")} }
                    input { class: "et-ui-input", id: "recovery-code", dir: "ltr", required: true, autocapitalize: "none", spellcheck: false,
                        inputmode: if sms_method() {"numeric"} else {"text"},
                        autocomplete: if sms_method() {"one-time-code"} else {"off"},
                        maxlength: if sms_method() {"6"} else {"64"},
                        disabled: busy(), value: code(),
                        oninput: move |e| { code.set(e.value()); error.set(None); } }
                    if sms_method() {
                        button { class: "et-auth-help", r#type: "button", disabled: busy(),
                            onclick: move |_| { error.set(None); code.set(String::new()); step.set(Step::Sms); },
                            {copy(loc,"Request another code","درخواست کد دیگر")} }
                    }
                } else if step() == Step::Password {
                    PasswordField {
                        label: copy(loc, "New password", "رمز عبور جدید").to_owned(),
                        name: "recovery-password".to_owned(), autocomplete: "new-password".to_owned(), value: secret(),
                        reveal_label: copy(loc,"Show password","نمایش رمز عبور").to_owned(),
                        hide_label: copy(loc,"Hide password","پنهان‌کردن رمز عبور").to_owned(),
                        required: true, disabled: busy(), on_change: move |value| secret.set(value),
                    }
                    PasswordField {
                        label: copy(loc, "Confirm new password", "تأیید رمز عبور جدید").to_owned(),
                        name: "recovery-confirmation".to_owned(), autocomplete: "new-password".to_owned(), value: confirmation(),
                        reveal_label: copy(loc,"Show password","نمایش رمز عبور").to_owned(),
                        hide_label: copy(loc,"Hide password","پنهان‌کردن رمز عبور").to_owned(),
                        required: true, disabled: busy(), on_change: move |value| confirmation.set(value),
                    }
                }
                Button { label: match step() {
                        Step::Sms => copy(loc, "Send code", "ارسال کد"),
                        Step::Code => copy(loc, "Verify code", "تأیید کد"),
                        _ => copy(loc, "Reset password", "بازنشانی رمز عبور"),
                    }.to_owned(),
                    button_type: "submit".to_owned(), size: ButtonSize::Lg, pending: busy(), disabled: busy() }
            }
        }
        if let Some(text) = error() { Message { text: text.to_owned() } }
        if matches!(step(), Step::Sms | Step::Code) {
            button { class: "et-auth-help", r#type: "button", disabled: busy(),
                onclick: move |_| { code.set(String::new()); error.set(None); step.set(Step::Choose); },
                {copy(loc,"Other recovery options","گزینه‌های دیگر بازیابی")} }
        }
        button { class: "et-auth-help", r#type: "button", disabled: busy(),
            onclick: move |_| on_close.call(()), {copy(loc, "Back to sign-in", "بازگشت به ورود")} }
    }
}

#[component]
pub(crate) fn EnrollRecoveryCode() -> Element {
    let loc = use_locale().current();
    let mut password = use_signal(String::new);
    let mut pending = use_signal(|| false);
    let mut recovery_code = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<&'static str>);
    rsx! {
        if let Some(code) = recovery_code() {
            RecoveryCodeDisplay { code }
            button { class: "et-account__button", r#type: "button", onclick: move |_| recovery_code.set(None),
                {copy(loc, "I saved the code", "کد را ذخیره کردم")} }
        } else {
            form {
                class: "et-account__form", "aria-busy": pending(),
                onsubmit: move |event| {
                    event.prevent_default();
                    if pending() || password().is_empty() { return; }
                    let current = password();
                    password.set(String::new());
                    error.set(None);
                    pending.set(true);
                    spawn(async move {
                        let response = match gloo_net::http::Request::post("/api/auth/recovery/enroll")
                            .json(&serde_json::json!({"current_password":current})) {
                            Ok(request) => request.send().await.ok(),
                            Err(_) => None,
                        };
                        pending.set(false);
                        if let Some(response) = response {
                            if response.ok() {
                                if let Ok(result) = response.json::<RecoverySecret>().await {
                                    recovery_code.set(Some(result.recovery_code));
                                    return;
                                }
                            } else if matches!(response.status(),401|403) {
                                error.set(Some(copy(loc, "The current password could not be verified.", "تأیید رمز عبور فعلی ممکن نشد.")));
                                return;
                            }
                        }
                        error.set(Some(copy(loc, "Could not create a code. Please try again later.", "ساخت کد ممکن نشد. بعداً دوباره تلاش کنید.")));
                    });
                },
                PasswordField { label: copy(loc, "Password to generate a recovery code", "رمز عبور برای ساخت کد بازیابی").to_owned(), name: "recovery-current-password".to_owned(),
                    value: password(), autocomplete: "current-password".to_owned(), reveal_label: copy(loc,"Show password","نمایش رمز عبور").to_owned(),
                    hide_label: copy(loc,"Hide password","پنهان‌کردن رمز عبور").to_owned(),
                    required: true, disabled: pending(), on_change: move |v| password.set(v) }
                if let Some(text) = error() { Message { text: text.to_owned() } }
                Button { label: copy(loc, "Generate recovery code", "ساخت کد بازیابی").to_owned(),
                    button_type: "submit".to_owned(), pending: pending(), disabled: pending() }
            }
        }
    }
}
