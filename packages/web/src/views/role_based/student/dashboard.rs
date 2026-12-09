use super::assignments::{
    use_assignment_focus_refresh, use_assignment_status_poll, AssignmentDetailModal,
    AssignmentWorkModal,
};
use crate::application::AuthHooks;
use crate::i18n::{assignment_status_label, format_product_date_text, use_locale};
use crate::views::role_based::components::ResponsiveDashboardLayout;
use api::server_functions::dashboard_functions::{
    get_student_assignments, get_student_classes_view, StudentAssignmentInfo,
    StudentAssignmentPresentationState,
};
use dioxus::prelude::*;

const STUDENT_TODAY_CSS: Asset = asset!("/assets/student-today.css");

#[component]
pub fn StudentDashboard(section: String) -> Element {
    let current_user = AuthHooks::use_current_user().ok().flatten();
    let locale = use_locale();
    let nav = use_navigator();

    if let Some(user) = current_user {
        let content = match section.as_str() {
            "classes" => rsx! { super::classes::Classes {} },
            "assignments" => rsx! { super::assignments::AssignmentsSection {} },
            "grades" => rsx! { super::grades::GradesSection {} },
            "schedule" if api::product_capabilities::PRODUCTION_PRODUCT_CAPABILITIES.timetable => {
                rsx! { super::schedule::ScheduleSection {} }
            }
            _ => {
                let nav = nav.clone();
                rsx! {
                    StudentOverviewSection {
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

#[derive(Clone, PartialEq)]
enum TodayModal {
    Details(String, StudentAssignmentPresentationState),
    Work(String),
}

#[derive(Clone, Copy, PartialEq)]
enum TodayActivity {
    All,
    ToDo,
    Waiting,
    Feedback,
}

#[component]
pub fn StudentOverviewSection(on_navigate: EventHandler<String>) -> Element {
    let locale = use_locale();
    let mut activity = use_signal(|| TodayActivity::All);
    let mut modal = use_signal(|| None::<TodayModal>);
    let mut return_focus = use_signal(|| None::<String>);
    let mut refreshing = use_signal(|| true);
    let classes = use_resource(move || async move { get_student_classes_view().await });
    let mut assignments = use_resource(move || async move {
        let result = get_student_assignments().await;
        refreshing.set(false);
        result
    });
    let refresh = Callback::new(move |_: ()| {
        if !refreshing() && modal().is_none() {
            refreshing.set(true);
            assignments.restart();
        }
    });
    use_assignment_focus_refresh(refresh);
    let poll_active = use_memo(move || {
        !refreshing()
            && modal().is_none()
            && matches!(
                assignments.read().as_ref(),
                Some(Ok(items)) if items.iter().any(|item| item.presentation_state == StudentAssignmentPresentationState::Submitted)
            )
    });
    let poll_failed = use_memo(move || {
        !refreshing() && modal().is_none() && matches!(assignments.read().as_ref(), Some(Err(_)))
    });
    use_assignment_status_poll(poll_active, poll_failed, refresh);

    // The originating card may have changed groups after a successful submission.
    use_effect(move || {
        if modal().is_none() && !refreshing() && assignments.read().is_some() {
            if let Some(id) = return_focus() {
                restore_today_focus(&id);
                return_focus.set(None);
            }
        }
    });

    let open = Callback::new(
        move |(id, state): (String, StudentAssignmentPresentationState)| {
            return_focus.set(Some(format!("student-today-open-{id}")));
            modal.set(Some(TodayModal::Details(id, state)));
        },
    );
    let close = Callback::new(move |_: ()| {
        modal.set(None);
        refresh.call(());
    });

    rsx! {
        document::Link { rel: "stylesheet", href: STUDENT_TODAY_CSS }
        div { class: "et-today", "data-testid": "student-today",
            header { class: "et-today__intro",
                p { class: "et-today__eyebrow", "{locale.t(\"student.today.workspace\")}" }
                h2 { class: "et-today__title", id: "student-today-title", tabindex: "-1",
                    "{locale.t(\"student.today.title\")}"
                }
                p { "{locale.t(\"student.today.intro\")}" }
            }
            match assignments.read().as_ref() {
                None => rsx! {
                    div { class: "et-state-panel", role: "status", "{locale.t(\"student.dashboard.loading_assignments\")}" }
                },
                Some(Err(_)) => rsx! {
                    div { class: "et-state-panel et-state-panel--error",
                        p { role: "alert", "{locale.t(\"student.dashboard.assignments_load_error\")}" }
                        button {
                            class: "et-today__button",
                            r#type: "button",
                            disabled: refreshing(),
                            onclick: move |_| refresh.call(()),
                            "{locale.t(\"student.assignments.try_again\")}"
                        }
                    }
                },
                Some(Ok(items)) => {
                    let queue = attention_queue(items);
                    let waiting = items.iter().rev().filter(|row| row.presentation_state == StudentAssignmentPresentationState::Submitted);
                    let graded = items.iter().rev().filter(|row| row.presentation_state == StudentAssignmentPresentationState::Graded);
                    let active = activity();
                    let tabs = [
                        (TodayActivity::All, "student.today.activity_all", "apps", None),
                        (TodayActivity::ToDo, "student.today.activity_todo", "assignment", Some(queue.len())),
                        (TodayActivity::Waiting, "student.today.activity_waiting", "schedule", Some(waiting.clone().count())),
                        (TodayActivity::Feedback, "student.today.activity_feedback", "chat_bubble_outline", Some(graded.clone().count())),
                    ];
                    rsx! {
                        section {
                            class: "et-today__hero",
                            "data-testid": "student-today-priority",
                            "aria-labelledby": "student-today-next",
                            div { class: "et-today__hero-body",
                                p { class: "et-today__eyebrow", "{locale.t(\"student.today.up_next\")}" }
                                if let Some(item) = queue.first() {
                                    {
                                        let status = assignment_status_label(item.presentation_state.display_name(), locale.current());
                                        let date = format_product_date_text(&item.due_date, locale.current());
                                        let (id, state) = (item.id.clone(), item.presentation_state);
                                        rsx! {
                                            h3 { id: "student-today-next", dir: "auto", "{item.title}" }
                                            p { dir: "auto", "{item.class_name} · {date}" }
                                            p { class: "et-today__hero-status", "{status}" }
                                            button {
                                                class: "et-today__button et-today__button--hero",
                                                id: "student-today-open-{item.id}",
                                                r#type: "button",
                                                onclick: move |_| open.call((id.clone(), state)),
                                                "{locale.t(\"student.today.open_assignment\")}"
                                                TodayArrow {}
                                            }
                                        }
                                    }
                                } else if items.is_empty() {
                                    h3 { id: "student-today-next", "{locale.t(\"student.assignments.empty_title\")}" }
                                    p { "{locale.t(\"student.assignments.empty_description\")}" }
                                } else {
                                    h3 { id: "student-today-next", "{locale.t(\"student.today.caught_up\")}" }
                                    p { "{locale.t(\"student.today.caught_up_detail\")}" }
                                }
                            }
                            div { class: "et-today__orb", "aria-hidden": "true", "✦" }
                        }
                        section { class: "et-today__activity", "aria-labelledby": "student-today-activity",
                            div { class: "et-today__activity-copy",
                                h3 { id: "student-today-activity", "{locale.t(\"student.today.activity\")}" }
                                p { "{locale.t(\"student.today.activity_hint\")}" }
                            }
                            div { class: "et-today__activity-options", role: "group",
                                "aria-labelledby": "student-today-activity",
                                for (filter, label, icon, count) in tabs {
                                    button { class: "et-today__activity-option", r#type: "button",
                                        "aria-describedby": count.map(|_| format!("{icon}-activity-count")),
                                        "aria-pressed": if active == filter { "true" } else { "false" },
                                        "aria-controls": "student-today-activity-results",
                                        onclick: move |_| activity.set(filter),
                                        span { class: "material-icons-outlined", "aria-hidden": "true", "{icon}" }
                                        span { class: "et-today__activity-label", "{locale.t(label)}" }
                                        if let Some(count) = count {
                                            strong { class: "et-today__activity-count", id: "{icon}-activity-count", "aria-hidden": "true", "{count}" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "et-today__activity-results", id: "student-today-activity-results",
                        if matches!(active, TodayActivity::All | TodayActivity::ToDo) {
                        section { class: "et-today__section", "aria-labelledby": "student-today-more",
                            div { class: "et-today__section-heading",
                                h3 { id: "student-today-more", "{locale.t(\"student.today.more_work\")}" }
                                button { class: "et-today__button", r#type: "button", onclick: move |_| on_navigate.call("assignments".to_string()),
                                    "{locale.t(\"student.today.all_assignments\")}" TodayArrow {}
                                }
                            }
                            if queue.len() > 1 {
                                ul { class: "et-today__list", "data-testid": "student-today-queue",
                                    for item in queue.iter().skip(1).take(if active == TodayActivity::All { 5 } else { queue.len() }) {
                                        TodayRow { key: "{item.id}", item: (**item).clone(), on_open: open }
                                    }
                                }
                            } else {
                                p { class: "et-today__empty", "{locale.t(\"student.today.no_more_work\")}" }
                            }
                        }
                        }
                        if active != TodayActivity::ToDo {
                        div { class: if active == TodayActivity::All { "et-today__followup" } else { "et-today__activity-results" },
                            if matches!(active, TodayActivity::All | TodayActivity::Waiting) {
                            section { class: "et-today__section", "aria-labelledby": "student-today-waiting",
                                h3 { id: "student-today-waiting", "{locale.t(\"student.today.waiting\")}" }
                                if waiting.clone().next().is_some() {
                                    ul { class: "et-today__list",
                                        for item in waiting.take(if active == TodayActivity::All { 3 } else { items.len() }) {
                                            TodayRow { key: "{item.id}", item: item.clone(), on_open: open }
                                        }
                                    }
                                } else {
                                    p { class: "et-today__empty", "{locale.t(\"student.today.no_waiting\")}" }
                                }
                            }
                            }
                            if matches!(active, TodayActivity::All | TodayActivity::Feedback) {
                            section { class: "et-today__section", "aria-labelledby": "student-today-feedback",
                                div { class: "et-today__section-heading",
                                    h3 { id: "student-today-feedback", "{locale.t(\"student.today.feedback\")}" }
                                    button { class: "et-today__button", r#type: "button", onclick: move |_| on_navigate.call("grades".to_string()),
                                        "{locale.t(\"student.today.all_grades\")}" TodayArrow {}
                                    }
                                }
                                if graded.clone().next().is_some() {
                                    ul { class: "et-today__list",
                                        for item in graded.take(if active == TodayActivity::All { 3 } else { items.len() }) {
                                            TodayRow { key: "{item.id}", item: item.clone(), on_open: open }
                                        }
                                    }
                                } else {
                                    p { class: "et-today__empty", "{locale.t(\"student.today.no_feedback\")}" }
                                }
                            }
                        }
                        }
                        }
                        }
                    }
                }
            }
            section { class: "et-today__section", "aria-labelledby": "student-today-classes",
                div { class: "et-today__section-heading",
                    h3 { id: "student-today-classes", "{locale.t(\"dashboard.my_courses\")}" }
                    button { class: "et-today__button", r#type: "button", onclick: move |_| on_navigate.call("classes".to_string()),
                        "{locale.t(\"student.today.all_classes\")}" TodayArrow {}
                    }
                }
                match classes.read().as_ref() {
                    None => rsx! { p { class: "et-today__empty", role: "status", "{locale.t(\"student.dashboard.loading_classes\")}" } },
                    Some(Err(_)) => rsx! { p { class: "et-today__empty", role: "alert", "{locale.t(\"student.dashboard.classes_load_error\")}" } },
                    Some(Ok(items)) if items.is_empty() => rsx! {
                        p { class: "et-today__empty", "{locale.t(\"classes.no_classes\")}" }
                    },
                    Some(Ok(items)) => rsx! {
                        ul { class: "et-today__list",
                            for class in items.iter().take(4) {
                                li { key: "{class.id}", class: "et-today__row",
                                    div { class: "et-today__row-copy", dir: "auto",
                                        h4 { "{class.name}" }
                                        p { "{class.subject_name} · {class.teacher_name}" }
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
        match modal() {
                Some(TodayModal::Details(id, state)) => rsx! {
                    AssignmentDetailModal {
                        assignment_id: id,
                        presentation_state: state,
                        on_close: close,
                        on_work: move |id| modal.set(Some(TodayModal::Work(id))),
                    }
                },
                Some(TodayModal::Work(id)) => rsx! {
                    AssignmentWorkModal { assignment_id: id, on_close: close, on_saved: close }
                },
            None => rsx! {},
        }
    }
}

#[component]
fn TodayRow(
    item: StudentAssignmentInfo,
    on_open: EventHandler<(String, StudentAssignmentPresentationState)>,
) -> Element {
    use StudentAssignmentPresentationState::*;
    let locale = use_locale();
    let state = item.presentation_state;
    let (icon, variant, action) = match state {
        Pending => ("assignment", "pending", "student.today.open_assignment"),
        Overdue => ("schedule", "overdue", "student.today.open_assignment"),
        Submitted => ("task_alt", "submitted", "student.today.open_receipt"),
        Graded => ("rate_review", "graded", "student.today.open_feedback"),
    };
    let status = assignment_status_label(state.display_name(), locale.current());
    let id = item.id.clone();
    let due_date = format_product_date_text(&item.due_date, locale.current());
    rsx! {
        li { class: "et-today__row",
            span { class: "material-icons-outlined et-today__icon et-today__icon--{variant}", "aria-hidden": "true", "{icon}" }
            div { class: "et-today__row-copy",
                h4 { dir: "auto", "{item.title}" }
                p { dir: "auto", "{item.class_name}" }
                p { class: "et-today__status",
                    "{status}"
                    if matches!(state, Pending | Overdue) { " · {due_date}" }
                }
            }
            button {
                class: "et-today__button",
                id: "student-today-open-{item.id}",
                r#type: "button",
                "aria-label": format!("{}: {}", locale.t(action), item.title),
                onclick: move |_| on_open.call((id.clone(), state)),
                "{locale.t(action)}"
                TodayArrow {}
            }
        }
    }
}

#[component]
fn TodayArrow() -> Element {
    rsx! { span { class: "material-icons-outlined et-today__arrow", "aria-hidden": "true", "arrow_forward" } }
}

// The endpoint returns ascending deadlines. Put the nearest missed deadline
// first, then the nearest upcoming one. Only the existing server-backed detail
// view determines whether this student can submit; these cards never promise it.
fn attention_queue(items: &[StudentAssignmentInfo]) -> Vec<&StudentAssignmentInfo> {
    use StudentAssignmentPresentationState::*;
    items
        .iter()
        .rev()
        .filter(|item| item.presentation_state == Overdue)
        .chain(
            items
                .iter()
                .filter(|item| item.presentation_state == Pending),
        )
        .collect()
}

fn restore_today_focus(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        if let Some(element) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| {
                document
                    .get_element_by_id(id)
                    .or_else(|| document.get_element_by_id("student-today-title"))
            })
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

#[cfg(test)]
mod tests {
    use super::*;
    use StudentAssignmentPresentationState::*;

    fn assignment(
        id: &str,
        presentation_state: StudentAssignmentPresentationState,
    ) -> StudentAssignmentInfo {
        StudentAssignmentInfo {
            id: id.into(),
            title: id.into(),
            class_name: "Class".into(),
            due_date: String::new(),
            presentation_state,
            grade: None,
            points: None,
        }
    }

    #[test]
    fn queue_prioritizes_nearest_missed_then_upcoming_and_excludes_finished() {
        let items = [
            assignment("old", Overdue),
            assignment("graded", Graded),
            assignment("late", Overdue),
            assignment("soon", Pending),
            assignment("submitted", Submitted),
            assignment("later", Pending),
        ];
        let queue = attention_queue(&items)
            .into_iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(queue, ["late", "old", "soon", "later"]);
    }

    #[test]
    fn overdue_only_has_a_next_step_and_completed_only_has_none() {
        assert_eq!(
            attention_queue(&[assignment("late", Overdue)])[0].id,
            "late"
        );
        assert!(
            attention_queue(&[assignment("sent", Submitted), assignment("graded", Graded)])
                .is_empty()
        );
        assert!(attention_queue(&[]).is_empty());
    }
}
