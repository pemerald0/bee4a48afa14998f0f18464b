use crate::application::AuthHooks;
use crate::i18n::{format_parent_class_count, use_locale};
use crate::views::role_based::components::ResponsiveDashboardLayout;
use api::server_functions::parent_scoped_functions::get_parent_children_scoped;
use dioxus::prelude::*;

#[component]
pub fn ParentDashboard(section: String) -> Element {
    let current_user = AuthHooks::use_current_user().ok().flatten();
    let locale = use_locale();
    let nav = use_navigator();

    if let Some(user) = current_user {
        let content = match section.as_str() {
            "children" => rsx! { super::children::ChildrenSection {} },
            "ai-chat" => rsx! { super::ai_chat::ParentAcademicChatSection {} },
            "reports"
                if api::product_capabilities::PRODUCTION_PRODUCT_CAPABILITIES.parent_reports =>
            {
                rsx! { super::reports::ReportsSection {} }
            }
            "communication"
                if api::product_capabilities::PRODUCTION_PRODUCT_CAPABILITIES
                    .parent_teacher_communication =>
            {
                rsx! { super::communication::CommunicationSection {} }
            }
            _ => {
                let nav = nav.clone();
                rsx! {
                    ParentOverviewSection {
                        on_navigate: move |next: String| {
                            if next == "overview" {
                                nav.push(crate::Route::DashboardRoute {});
                            } else {
                                nav.push(crate::Route::DashboardSectionRoute { section: next });
                            }
                        },
                    }
                }
            }
        };
        rsx! {
            ResponsiveDashboardLayout {
                user,
                active_section: section,
                children: rsx! { {content} }
            }
        }
    } else {
        rsx! { div { class: "flex min-h-screen items-center justify-center", "{locale.t(\"common.loading\")}" } }
    }
}

const PARENT_HOME_CSS: Asset = asset!("/assets/parent-role-home.css");

