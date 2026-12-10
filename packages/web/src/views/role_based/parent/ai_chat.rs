//! Interactive questions stay in memory, scoped to the currently selected child.
//! Scheduled school updates are a separate, explicitly enabled feed.
use crate::i18n::{format_product_datetime_text, use_locale};
use crate::ui::safe_keyboard_key;
use api::server_functions::parent_scoped_functions::{
    ask_parent_academic_chat, get_parent_children_scoped, ParentAcademicChatRequest,
};
use api::server_functions::parent_update_functions::{
    get_parent_update_feed, set_parent_chat_consent, set_parent_update_subscription,
    ParentScheduledMessage,
};
use dioxus::prelude::*;

const HISTORY_LIMIT: usize = 6;
const QUESTION_LIMIT: usize = 800;
const PRIOR_QUESTION_LIMIT: usize = 400;
const TRANSCRIPT_ID: &str = "et-parent-chat-transcript";

#[derive(Clone, PartialEq)]
struct ChatTurn {
    question: String,
    answer: String,
    as_of: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActivityMode {
    All,
    Chat,
    Updates,
}

impl ActivityMode {
    fn label(self) -> &'static str {
        match self {
            Self::All => "parent.ai.activity_all",
            Self::Chat => "parent.ai.activity_chat",
            Self::Updates => "parent.ai.activity_updates",
        }
    }

    fn shows_chat(self) -> bool {
        self != Self::Updates
    }

    fn shows_updates(self) -> bool {
        self != Self::Chat
    }
}

enum TranscriptItem<'a> {
    Scheduled(usize, &'a ParentScheduledMessage),
    Interactive(u64, &'a ChatTurn),
}

impl TranscriptItem<'_> {
    fn timestamp(&self) -> Option<chrono::DateTime<chrono::FixedOffset>> {
        let as_of = match self {
            Self::Scheduled(_, item) => &item.as_of,
            Self::Interactive(_, item) => &item.as_of,
        };
        chrono::DateTime::parse_from_rfc3339(as_of).ok()
    }
}

fn safe_question(text: &str, limit: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= limit
        && !text.chars().any(|c| c.is_control() && c != '\n')
}

fn prior_questions(turns: &[ChatTurn]) -> Vec<String> {
    let mut previous: Vec<String> = turns
        .iter()
        .rev()
        .filter(|turn| safe_question(&turn.question, PRIOR_QUESTION_LIMIT))
        .take(3)
        .map(|turn| turn.question.clone())
        .collect();
    previous.reverse();
    previous
}

fn enter_sends(event: &KeyboardEvent) -> bool {
    if safe_keyboard_key(event) != Some(Key::Enter)
        || event
            .modifiers()
            .intersects(Modifiers::SHIFT | Modifiers::ALT | Modifiers::CONTROL | Modifiers::META)
    {
        return false;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let data = event.data();
        if let Some(raw) = data.downcast::<web_sys::KeyboardEvent>() {
            // IME confirmation is not a request to send a message.
            if raw.is_composing() || raw.key_code() == 229 {
                return false;
            }
        }
    }
    true
}

fn reveal_latest_turn() {
    #[cfg(target_arch = "wasm32")]
    if let Some(transcript) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(TRANSCRIPT_ID))
    {
        // Scroll the bounded conversation, not the dashboard or the mobile page.
        if transcript.scroll_height() > transcript.client_height() {
            transcript.set_scroll_top(transcript.scroll_height());
        } else if let Some(conversation) = transcript.parent_element() {
            conversation.set_scroll_top(conversation.scroll_height());
        }
    }
}

#[component]
fn SparkIcon() -> Element {
    rsx! {
        svg { view_box: "0 0 24 24", fill: "none", stroke: "currentColor",
            stroke_width: "1.65", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
            path { d: "M10 17c0-4-2-6-6-6 4 0 6-2 6-6 0 4 2 6 6 6-4 0-6 2-6 6Z" }
            path { d: "M18 7c0-1.6-.9-2.5-2.5-2.5C17.1 4.5 18 3.6 18 2c0 1.6.9 2.5 2.5 2.5C18.9 4.5 18 5.4 18 7ZM17 19v-4m-2 2h4" }
        }
    }
}

