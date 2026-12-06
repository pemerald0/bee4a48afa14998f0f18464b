use crate::i18n::{use_locale, Locale};
use api::server_functions::parent_update_functions::{
    get_parent_update_schedule, save_parent_update_schedule, ParentUpdateSchedule,
    SaveParentUpdateSchedule,
};
use api::server_functions::school_functions::get_all;
use dioxus::prelude::*;

const PARENT_UPDATE_ADMIN_CSS: Asset = asset!("/assets/parent-update-admin.css");
const MAX_PROMPT_CHARS: usize = 800;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ScheduleDraft {
    enabled: bool,
    interval: String,
    prompt: String,
}

impl Default for ScheduleDraft {
    fn default() -> Self {
        Self {
            enabled: false,
            interval: "3".into(),
            prompt: String::new(),
        }
    }
}

impl From<ParentUpdateSchedule> for ScheduleDraft {
    fn from(schedule: ParentUpdateSchedule) -> Self {
        Self {
            enabled: schedule.enabled,
            interval: schedule.interval_days.to_string(),
            prompt: schedule.prompt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DraftIssue {
    Interval,
    EmptyPrompt,
    LongPrompt,
    ControlCharacter,
}

impl ScheduleDraft {
    fn request(&self, school_id: String) -> Result<SaveParentUpdateSchedule, DraftIssue> {
        let interval_days = self
            .interval
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|value| (1..=30).contains(value))
            .ok_or(DraftIssue::Interval)?;

        let prompt = self.prompt.trim();
        if self.enabled && prompt.is_empty() {
            return Err(DraftIssue::EmptyPrompt);
        }
        if prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(DraftIssue::LongPrompt);
        }
        if prompt
            .chars()
            .any(|character| character.is_control() && character != '\n')
        {
            return Err(DraftIssue::ControlCharacter);
        }

        Ok(SaveParentUpdateSchedule {
            school_id,
            enabled: self.enabled,
            interval_days,
            prompt: prompt.to_owned(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveFeedback {
    Saved,
    Failed,
}

fn copy(locale: Locale, english: &'static str, persian: &'static str) -> &'static str {
    match locale {
        Locale::En => english,
        Locale::Fa => persian,
    }
}

fn example(locale: Locale) -> &'static str {
    copy(locale, "Summarize due assignments", "تکلیف‌های معوق")
}

#[component]
pub(super) fn PlatformParentUpdatesSection() -> Element {
    let locale = use_locale().current();
    let mut schools = use_resource(move || async move { get_all().await });
    let mut selected_school = use_signal(String::new);
    let saving = use_signal(|| false);
    let school_list = schools.read();

    rsx! {
        document::Stylesheet { href: PARENT_UPDATE_ADMIN_CSS }
        section { class: "parent-update-admin", "aria-labelledby": "parent-update-title",
            header { class: "parent-update-admin__header",
                div { class: "parent-update-admin__glyph", "aria-hidden": "true",
                    span { class: "material-icons-outlined", "schedule_send" }
                }
                h1 { id: "parent-update-title",
                    {copy(locale, "Scheduled parent updates", "به‌روزرسانی زمان‌بندی‌شدهٔ والدین")}
                }
                p {
                    {copy(locale,
                        "Choose how often parents receive an AI-written update and what academic topic it should focus on.",
                        "مشخص کنید والدین هر چند روز یک به‌روزرسانی با متن هوش مصنوعی دریافت کنند و موضوع تحصیلی آن چه باشد.",
                    )}
                }
            }

            match school_list.as_ref() {
                None => rsx! {
                    p { class: "parent-update-admin__notice", role: "status",
                        {copy(locale, "Loading schools…", "در حال بارگذاری مدارس…")}
                    }
                },
                Some(Err(_)) => rsx! {
                    div { class: "parent-update-admin__notice",
                        p { role: "alert",
                            {copy(locale, "Schools could not be loaded.", "بارگذاری مدارس ممکن نشد.")}
                        }
                        button { r#type: "button", class: "parent-update-admin__button parent-update-admin__button--quiet",
                            onclick: move |_| schools.restart(),
                            {copy(locale, "Try again", "تلاش دوباره")}
                        }
                    }
                },
                Some(Ok(schools)) if schools.is_empty() => rsx! {
                    p { class: "parent-update-admin__notice",
                        {copy(locale, "There are no schools to configure.", "مدرسه‌ای برای تنظیم وجود ندارد.")}
                    }
                },
                Some(Ok(schools)) => {
                    let school_id = selected_school();
                    // A school must be selected explicitly; no hidden default target.
                    let has_scope = schools.iter().any(|school| school.id.to_string() == school_id);
                    rsx! {
                        div { class: "parent-update-admin__scope",
                            label { r#for: "parent-update-school",
                                {copy(locale, "School", "مدرسه")}
                            }
                            select {
                                id: "parent-update-school",
                                value: "{school_id}",
                                disabled: saving(),
                                onchange: move |event: FormEvent| selected_school.set(event.value()),
                                option { value: "", {copy(locale, "Choose a school", "مدرسه‌ای را انتخاب کنید")} }
                                for school in schools {
                                    option { key: "{school.id}", value: "{school.id}", "{school.name}" }
                                }
                            }
                        }
                        if has_scope {
                            SchoolSchedule { key: "{school_id}", school_id: school_id.clone(), saving }
                        } else {
                            p { class: "parent-update-admin__notice",
                                {copy(locale, "Choose a school to see or change its schedule.", "برای مشاهده یا تغییر برنامه، مدرسه‌ای را انتخاب کنید.")}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SchoolSchedule(school_id: String, saving: Signal<bool>) -> Element {
    let locale = use_locale().current();
    let request_school = school_id.clone();
    let mut schedule = use_resource(move || {
        let id = request_school.clone();
        async move { get_parent_update_schedule(id).await }
    });

    let loaded = schedule.read();
    match loaded.as_ref() {
        None => rsx! {
            p { class: "parent-update-admin__notice", role: "status",
                {copy(locale, "Loading schedule…", "در حال بارگذاری برنامه…")}
            }
        },
        Some(Err(_)) => rsx! {
            div { class: "parent-update-admin__notice",
                p { role: "alert",
                    {copy(locale, "The schedule could not be loaded. No settings have changed.", "برنامه بارگذاری نشد. هیچ تنظیمی تغییر نکرده است.")}
                }
                button { r#type: "button", class: "parent-update-admin__button parent-update-admin__button--quiet",
                    onclick: move |_| schedule.restart(),
                    {copy(locale, "Try again", "تلاش دوباره")}
                }
            }
        },
        Some(Ok(configured)) => {
            let initial = configured
                .clone()
                .map(ScheduleDraft::from)
                .unwrap_or_default();
            rsx! { ScheduleForm { school_id, initial, saving } }
        }
    }
}

#[component]
fn ScheduleForm(school_id: String, initial: ScheduleDraft, mut saving: Signal<bool>) -> Element {
    let locale = use_locale().current();
    let mut saved = use_signal(|| initial.clone());
    let mut draft = use_signal(|| initial);
    let mut feedback = use_signal(|| None::<SaveFeedback>);
    let current = draft();
    let persisted = saved();
    let dirty = current != persisted;
    let issue = current.request(school_id.clone()).err();
    let invalid_interval = issue == Some(DraftIssue::Interval);
    let invalid_prompt = matches!(
        issue,
        Some(DraftIssue::EmptyPrompt | DraftIssue::LongPrompt | DraftIssue::ControlCharacter)
    );
    let prompt_count = current.prompt.trim().chars().count();
    let request_school = school_id;
    let status = if persisted.enabled {
        copy(locale, "Active", "فعال")
    } else {
        copy(locale, "Paused", "متوقف")
    };
    let status_class = if persisted.enabled {
        "parent-update-admin__badge parent-update-admin__badge--active"
    } else {
        "parent-update-admin__badge"
    };

    rsx! {
        div { class: "parent-update-admin__grid",
            form {
                class: "parent-update-admin__panel",
                onsubmit: move |event: FormEvent| {
                    event.prevent_default();
                    if saving() || draft() == saved() {
                        return;
                    }
                    let Ok(request) = draft().request(request_school.clone()) else {
                        return;
                    };
                    saving.set(true);
                    feedback.set(None);
                    spawn(async move {
                        match save_parent_update_schedule(request).await {
                            Ok(server_schedule) => {
                                let accepted = ScheduleDraft::from(server_schedule);
                                saved.set(accepted.clone());
                                draft.set(accepted);
                                feedback.set(Some(SaveFeedback::Saved));
                            }
                            Err(_) => feedback.set(Some(SaveFeedback::Failed)),
                        }
                        saving.set(false);
                    });
                },
                div { class: "parent-update-admin__panel-title",
                    h2 { {copy(locale, "Delivery schedule", "برنامهٔ ارسال")} }
                    span { class: status_class, "{status}" }
                }

                fieldset {
                    disabled: saving(),
                    label { class: "parent-update-admin__toggle-row", r#for: "parent-update-enabled",
                        span {
                            strong { {copy(locale, "Send scheduled updates", "ارسال به‌روزرسانی زمان‌بندی‌شده")} }
                            small { {copy(locale, "Delivery requires a configured AI connection. Turn this off to pause future updates.", "ارسال به اتصال تنظیم‌شدهٔ هوش مصنوعی نیاز دارد. برای توقف ارسال‌های آینده، این گزینه را خاموش کنید.")} }
                        }
                        input {
                            id: "parent-update-enabled",
                            class: "parent-update-admin__toggle",
                            r#type: "checkbox",
                            role: "switch",
                            checked: current.enabled,
                            onchange: move |ev: FormEvent| {
                                draft.write().enabled = ev.checked();
                                feedback.set(None);
                            },
                        }
                    }

                    div { class: "parent-update-admin__field",
                        label { r#for: "parent-update-interval",
                            {copy(locale, "Repeat every (days)", "تکرار هر چند روز")}
                        }
                        input {
                            id: "parent-update-interval",
                            r#type: "number",
                            inputmode: "numeric",
                            min: "1",
                            max: "30",
                            step: "1",
                            required: true,
                            value: "{current.interval}",
                            "aria-invalid": "{invalid_interval}",
                            "aria-describedby": "parent-update-interval-help",
                            oninput: move |ev: FormEvent| {
                                draft.write().interval = ev.value();
                                feedback.set(None);
                            },
                        }
                        p { id: "parent-update-interval-help",
                            {copy(locale, "Use a whole number from 1 to 30. The first update is due after one interval.", "عددی صحیح بین ۱ تا ۳۰ وارد کنید. اولین ارسال پس از سپری‌شدن یک دوره انجام می‌شود.")}
                        }
                    }

                    div { class: "parent-update-admin__field",
                        div { class: "parent-update-admin__field-head",
                            label { r#for: "parent-update-prompt",
                                {copy(locale, "Summary focus", "موضوع خلاصه")}
                            }
                            button {
                                r#type: "button",
                                class: "parent-update-admin__button parent-update-admin__button--quiet",
                                disabled: !current.prompt.trim().is_empty(),
                                onclick: move |_| {
                                    draft.write().prompt = example(locale).into();
                                    feedback.set(None);
                                },
                                {copy(locale, "Use example", "استفاده از نمونه")}
                            }
                        }
                        textarea {
                            id: "parent-update-prompt",
                            dir: "auto",
                            rows: "5",
                            required: current.enabled,
                            value: "{current.prompt}",
                            placeholder: "{example(locale)}",
                            "aria-invalid": "{invalid_prompt}",
                            "aria-describedby": "parent-update-prompt-help",
                            oninput: move |ev: FormEvent| {
                                draft.write().prompt = ev.value();
                                feedback.set(None);
                            },
                        }
                        div { class: "parent-update-admin__prompt-help",
                            p { id: "parent-update-prompt-help",
                                if issue == Some(DraftIssue::LongPrompt) {
                                    {copy(locale, "Shorten the instructions to 800 characters or fewer.", "دستورالعمل را به ۸۰۰ نویسه یا کمتر کاهش دهید.")}
                                } else if issue == Some(DraftIssue::ControlCharacter) {
                                    {copy(locale, "Remove hidden control characters from the instructions.", "نویسه‌های کنترلی پنهان را از دستورالعمل حذف کنید.")}
                                } else if issue == Some(DraftIssue::EmptyPrompt) {
                                    {copy(locale, "Add instructions before turning on updates. Do not include private student details.", "برای فعال‌کردن به‌روزرسانی، دستورالعملی بدون اطلاعات خصوصی دانش‌آموزان وارد کنید.")}
                                } else {
                                    {copy(locale, "Mention grades, due assignments or both. Other wording gives a general overview. Your text selects the topic; it is not sent to the model.", "نمره‌ها، تکلیف‌های معوق یا هر دو را ذکر کنید. عبارت‌های دیگر نمای کلی می‌دهند. متن شما فقط موضوع را تعیین می‌کند و برای مدل ارسال نمی‌شود.")}
                                }
                            }
                            bdi { dir: "ltr", "{prompt_count} / {MAX_PROMPT_CHARS}" }
                        }
                    }
                }
                footer { class: "parent-update-admin__actions",
                    button {
                        r#type: "submit",
                        class: "parent-update-admin__button parent-update-admin__button--primary",
                        "data-testid": "parent-update-save",
                        disabled: saving() || !dirty || issue.is_some(),
                        if saving() {
                            {copy(locale, "Saving…", "در حال ذخیره…")}
                        } else {
                            {copy(locale, "Save schedule", "ذخیرهٔ برنامه")}
                        }
                    }
                    if let Some(result) = feedback() {
                        if result == SaveFeedback::Saved {
                            p { class: "parent-update-admin__saved", role: "status", "data-testid": "parent-update-feedback",
                                {copy(locale, "Schedule saved.", "برنامه ذخیره شد.")}
                            }
                        } else {
                            p { class: "parent-update-admin__error", role: "alert", "data-testid": "parent-update-feedback",
                                {copy(locale, "The schedule could not be saved. Your changes are still here; try again.", "برنامه ذخیره نشد. تغییرات شما باقی مانده‌اند؛ دوباره تلاش کنید.")}
                            }
                        }
                    }
                }
            }

            aside { class: "parent-update-admin__panel parent-update-admin__delivery",
                h2 { {copy(locale, "Where updates go", "محل نمایش به‌روزرسانی‌ها")} }
                ul {
                    li {
                        span { class: "material-icons-outlined", "aria-hidden": "true", "chat_bubble" }
                        div {
                            strong { {copy(locale, "Parent AI chat", "گفت‌وگوی هوش مصنوعی والدین")} }
                            p { {copy(locale, "The update appears in the linked student's chat.", "به‌روزرسانی در گفت‌وگوی دانش‌آموز مرتبط نمایش داده می‌شود.")} }
                        }
                    }
                    li {
                        span { class: "material-icons-outlined", "aria-hidden": "true", "notifications" }
                        div {
                            strong { {copy(locale, "In-app notifications", "اعلان‌های درون‌برنامه‌ای")} }
                            p { {copy(locale, "A notification points parents to the new update.", "اعلان، والدین را به به‌روزرسانی جدید هدایت می‌کند.")} }
                        }
                    }
                    li {
                        span { class: "material-icons-outlined", "aria-hidden": "true", "lock" }
                        div {
                            strong { {copy(locale, "Parent consent", "رضایت والدین")} }
                            p {
                                {copy(locale,
                                    "Only opted-in parents receive updates for their linked child. The AI writes the wording; EduTalent adds published academic facts without sharing student records with the model. Pausing keeps previous updates.",
                                    "به‌روزرسانی فقط برای والدینی ارسال می‌شود که آن را برای فرزند مرتبط فعال کرده‌اند. هوش مصنوعی متن را می‌نویسد و ادوتلنت اطلاعات تحصیلی منتشرشده را بدون ارسال سوابق دانش‌آموز به مدل اضافه می‌کند. توقف برنامه پیام‌های قبلی را حذف نمی‌کند.",
                                )}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_default_does_not_require_a_prompt() {
        let input = ScheduleDraft::default()
            .request("school-a".to_owned())
            .unwrap_or_else(|_| panic!("disabled default must be valid"));
        assert!(!input.enabled);
        assert_eq!(input.interval_days, 3);
        assert_eq!(input.school_id, "school-a");
        assert!(input.prompt.is_empty());
    }

    #[test]
    fn enabled_schedule_requires_a_prompt_and_a_whole_day_interval() {
        let mut draft = ScheduleDraft {
            enabled: true,
            prompt: " ".into(),
            ..ScheduleDraft::default()
        };
        assert_eq!(
            draft.request("school".to_owned()).err(),
            Some(DraftIssue::EmptyPrompt)
        );
        draft.prompt = "Report recent progress.".into();
        for interval in ["0", "31", "3.5", "", "-1"] {
            draft.interval = interval.into();
            assert_eq!(
                draft.request("school".into()).err(),
                Some(DraftIssue::Interval)
            );
        }
    }

    #[test]
    fn prompt_size_uses_unicode_characters_instead_of_bytes() {
        let mut draft = ScheduleDraft {
            enabled: true,
            interval: "30".into(),
            prompt: "آ".repeat(MAX_PROMPT_CHARS),
        };
        assert!(draft.request("school".into()).is_ok());
        draft.prompt.push('آ');
        assert_eq!(
            draft.request("school".into()).err(),
            Some(DraftIssue::LongPrompt)
        );
    }
}