#[component]
pub fn ParentOverviewSection(on_navigate: EventHandler<String>) -> Element {
    let locale = use_locale();
    let mut children = use_resource(move || async move { get_parent_children_scoped().await });
    let mut selected_child = use_signal(|| None::<String>);

    rsx! {
        document::Stylesheet { href: PARENT_HOME_CSS }
        div { class: "et-page-stack et-role-home et-role-home--parent", "data-testid": "parent-home",
            header { class: "et-role-home__intro",
                p { class: "et-role-home__eyebrow", "{locale.t(\"parent.home.eyebrow\")}" }
                h2 { "{locale.t(\"parent.home.title\")}" }
                p { "{locale.t(\"parent.dashboard.intro\")}" }
            }

            match children.read().as_ref() {
                None => rsx! { div { class: "et-state-panel", role: "status", "{locale.t(\"parent.dashboard.loading\")}" } },
                Some(Err(_)) => rsx! {
                    div { class: "et-state-panel et-state-panel--error", role: "alert",
                        p { "{locale.t(\"parent.dashboard.load_error\")}" }
                        button { class: "et-inline-action mt-3", onclick: move |_| children.restart(), "{locale.t(\"common.retry\")}" }
                    }
                },
                Some(Ok(items)) if items.is_empty() => rsx! {
                    section { class: "et-parent-home__empty", "aria-labelledby": "parent-home-empty-heading",
                        span { class: "material-icons-outlined et-parent-home__emblem", "aria-hidden": "true", "family_restroom" }
                        h3 { id: "parent-home-empty-heading", "{locale.t(\"parent.dashboard.empty_title\")}" }
                        p { "{locale.t(\"parent.dashboard.empty_description\")}" }
                    }
                },
                Some(Ok(items)) => {
                    let selected_id = selected_child();
                    let current_child = selected_id
                        .as_ref()
                        .and_then(|id| items.iter().find(|child| child.id.as_str() == id.as_str()))
                        .unwrap_or(&items[0]);
                    let active_id = current_child.id.clone();
                    let selected_grade = current_child.grade_level.clone()
                        .unwrap_or_else(|| locale.t("parent.child.grade_not_recorded"));
                    let selected_classes = format_parent_class_count(
                        current_child.enrolled_classes, locale.current()
                    );
                    rsx! {
                        section { class: "et-play-family", "aria-labelledby": "parent-home-learning-heading",
                            div { class: "et-play-family__intro",
                                div {
                                    h3 { class: "et-role-home__heading", id: "parent-home-learning-heading", "{locale.t(\"parent.home.learning\")}" }
                                    p { class: "et-play-family__hint", "{locale.t(\"parent.home.learning_description\")}" }
                                }
                                span { class: "material-icons-outlined et-parent-home__emblem", "aria-hidden": "true", "family_restroom" }
                            }
                            div { class: "et-play-family__tabs", role: "group", "aria-label": locale.t("play.parent.choose_child"),
                                for child in items.iter() {
                                    {
                                        let child_id = child.id.clone();
                                        let active = child.id.as_str() == active_id.as_str();
                                        rsx! {
                                            button {
                                                key: "{child.id}",
                                                class: if active { "et-play-family__tab et-play-family__tab--active" } else { "et-play-family__tab" },
                                                r#type: "button",
                                                dir: "auto",
                                                "aria-pressed": if active { "true" } else { "false" },
                                                "aria-label": child.name.clone(),
                                                onclick: move |_| selected_child.set(Some(child_id.clone())),
                                                span { class: "material-icons-outlined", "aria-hidden": "true", if active { "check_circle" } else { "person" } }
                                                "{child.name}"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "et-play-family__detail",
                                div { class: "et-parent-home__student", "aria-live": "polite", "aria-atomic": "true",
                                    h4 { class: "et-play-family__name", dir: "auto", "{locale.t(\"parent.home.selected_child\")} · {current_child.name}" }
                                    p { class: "et-play-family__hint", dir: "auto", "{selected_grade}" }
                                    p { class: "et-play-family__count",
                                        span { class: "material-icons-outlined", "aria-hidden": "true", "menu_book" }
                                        span { "{selected_classes}" }
                                    }
                                }
                                button {
                                    class: "et-play-family__action",
                                    r#type: "button",
                                    onclick: move |_| on_navigate.call("children".to_string()),
                                    "{locale.t(\"parent.dashboard.view_details\")}"
                                    span { class: "material-icons-outlined et-parent-home__arrow", "aria-hidden": "true", "arrow_forward" }
                                }
                            }
                        }
                        section { class: "et-parent-home__next", "aria-labelledby": "parent-home-next-heading",
                            h3 { class: "et-role-home__heading", id: "parent-home-next-heading", "{locale.t(\"parent.home.next\")}" }
                            div { class: "et-parent-home__next-grid",
                                article { class: "et-parent-home__tile",
                                    span { class: "material-icons-outlined et-parent-home__emblem", "aria-hidden": "true", "auto_awesome" }
                                    div {
                                        h4 { "{locale.t(\"parent.ai.title\")}" }
                                        p { "{locale.t(\"parent.ai.intro\")}" }
                                    }
                                    button { r#type: "button", class: "et-play-family__action",
                                        onclick: move |_| on_navigate.call("ai-chat".to_string()),
                                        "{locale.t(\"parent.ai.open\")}"
                                        span { class: "material-icons-outlined et-parent-home__arrow", "aria-hidden": "true", "arrow_forward" }
                                    }
                                }
                                article { class: "et-parent-home__tile",
                                    span { class: "material-icons-outlined et-parent-home__emblem", "aria-hidden": "true", "notifications" }
                                    div {
                                        h4 { "{locale.t(\"parent.home.notices\")}" }
                                        p { "{locale.t(\"parent.home.notices_description\")}" }
                                    }
                                }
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
    #[test]
    fn parent_overview_uses_product_localization_without_release_commentary() {
        let source = include_str!("dashboard.rs");
        let implementation = source
            .split("#[cfg(test)]")
            .next()
            .expect("parent dashboard implementation before tests");
        assert!(implementation.contains("parent.dashboard.intro"));
        assert!(implementation.contains("format_parent_class_count"));
        assert!(!implementation.contains("Incomplete capabilities"));
        assert!(!implementation.contains("let is_fa"));
        assert!(!implementation.contains("Grade not recorded"));
    }
}