#[component]
pub fn ParentAcademicChatSection() -> Element {
    let locale = use_locale();
    let mut children = use_resource(move || async move { get_parent_children_scoped().await });
    let mut selected_child = use_signal(String::new);

    rsx! {
        div { class: "et-page-stack et-parent-chat",
            header { class: "et-parent-chat__header",
                span { class: "et-parent-chat__mark", SparkIcon {} }
                div {
                    h2 { class: "et-parent-chat__title", "{locale.t(\"parent.ai.title\")}" }
                    p { class: "et-parent-chat__subtitle", "{locale.t(\"parent.ai.intro\")}" }
                }
            }
            match children.read().as_ref() {
                None => rsx! { p { class: "et-parent-chat__state", role: "status", "{locale.t(\"parent.dashboard.loading\")}" } },
                Some(Err(_)) => rsx! {
                    div { class: "et-parent-chat__state", role: "alert",
                        p { "{locale.t(\"parent.children.load_error\")}" }
                        button { r#type: "button", class: "et-parent-chat__secondary", onclick: move |_| children.restart(),
                            "{locale.t(\"common.retry\")}"
                        }
                    }
                },
                Some(Ok(items)) if items.is_empty() => rsx! {
                    p { class: "et-parent-chat__state", role: "status", "{locale.t(\"parent.dashboard.empty_description\")}" }
                },
                Some(Ok(items)) => {
                    let child_id = selected_child();
                    rsx! {
                        section { class: "et-parent-chat__workspace", "aria-label": locale.t("parent.ai.title"),
                            div { class: "et-parent-chat__scope",
                                label { class: "et-parent-chat__child-picker",
                                    span { "{locale.t(\"parent.ai.select_child\")}" }
                                    select {
                                        value: "{child_id}",
                                        onchange: move |event| selected_child.set(event.value()),
                                        option { value: "", "{locale.t(\"parent.ai.choose_child\")}" }
                                        for child in items.iter() {
                                            option { key: "{child.id}", value: "{child.id}", "{child.name}" }
                                        }
                                    }
                                }
                            }
                            if child_id.is_empty() {
                                div { class: "et-parent-chat__welcome et-parent-chat__welcome--pick",
                                    span { class: "et-parent-chat__mark", SparkIcon {} }
                                    p { role: "status", "{locale.t(\"parent.ai.choose_child\")}" }
                                }
                            } else {
                                ChildConversation { key: "{child_id}", child_id: child_id.clone() }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ChildConversation(child_id: String) -> Element {
    let locale = use_locale();
    let mut mode = use_signal(|| ActivityMode::All);
    let mut question = use_signal(String::new);
    let mut messages = use_signal(Vec::<ChatTurn>::new);
    let mut interactive_busy = use_signal(|| false);
    let mut interactive_override = use_signal(|| None::<bool>);
    let mut interactive_error = use_signal(|| false);
    let mut pending = use_signal(|| None::<String>);
    let mut send_error = use_signal(|| false);
    let mut next_message = use_signal(|| 0u64);
    let mut composer = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut subscription_busy = use_signal(|| false);
    let mut subscription_override = use_signal(|| None::<bool>);
    let mut subscription_error = use_signal(|| false);
    let feed_child = child_id.clone();
    let mut feed = use_resource(move || {
        let id = feed_child.clone();
        async move { get_parent_update_feed(id).await }
    });

    use_effect(move || {
        let response = feed.read();
        if let Some(Ok(settings)) = response.as_ref() {
            if !subscription_busy() && subscription_override() == Some(settings.enabled) {
                subscription_override.set(None);
            }
            if !interactive_busy() && interactive_override() == Some(settings.interactive_consent) {
                interactive_override.set(None);
            }
        }
    });

    // Refresh only this mounted child-scoped view, never background-poll
    // other children or hit the provider. The feed itself is stored by the server.
    #[cfg(target_arch = "wasm32")]
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(60_000).await;
            if !subscription_busy() && !interactive_busy() {
                feed.restart();
            }
        }
    });

    let pref_child_id = child_id.clone();
    let mut save_interactive_consent = move |enabled: bool| {
        if interactive_busy() || pending().is_some() {
            return;
        }
        let id = pref_child_id.clone();
        interactive_busy.set(true);
        interactive_error.set(false);
        spawn(async move {
            match set_parent_chat_consent(id, enabled).await {
                Ok(()) => {
                    interactive_override.set(Some(enabled));
                    feed.restart();
                }
                Err(_) => interactive_error.set(true),
            }
            interactive_busy.set(false);
        });
    };
    let mut revoke_interactive_consent = save_interactive_consent.clone();
    let feed_status = feed.read();
    let update_feed = feed_status.as_ref().and_then(|result| result.as_ref().ok());
    let saved_interactive = update_feed.map(|status| status.interactive_consent);
    let consented = interactive_override().or(saved_interactive) == Some(true);

    let submit_child_id = child_id.clone();
    let mut send = move || {
        if !mode().shows_chat() || pending().is_some() || interactive_busy() || !consented {
            return;
        }
        let current_question = question().trim().to_string();
        if !safe_question(&current_question, QUESTION_LIMIT) {
            return;
        }
        let req = ParentAcademicChatRequest {
            child_id: submit_child_id.clone(),
            question: current_question.clone(),
            prior_questions: prior_questions(&messages.read()),
            consent_to_provider: true,
            locale: locale.current().code().to_string(),
        };
        pending.set(Some(current_question.clone()));
        question.set(String::new());
        send_error.set(false);
        spawn(async move {
            match ask_parent_academic_chat(req).await {
                Ok(reply) => {
                    let mut turns = messages.write();
                    if turns.len() == HISTORY_LIMIT {
                        turns.remove(0);
                    }
                    turns.push(ChatTurn {
                        question: current_question,
                        answer: reply.answer,
                        as_of: reply.as_of,
                    });
                    next_message += 1;
                }
                Err(_) => {
                    question.set(current_question);
                    send_error.set(true);
                }
            }
            pending.set(None);
            if mode().shows_chat() {
                if let Some(element) = composer() {
                    let _ = element.set_focus(true).await;
                }
            }
        });
    };
    let mut keypad_send = send.clone();
    let scheduled_count = update_feed.map_or(0, |status| status.messages.len());
    let current_messages = messages();
    let pending_question = pending();
    let is_pending = pending_question.is_some();
    let selected = mode();
    let show_chat = selected.shows_chat();
    let show_updates = selected.shows_updates();
    let chat_empty = current_messages.is_empty() && !is_pending;
    let is_empty = (!show_chat || chat_empty) && (!show_updates || scheduled_count == 0);
    let reveal_new_schedule = current_messages.is_empty() && !is_pending;
    let message_offset = next_message().saturating_sub(current_messages.len() as u64);
    let pref_child_id = child_id.clone();
    let confirmed_enabled = update_feed.is_some_and(|status| status.enabled);
    let shown_enabled = subscription_override().unwrap_or(confirmed_enabled);

    let mut transcript = update_feed
        .into_iter()
        .flat_map(|status| status.messages.iter().enumerate())
        .map(|(index, message)| TranscriptItem::Scheduled(index, message))
        .chain(
            (message_offset..)
                .zip(current_messages.iter())
                .map(|(index, turn)| TranscriptItem::Interactive(index, turn)),
        )
        .collect::<Vec<_>>();
    transcript.sort_by_cached_key(TranscriptItem::timestamp);

    rsx! {
        div { class: "et-parent-chat__activity",
            p { id: "et-parent-chat-activity-label", "{locale.t(\"parent.ai.activity\")}" }
            div {
                class: "et-parent-chat__activity-controls",
                role: "group",
                "aria-labelledby": "et-parent-chat-activity-label",
                for option in [ActivityMode::All, ActivityMode::Chat, ActivityMode::Updates] {
                    button {
                        key: "{option.label()}",
                        r#type: "button",
                        "aria-pressed": if selected == option { "true" } else { "false" },
                        "aria-controls": "et-parent-chat-activity-panel",
                        onclick: move |_| mode.set(option),
                        "{locale.t(option.label())}"
                        if option == ActivityMode::Updates && update_feed.is_some() {
                            span { class: "et-parent-chat__activity-count", "{scheduled_count}" }
                        }
                    }
                }
            }
        }
        div { id: "et-parent-chat-activity-panel", class: "et-parent-chat__conversation",
            if let Some(status) = update_feed {
                if show_updates && (status.school_schedule_enabled || status.enabled) {
                    div { class: "et-parent-chat__subscription",
                        label {
                            input {
                                r#type: "checkbox",
                                "aria-label": locale.t("parent.ai.updates"),
                                "aria-describedby": "et-parent-chat-subscription-copy",
                                checked: shown_enabled,
                                disabled: subscription_busy(),
                                onchange: move |event| {
                                    let id = pref_child_id.clone();
                                    let enabled = event.checked();
                                    let lang = locale.current().code().to_string();
                                    subscription_busy.set(true);
                                    subscription_override.set(Some(enabled));
                                    subscription_error.set(false);
                                    spawn(async move {
                                        if set_parent_update_subscription(id, enabled, lang).await.is_err() {
                                            subscription_override.set(Some(confirmed_enabled));
                                            subscription_error.set(true);
                                        }
                                        feed.restart();
                                        subscription_busy.set(false);
                                    });
                                },
                            }
                            span { "{locale.t(\"parent.ai.updates\")}" }
                        }
                        p { id: "et-parent-chat-subscription-copy", "{locale.t(\"parent.ai.updates_consent\")}" }
                        if subscription_error() {
                            p { class: "et-parent-chat__settings-error", role: "status", "{locale.t(\"parent.ai.updates_error\")}" }
                        }
                    }
                }
            }
            if show_chat && !consented && (saved_interactive.is_some() || interactive_override().is_some()) {
                div { class: "et-parent-chat__consent", "data-testid": "parent-chat-opt-in",
                    div {
                        strong { "{locale.t(\"parent.ai.enable\")}" }
                        p { "{locale.t(\"parent.ai.consent\")}" }
                    }
                    button {
                        r#type: "button",
                        class: "et-parent-chat__secondary",
                        disabled: interactive_busy(),
                        onclick: move |_| save_interactive_consent(true),
                        "{locale.t(\"parent.ai.enable_action\")}"
                    }
                }
            }
            div {
                id: TRANSCRIPT_ID,
                class: "et-parent-chat__history",
                role: "log",
                tabindex: if is_empty { "-1" } else { "0" },
                "aria-label": locale.t("parent.ai.history"),
                for entry in transcript {
                    match entry {
                        TranscriptItem::Scheduled(index, update) => rsx! { article {
                            key: "scheduled-{update.id}",
                            class: "et-parent-chat__message et-parent-chat__message--scheduled",
                            hidden: !show_updates,
                            onmounted: move |_| {
                                if show_updates && index + 1 == scheduled_count && reveal_new_schedule {
                                    reveal_latest_turn();
                                }
                            },
                            div { class: "et-parent-chat__reply",
                                span { class: "et-parent-chat__reply-mark", SparkIcon {} }
                                div { class: "et-parent-chat__reply-body",
                                    p { class: "et-parent-chat__byline",
                                        strong { "{locale.t(\"parent.ai.updates_sender\")}" }
                                        span { class: "et-parent-chat__badge", "{locale.t(\"parent.ai.scheduled\")}" }
                                        span { class: "et-parent-chat__date", "{format_product_datetime_text(&update.as_of, locale.current())}" }
                                    }
                                    p { class: "et-parent-chat__text", dir: "auto", "{update.answer}" }
                                }
                            }
                        } },
                        TranscriptItem::Interactive(number, turn) => rsx! { article {
                        key: "question-{number}",
                        class: "et-parent-chat__message",
                        hidden: !show_chat,
                        onmounted: move |_| { if show_chat { reveal_latest_turn(); } },
                        p { class: "et-parent-chat__bubble", dir: "auto", "{turn.question}" }
                        div { class: "et-parent-chat__reply",
                            span { class: "et-parent-chat__reply-mark", SparkIcon {} }
                            div { class: "et-parent-chat__reply-body",
                                p { class: "et-parent-chat__byline",
                                    strong { "{locale.t(\"parent.ai.assistant\")}" }
                                    span { class: "et-parent-chat__date", "{format_product_datetime_text(&turn.as_of, locale.current())}" }
                                }
                                p { class: "et-parent-chat__text", dir: "auto", "{turn.answer}" }
                            }
                        }
                        } },
                    }
                }
                if let Some(outgoing) = pending_question {
                    div { class: "et-parent-chat__message", hidden: !show_chat,
                        onmounted: move |_| { if show_chat { reveal_latest_turn(); } },
                        p { class: "et-parent-chat__bubble", dir: "auto", "{outgoing}" }
                        p { class: "et-parent-chat__loading", role: "status",
                            span { class: "et-parent-chat__loading-dot", "aria-hidden": "true" }
                            "{locale.t(\"parent.ai.generating\")}"
                        }
                    }
                }
            }
            if !show_chat && is_empty && update_feed.is_some() {
                p { class: "et-parent-chat__updates-empty", role: "status", "{locale.t(\"parent.ai.activity_empty_updates\")}" }
            }
            if !show_chat && feed_status.as_ref().is_none() {
                p { class: "et-parent-chat__updates-empty", role: "status", "{locale.t(\"common.loading\")}" }
            }
            if show_chat && is_empty {
                div { class: "et-parent-chat__welcome",
                    span { class: "et-parent-chat__mark", SparkIcon {} }
                    p { class: "et-parent-chat__welcome-title", "{locale.t(\"parent.ai.welcome\")}" }
                    p { class: "et-parent-chat__empty", role: "status", "{locale.t(\"parent.ai.empty\")}" }
                    div { class: "et-parent-chat__suggestions",
                        for key in ["parent.ai.example_missing", "parent.ai.example_home"] {
                            button {
                                key: "{key}",
                                r#type: "button",
                                onclick: move |_| {
                                    question.set(locale.t(key).to_string());
                                    if let Some(element) = composer() {
                                        spawn(async move { let _ = element.set_focus(true).await; });
                                    }
                                },
                                "{locale.t(key)}"
                            }
                        }
                    }
                }
            }
            if feed_status.as_ref().is_some_and(Result::is_err) {
                div { class: "et-parent-chat__feed-status",
                    p { role: "status", "{locale.t(\"parent.ai.updates_load_error\")}" }
                    button { r#type: "button", class: "et-parent-chat__secondary",
                        onclick: move |_| feed.restart(), "{locale.t(\"common.retry\")}"
                    }
                }
            }
        }
        form {
            class: "et-parent-chat__composer",
            hidden: !show_chat,
            "data-testid": "parent-chat-composer",
            "data-chat-consent": if consented { "enabled" } else if saved_interactive.is_some() || interactive_override().is_some() { "disabled" } else { "unknown" },
            onsubmit: move |event| {
                event.prevent_default();
                send();
            },
            if send_error() {
                p { class: "et-parent-chat__error", role: "alert", "{locale.t(\"parent.ai.unavailable\")}" }
            }
            if interactive_error() {
                p { class: "et-parent-chat__error", role: "status", "{locale.t(\"parent.ai.chat_consent_error\")}" }
            }
            div { class: "et-parent-chat__input-wrap",
                textarea {
                    id: "et-parent-chat-question",
                    "aria-label": locale.t("parent.ai.question"),
                    rows: "2",
                    maxlength: "{QUESTION_LIMIT}",
                    placeholder: locale.t("parent.ai.placeholder"),
                    "aria-describedby": "et-parent-chat-privacy",
                    value: "{question}",
                    dir: "auto",
                    readonly: is_pending,
                    onmounted: move |element| composer.set(Some(element.data())),
                    oninput: move |event| question.set(event.value()),
                    onkeydown: move |event| {
                        if enter_sends(&event) && consented && !interactive_busy() && pending().is_none()
                            && safe_question(&question(), QUESTION_LIMIT)
                        {
                            event.prevent_default();
                            keypad_send();
                        }
                    },
                }
                button {
                    class: "et-parent-chat__send",
                    r#type: "submit",
                    "aria-label": locale.t("parent.ai.ask"),
                    title: locale.t("parent.ai.ask"),
                    disabled: is_pending || interactive_busy() || !consented || !safe_question(&question(), QUESTION_LIMIT),
                    svg { view_box: "0 0 24 24", fill: "none", stroke: "currentColor",
                        stroke_width: "1.9", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                        path { d: "M12 19V5m-6 6 6-6 6 6" }
                    }
                }
            }
            details { class: "et-parent-chat__privacy",
                summary { "{locale.t(\"parent.ai.privacy_controls\")}" }
                p { id: "et-parent-chat-privacy", role: "note", "{locale.t(\"parent.ai.privacy\")}" }
                if consented {
                    button {
                        r#type: "button",
                        class: "et-parent-chat__secondary",
                        disabled: interactive_busy() || is_pending,
                        onclick: move |_| revoke_interactive_consent(false),
                        "{locale.t(\"parent.ai.revoke_action\")}"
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
    fn history_uses_last_three_questions_eligible_for_the_api() {
        let turns = [
            "first".into(),
            "x".repeat(401),
            "two".into(),
            "three".into(),
            "four".into(),
        ]
        .into_iter()
        .map(|question| ChatTurn {
            question,
            answer: String::new(),
            as_of: String::new(),
        })
        .collect::<Vec<_>>();
        assert_eq!(prior_questions(&turns), ["two", "three", "four"]);
        assert_eq!(prior_questions(&turns[..3]), ["first", "two"]);
    }

    #[test]
    fn composer_accepts_newlines_and_rejects_empty_or_control_text() {
        assert!(safe_question("سؤال اول\nسؤال دوم", QUESTION_LIMIT));
        assert!(!safe_question(" \n ", QUESTION_LIMIT));
        assert!(!safe_question("abc\0", QUESTION_LIMIT));
        assert!(!safe_question(
            &"x".repeat(QUESTION_LIMIT + 1),
            QUESTION_LIMIT
        ));
    }
}
