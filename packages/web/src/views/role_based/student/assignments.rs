//! Student assignments with truthful optional values and retry-safe submission UI.

use crate::i18n::{
    assignment_status_label, format_product_date, format_product_date_text,
    format_product_datetime_text, student_translation, use_locale, Locale,
};
use crate::views::role_based::components::DashboardSection;
use crate::views::role_based::shared::common::Modal;
use crate::views::role_based::shared::submission_files::{SubmissionFiles, SubmittedOriginals};
use api::server_functions::assignment_functions::{
    get_personalized_assignment, PersonalizedAssignmentResponse,
};
use api::server_functions::dashboard_functions::{
    get_student_assignments, StudentAssignmentInfo, StudentAssignmentPresentationState,
};
use api::server_functions::submission_functions::{
    finalize_student_submission, get_student_submission_eligibility, get_submission_for_assignment,
    StudentSubmission, StudentSubmissionEligibility, SubmissionResponse,
};
use dioxus::prelude::*;

#[component]
pub fn AssignmentsSection() -> Element {
    let locale = use_locale();
    rsx! {
        DashboardSection {
            title: locale.t("assignments.title"),
            description: Some(locale.t("assignments.description")),
            children: rsx! { StudentAssignments {} }
        }
    }
}

#[derive(Clone, PartialEq)]
enum AssignmentModal {
    None,
    Details(String, StudentAssignmentPresentationState),
    Work(String),
}

#[component]
pub fn StudentAssignments() -> Element {
    let locale = use_locale();
    let mut filter = use_signal(|| "all".to_string());
    let mut modal = use_signal(|| AssignmentModal::None);
    let mut return_assignment_focus = use_signal(|| None::<String>);
    let mut refreshing = use_signal(|| true);
    let mut last_checked = use_signal(|| None::<String>);
    let mut resource = use_resource(move || async move {
        let result = get_student_assignments().await;
        if result.is_ok() {
            last_checked.set(Some(chrono::Utc::now().to_rfc3339()));
        }
        refreshing.set(false);
        result
    });
    let refresh = Callback::new(move |_: ()| {
        if !refreshing() && modal() == AssignmentModal::None {
            refreshing.set(true);
            resource.restart();
        }
    });
    use_assignment_focus_refresh(refresh);
    let poll_active = use_memo(move || {
        !refreshing()
            && modal() == AssignmentModal::None
            && matches!(resource.read().as_ref(), Some(Ok(items)) if items.iter().any(|item| item.presentation_state == StudentAssignmentPresentationState::Submitted))
    });
    let poll_failed = use_memo(move || {
        !refreshing()
            && modal() == AssignmentModal::None
            && matches!(resource.read().as_ref(), Some(Err(_)))
    });
    use_assignment_status_poll(poll_active, poll_failed, refresh);

    use_effect(move || {
        if modal() == AssignmentModal::None && resource.read().is_some() {
            if let Some(id) = return_assignment_focus() {
                #[cfg(target_arch = "wasm32")]
                {
                    use wasm_bindgen::JsCast;
                    if let Some(element) = web_sys::window()
                        .and_then(|window| window.document())
                        .and_then(|document| {
                            document.get_element_by_id(&id).or_else(|| {
                                document.get_element_by_id(&format!(
                                    "student-assignment-filter-{}",
                                    filter()
                                ))
                            })
                        })
                        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
                    {
                        let _ = element.focus();
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                let _ = id;
                return_assignment_focus.set(None);
            }
        }
    });

    rsx! {
        div { class: "et-student-assignments space-y-6",
            div { class: "et-assignment-filters flex flex-wrap gap-2", role: "group", "aria-label": locale.t("assignments.title"),
                AssignmentFilter { value: "all", label: locale.t("student.assignments.filter_all"), filter }
                AssignmentFilter { value: "pending", label: locale.t("student.assignments.filter_pending"), filter }
                AssignmentFilter { value: "overdue", label: locale.t("student.assignments.filter_overdue"), filter }
                AssignmentFilter { value: "submitted", label: locale.t("student.assignments.filter_submitted"), filter }
                AssignmentFilter { value: "graded", label: locale.t("student.assignments.filter_graded"), filter }
            }

            div { class: "flex flex-wrap items-center gap-2",
                button { class: "et-ui-button et-ui-button--lg et-ui-button--secondary", disabled: refreshing(), onclick: move |_| refresh.call(()), "{locale.t(\"common.refresh\")}" }
                if refreshing() && resource.read().is_none() {
                    p { role: "status", "{locale.t(\"student.assignments.details_loading\")}" }
                }
                if let Some(checked_at) = last_checked() {
                    LastAssignmentCheck { checked_at }
                }
            }
            match resource.read().as_ref() {
                None => rsx! { AssignmentSkeletonList {} },
                Some(Err(_)) => rsx! {
                    div { class: "et-state-panel et-state-panel--error",
                        p { role: "alert", "{locale.t(\"student.assignments.load_error\")}" }
                        button {
                            class: "et-inline-action mt-3",
                            onclick: move |_| refresh.call(()),
                            "{locale.t(\"student.assignments.try_again\")}"
                        }
                    }
                },
                Some(Ok(items)) => {
                    let selected_filter = filter();
                    let visible = items
                        .iter()
                        .filter(|item| assignment_matches_filter(item.presentation_state, &selected_filter))
                        .cloned()
                        .collect::<Vec<_>>();

                    if items.is_empty() {
                        rsx! {
                            div { class: "et-state-panel",
                                h3 { class: "font-semibold text-gray-900 dark:text-white", "{locale.t(\"student.assignments.empty_title\")}" }
                                p { class: "mt-1", "{locale.t(\"student.assignments.empty_description\")}" }
                            }
                        }
                    } else if visible.is_empty() {
                        rsx! {
                            div { class: "et-state-panel",
                                p { "{locale.t(\"student.assignments.no_filter_matches\")}" }
                                button {
                                    class: "et-inline-action mt-3",
                                    onclick: move |_| filter.set("all".to_string()),
                                    "{locale.t(\"student.assignments.clear_filter\")}"
                                }
                            }
                        }
                    } else {
                        rsx! {
                            div { class: "space-y-4",
                                for assignment in visible {
                                    StudentAssignmentCard {
                                        key: "{assignment.id}",
                                        assignment,
                                        on_open: move |(id, state)| {
                                            return_assignment_focus.set(Some(format!("student-assignment-action-{id}")));
                                            modal.set(AssignmentModal::Details(id, state));
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }

            match modal() {
                AssignmentModal::Details(id, presentation_state) => rsx! {
                    AssignmentDetailModal {
                        assignment_id: id,
                        presentation_state,
                        on_close: move |_| {
                            modal.set(AssignmentModal::None);
                            refresh.call(());
                        },
                        on_work: move |id| modal.set(AssignmentModal::Work(id)),
                    }
                },
                AssignmentModal::Work(id) => rsx! {
                    AssignmentWorkModal {
                        assignment_id: id,
                        on_close: move |_| {
                            modal.set(AssignmentModal::None);
                            refresh.call(());
                        },
                        on_saved: move |_| {
                            modal.set(AssignmentModal::None);
                            refresh.call(());
                        }
                    }
                },
                AssignmentModal::None => rsx! {},
            }
        }
    }
}

/// Refresh only the currently mounted read-only view, never an open editor.
pub(super) fn use_assignment_focus_refresh(refresh: Callback<()>) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{closure::Closure, JsCast};
        let listener = use_hook(move || {
            let window = web_sys::window()?;
            let document = window.document()?;
            let callback = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
                if web_sys::window()
                    .and_then(|window| window.document())
                    .is_some_and(|document| !document.hidden())
                {
                    refresh.call(());
                }
            });
            window
                .add_event_listener_with_callback("focus", callback.as_ref().unchecked_ref())
                .ok()?;
            if document
                .add_event_listener_with_callback(
                    "visibilitychange",
                    callback.as_ref().unchecked_ref(),
                )
                .is_err()
            {
                let _ = window.remove_event_listener_with_callback(
                    "focus",
                    callback.as_ref().unchecked_ref(),
                );
                return None;
            }
            Some(std::rc::Rc::new((window, document, callback)))
        });
        use_drop(move || {
            if let Some(listener) = listener {
                let (window, document, callback) = listener.as_ref();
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
    #[cfg(not(target_arch = "wasm32"))]
    let _ = refresh;
}

/// A mounted active view gets at most twelve automatic checks.
/// Focus and explicit refresh remain available after that budget is used.
pub(super) fn use_assignment_status_poll(
    active: Memo<bool>,
    failed: Memo<bool>,
    refresh: Callback<()>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        use gloo_timers::callback::Timeout;
        use std::{
            cell::{Cell, RefCell},
            rc::Rc,
        };
        let timer = use_hook(|| Rc::new(RefCell::new(None::<Timeout>)));
        let remaining = use_hook(|| Rc::new(Cell::new(12_u8)));
        let was_active = use_hook(|| Rc::new(Cell::new(false)));
        let failures = use_hook(|| Rc::new(Cell::new(0_u8)));
        let effect_timer = timer.clone();
        use_effect(move || {
            effect_timer.borrow_mut().take();
            let is_active = active();
            let read_failed = failed();
            if is_active {
                was_active.set(true);
                failures.set(0);
            }
            let delay = if is_active {
                Some(5_000)
            } else if read_failed && was_active.get() && failures.get() < 2 {
                Some(10_000 * (u32::from(failures.get()) + 1))
            } else {
                None
            };
            if let Some(delay) = delay.filter(|_| remaining.get() > 0) {
                let remaining = remaining.clone();
                let failures = failures.clone();
                let next = Timeout::new(delay, move || {
                    if (active() || failed())
                        && web_sys::window()
                            .and_then(|window| window.document())
                            .is_some_and(|document| !document.hidden())
                    {
                        remaining.set(remaining.get() - 1);
                        if read_failed {
                            failures.set(failures.get() + 1);
                        }
                        refresh.call(());
                    }
                });
                *effect_timer.borrow_mut() = Some(next);
            }
        });
        use_drop(move || {
            timer.borrow_mut().take();
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (active, failed, refresh);
}

#[component]
fn LastAssignmentCheck(checked_at: String) -> Element {
    let locale = use_locale();
    rsx! {
        p { class: "text-sm", "data-testid": "assignment-last-checked",
            "{locale.t(\"student.assignments.last_checked\")}: "
            bdi { "data-checked-at": "{checked_at}", {format_product_datetime_text(&checked_at, locale.current())} }
        }
    }
}

fn assignment_matches_filter(state: StudentAssignmentPresentationState, filter: &str) -> bool {
    match filter {
        "all" => true,
        "pending" => state == StudentAssignmentPresentationState::Pending,
        "overdue" => state == StudentAssignmentPresentationState::Overdue,
        "submitted" => state == StudentAssignmentPresentationState::Submitted,
        "graded" => state == StudentAssignmentPresentationState::Graded,
        _ => false,
    }
}

fn assignment_action_label(state: StudentAssignmentPresentationState, locale: Locale) -> String {
    let key = match state {
        StudentAssignmentPresentationState::Pending => "student.assignments.action_start",
        StudentAssignmentPresentationState::Overdue => "student.assignments.action_late",
        StudentAssignmentPresentationState::Submitted => "student.assignments.action_submission",
        StudentAssignmentPresentationState::Graded => "student.assignments.action_feedback",
    };
    student_translation(key, locale).unwrap_or(key).to_string()
}

#[component]
fn AssignmentFilter(value: &'static str, label: String, filter: Signal<String>) -> Element {
    let active = filter() == value;
    rsx! {
        button {
            id: "student-assignment-filter-{value}",
            class: if active {
                "et-ui-button et-ui-button--md et-ui-button--primary"
            } else {
                "rounded-lg border border-gray-200 bg-white px-4 py-2 text-sm font-medium text-gray-600 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-300"
            },
            r#type: "button",
            "aria-pressed": if active { "true" } else { "false" },
            onclick: move |_| filter.set(value.to_string()),
            "{label}"
        }
    }
}

/// Milestones describe confirmed outcomes, not elapsed processing time.
fn completed_assignment_milestones(state: StudentAssignmentPresentationState) -> usize {
    match state {
        StudentAssignmentPresentationState::Pending
        | StudentAssignmentPresentationState::Overdue => 0,
        StudentAssignmentPresentationState::Submitted => 1,
        StudentAssignmentPresentationState::Graded => 3,
    }
}

#[component]
fn AssignmentMilestones(state: StudentAssignmentPresentationState) -> Element {
    let locale = use_locale();
    let completed = completed_assignment_milestones(state);
    let milestones = [
        "student.assignments.milestone_sent",
        "student.assignments.milestone_review",
        "student.assignments.milestone_feedback",
    ];
    rsx! {
        ol { class: "et-assignment-milestones", "aria-label": locale.t("student.assignments.milestone_title"), "aria-live": "polite",
            "data-testid": "assignment-milestones",
            for (index, key) in milestones.into_iter().enumerate() {
                li {
                    key: "{key}",
                    class: if index < completed { "et-assignment-milestone et-assignment-milestone--complete" } else if index == completed { "et-assignment-milestone et-assignment-milestone--current" } else { "et-assignment-milestone" },
                    "aria-current": if index == completed { "step" } else { "false" },
                    span { class: "et-assignment-milestone__marker", "aria-hidden": "true",
                        if index < completed { "✓" } else { "{index + 1}" }
                    }
                    div { class: "min-w-0",
                        p { class: "font-medium", "{locale.t(key)}" }
                        p { class: "et-assignment-milestone__status",
                            if index < completed { "{locale.t(\"student.assignments.milestone_complete\")}" }
                            else if index == completed && completed == 1 { "{locale.t(\"student.assignments.milestone_waiting\")}" }
                            else if index == completed { "{locale.t(\"student.assignments.milestone_not_sent\")}" }
                            else { "{locale.t(\"student.assignments.milestone_upcoming\")}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn StudentAssignmentCard(
    assignment: StudentAssignmentInfo,
    on_open: EventHandler<(String, StudentAssignmentPresentationState)>,
) -> Element {
    let locale = use_locale();
    let id = assignment.id.clone();
    let presentation_state = assignment.presentation_state;
    let points = assignment
        .points
        .as_deref()
        .map(|value| format!("{value} {}", locale.t("student.assignments.points_label")))
        .unwrap_or_else(|| locale.t("student.assignments.points_unspecified"));
    let due_date = format_product_date_text(&assignment.due_date, locale.current());
    let status = assignment_status_label(
        assignment.presentation_state.display_name(),
        locale.current(),
    );
    let action = assignment_action_label(assignment.presentation_state, locale.current());

    rsx! {
        article { class: "et-ui-card et-student-assignment-card p-5",
            div { class: "flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between",
                div {
                    h3 { class: "font-semibold text-gray-900 dark:text-white", "{assignment.title}" }
                    p { class: "mt-1 text-sm text-gray-500 dark:text-gray-400", "{assignment.class_name}" }
                }
                span { class: "rounded-full bg-gray-100 px-2 py-1 text-xs text-gray-700 dark:bg-gray-800 dark:text-gray-300", "{status}" }
            }
            div { class: "mt-4 flex flex-wrap gap-4 text-sm text-gray-500 dark:text-gray-400",
                span { "{locale.t(\"student.assignments.due_label\")}: {due_date}" }
                span { "{points}" }
                if let Some(grade) = assignment.grade.as_ref() {
                    span { class: "font-medium text-green-700 dark:text-green-300", "{locale.t(\"student.assignments.grade_label\")}: {grade}" }
                }
            }
            AssignmentMilestones { state: presentation_state }
            button {
                id: "student-assignment-action-{id}",
                class: "mt-4 et-ui-button et-ui-button--md et-ui-button--primary",
                onclick: move |_| on_open.call((id.clone(), presentation_state)),
                "{action}"
            }
        }
    }
}

#[component]
fn AssignmentSkeletonList() -> Element {
    rsx! {
        div { class: "space-y-4",
            for _ in 0..4 {
                div { class: "et-ui-card animate-pulse p-5",
                    div { class: "h-5 w-2/3 rounded bg-gray-200 dark:bg-gray-700" }
                    div { class: "mt-3 h-4 w-1/2 rounded bg-gray-200 dark:bg-gray-700" }
                }
            }
        }
    }
}

#[component]
pub(super) fn AssignmentDetailModal(
    assignment_id: String,
    presentation_state: StudentAssignmentPresentationState,
    on_close: EventHandler,
    on_work: EventHandler<String>,
) -> Element {
    let locale = use_locale();
    let id_for_fetch = assignment_id.clone();
    let id_for_work = assignment_id.clone();
    let mut refreshing = use_signal(|| true);
    let mut last_checked = use_signal(|| None::<String>);
    let mut details = use_resource(move || {
        let id = id_for_fetch.clone();
        async move {
            let result = match get_personalized_assignment(id.clone()).await {
                Ok(Some(item)) => {
                    let eligibility = get_student_submission_eligibility(id.clone()).await.ok();
                    let submission = get_submission_for_assignment(id).await.ok();
                    if eligibility.is_some() && submission.is_some() {
                        last_checked.set(Some(chrono::Utc::now().to_rfc3339()));
                    }
                    Ok(Some((item, eligibility, submission)))
                }
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            refreshing.set(false);
            result
        }
    });
    let refresh = Callback::new(move |_: ()| {
        if !refreshing() {
            refreshing.set(true);
            details.restart();
        }
    });
    use_assignment_focus_refresh(refresh);
    let poll_active = use_memo(move || {
        !refreshing()
            && matches!(details.read().as_ref(), Some(Ok(Some((item, Some(_), Some(submission))))) if item.delivery_state == "preparing" || submission.as_ref().is_some_and(|saved| saved.grade.is_none()))
    });
    let poll_failed = use_memo(move || {
        !refreshing()
            && matches!(
                details.read().as_ref(),
                Some(Err(_)) | Some(Ok(Some((_, None, _)))) | Some(Ok(Some((_, _, None))))
            )
    });
    use_assignment_status_poll(poll_active, poll_failed, refresh);

    rsx! {
        Modal {
            title: locale.t("student.assignments.details_title"),
            open: true,
            on_close: move |_| on_close.call(()),
            children: rsx! {
                div { class: "flex flex-wrap items-center gap-2",
                    button { class: "et-ui-button et-ui-button--lg et-ui-button--secondary", disabled: refreshing(), onclick: move |_| refresh.call(()), "data-testid": "refresh-assignment-details", "{locale.t(\"common.refresh\")}" }
                    if let Some(checked_at) = last_checked() {
                        LastAssignmentCheck { checked_at }
                    }
                }
                match details.read().as_ref() {
                    None => rsx! { p { class: "py-8 text-center text-gray-500", "{locale.t(\"student.assignments.details_loading\")}" } },
                    Some(Err(_)) => rsx! { p { role: "alert", class: "py-8 text-center text-red-600", "{locale.t(\"student.assignments.details_load_error\")}" } },
                    Some(Ok(None)) => rsx! { p { class: "py-8 text-center text-gray-500", "{locale.t(\"student.assignments.details_unavailable\")}" } },
                    Some(Ok(Some((item, eligibility, submission)))) => rsx! {
                        AssignmentDetails {
                            item: item.clone(),
                            presentation_state,
                            eligibility: eligibility.clone(),
                            submission: submission.clone(),
                            on_work: move |_| on_work.call(id_for_work.clone()),
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn AssignmentDetails(
    item: PersonalizedAssignmentResponse,
    presentation_state: StudentAssignmentPresentationState,
    eligibility: Option<StudentSubmissionEligibility>,
    submission: Option<Option<StudentSubmission>>,
    on_work: EventHandler,
) -> Element {
    let locale = use_locale();
    let latest_is_graded = matches!(
        submission.as_ref(),
        Some(Some(saved)) if saved.grade.is_some()
    );
    let current_state = if latest_is_graded {
        StudentAssignmentPresentationState::Graded
    } else if matches!(submission.as_ref(), Some(Some(_))) {
        StudentAssignmentPresentationState::Submitted
    } else if matches!(submission.as_ref(), Some(None)) {
        if item.due_at < chrono::Utc::now() {
            StudentAssignmentPresentationState::Overdue
        } else {
            StudentAssignmentPresentationState::Pending
        }
    } else {
        presentation_state
    };
    let submission_confirmed = match (&eligibility, &submission) {
        (Some(state), Some(saved)) => {
            state.accepted_revision == saved.as_ref().map(|receipt| receipt.revision)
        }
        _ => false,
    };
    let status = assignment_status_label(current_state.display_name(), locale.current());
    let due_date = format_product_date(item.due_at, locale.current());

    let content_ready = matches!(
        item.delivery_state.as_str(),
        "ready" | "fallback_original" | "source"
    );

    rsx! {
        div { class: "et-student-assignment-details space-y-5",
            if item.delivery_state == "preparing" {
                div { class: "et-assignment-notice et-assignment-notice--info rounded-lg p-5", role: "status",
                    h3 { class: "font-semibold", "{locale.t(\"student.assignments.personalization_preparing_title\")}" }
                    p { class: "mt-2 text-sm", "{locale.t(\"student.assignments.personalization_preparing_body\")}" }
                }
            } else if item.delivery_state == "unavailable" {
                div { class: "et-assignment-notice et-assignment-notice--warning rounded-lg p-5", role: "status",
                    h3 { class: "font-semibold", "{locale.t(\"student.assignments.personalization_unavailable_title\")}" }
                    p { class: "mt-2 text-sm", "{locale.t(\"student.assignments.personalization_unavailable_body\")}" }
                }
            } else {
                if item.delivery_state == "fallback_original" {
                    div { class: "et-assignment-notice et-assignment-notice--warning rounded-lg p-4 text-sm", role: "status",
                        p { class: "font-semibold", "{locale.t(\"student.assignments.personalization_fallback_title\")}" }
                        p { class: "mt-1", "{locale.t(\"student.assignments.personalization_fallback_body\")}" }
                    }
                } else if item.delivery_state == "ready" {
                    p { class: "et-assignment-notice et-assignment-notice--success inline-flex rounded-full px-2.5 py-1 text-xs font-semibold",
                        "{locale.t(\"student.assignments.personalized_ready\")}"
                    }
                }

                div {
                    h3 { class: "text-xl font-bold", "{item.title}" }
                    p { class: "et-assignment-detail-muted mt-1 text-sm", "{locale.t(\"student.assignments.status_label\")}: {status}" }
                }
                div { class: "et-assignment-detail-body max-h-72 overflow-y-auto whitespace-pre-wrap rounded-lg p-4 text-sm", "{item.body}" }
            }

            p { class: "et-assignment-detail-muted text-sm", "{locale.t(\"student.assignments.due_label\")}: {due_date}" }
            if item.due_at < chrono::Utc::now() {
                p { class: "text-sm font-medium", "{locale.t(\"student.assignments.due_passed\")}" }
            }
            if content_ready {
                if submission.is_some() {
                    AssignmentMilestones { state: current_state }
                } else {
                    p { role: "alert", "{locale.t(\"student.assignments.receipt_load_error\")}" }
                }
                if let Some(Some(saved)) = submission.as_ref() {
                    section { class: "space-y-2 rounded-lg border border-gray-200 p-4 dark:border-gray-700",
                        "data-testid": "accepted-submission-receipt",
                        h4 { class: "font-medium", "{locale.t(\"student.assignments.accepted_work\")}" }
                        p { class: "text-sm", "{locale.t(\"student.assignments.receipt_read_only\")}" }
                        if let Some(state) = eligibility.as_ref() {
                            p { class: "text-sm", "{locale.t(\"student.assignments.attempt_number\")}: {saved.attempt_number} / {state.max_attempts}" }
                        } else {
                            p { class: "text-sm", "{locale.t(\"student.assignments.attempt_number\")}: {saved.attempt_number}" }
                        }
                        if let Some(accepted_at) = saved.submitted_at.as_deref() {
                            p { class: "text-sm", "{locale.t(\"student.assignments.accepted_at\")}: {format_product_datetime_text(accepted_at, locale.current())}" }
                        }
                        p { class: "text-sm", "{locale.t(\"student.assignments.accepted_file_count\")}: {saved.accepted_file_count}" }
                        p { class: "whitespace-pre-wrap break-words text-sm", "{saved.content}" }
                        if let Ok(id) = uuid::Uuid::parse_str(&item.id) { SubmittedOriginals {key:"{saved.revision}",assignment_id:id} }
                    }
                }
                if current_state == StudentAssignmentPresentationState::Graded {
                    match submission.as_ref() {
                        Some(Some(saved)) => rsx! {
                            div { class: "et-assignment-notice et-assignment-notice--success rounded-lg p-4 text-sm",
                                if let Some(grade) = saved.grade.as_ref() {
                                    p { class: "font-semibold", "{locale.t(\"student.assignments.grade_label\")}: {grade}" }
                                }
                                if let Some(feedback) = saved.feedback.as_ref() {
                                    p { class: "mt-2 whitespace-pre-wrap", "{feedback}" }
                                } else {
                                    p { class: "mt-2", "{locale.t(\"student.assignments.no_written_feedback\")}" }
                                }
                            }
                        },
                        Some(None) | None => rsx! {
                            p { class: "et-assignment-detail-muted text-sm", "{locale.t(\"student.assignments.feedback_unavailable\")}" }
                        },

                    }
                }
                match eligibility.as_ref() {
                    Some(state) => rsx! {
                        div { class: "space-y-2 rounded-lg border border-gray-200 p-4 dark:border-gray-700",
                            p { class: "text-sm", "{locale.t(\"student.assignments.attempts_used\")}: {state.used_attempts} / {state.max_attempts}" }
                            p { class: "text-sm", "{locale.t(\"student.assignments.attempts_remaining\")}: {state.remaining_attempts}" }
                            if !submission_confirmed {
                                p { role: "status", "{locale.t(\"student.assignments.receipt_check_required\")}" }
                            } else if state.can_submit && current_state != StudentAssignmentPresentationState::Graded {
                                button {
                                    class: "min-h-[44px] et-ui-button et-ui-button--md et-ui-button--primary",
                                    onclick: move |_| on_work.call(()),
                                    if state.used_attempts > 0 { "{locale.t(\"student.assignments.start_next_attempt\")}" } else { "{locale.t(\"student.assignments.open_submission\")}" }
                                }
                            } else {
                                p { role: "status", if state.graded || current_state == StudentAssignmentPresentationState::Graded { "{locale.t(\"student.assignments.graded_locked\")}" } else { "{locale.t(\"student.assignments.attempt_limit_reached\")}" } }
                            }
                        }
                    },
                    None => rsx! {
                        p { role: "alert", "{locale.t(\"student.assignments.eligibility_error\")}" }
                    },
                }
            }
        }
    }
}

#[component]
pub(super) fn AssignmentWorkModal(
    assignment_id: String,
    on_close: EventHandler,
    on_saved: EventHandler,
) -> Element {
    let locale = use_locale();
    let id_for_existing = assignment_id.clone();
    let id_for_submit = assignment_id.clone();
    let mut content = use_signal(String::new);
    let mut initialized = use_signal(|| false);
    let mut receipt = use_signal(|| None::<SubmissionResponse>);
    use_effect(move || {
        if receipt().is_some() {
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen::JsCast;
                if let Some(heading) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.get_element_by_id("submission-receipt-heading"))
                    .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    let _ = heading.focus();
                }
            }
        }
    });
    let mut unconfirmed = use_signal(|| false);
    let mut finalizing = use_signal(|| false);
    let id_for_context = assignment_id.clone();
    let assignment_context = use_resource(move || {
        let id = id_for_context.clone();
        async move { get_personalized_assignment(id).await }
    });
    let mut revision = use_signal(|| None::<uuid::Uuid>);
    let mut finalization_intent = use_signal(|| None::<(String, Vec<uuid::Uuid>, uuid::Uuid)>);
    let attachments = use_signal(
        Vec::<api::server_functions::submission_attachment_functions::SubmissionAttachment>::new,
    );
    let files_loaded = use_signal(|| false);
    let unuploaded = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let existing = use_resource(move || {
        let id = id_for_existing.clone();
        async move { get_student_submission_eligibility(id).await }
    });

    if !initialized() {
        if let Some(Ok(state)) = existing.read().as_ref() {
            revision.set(state.accepted_revision);
            initialized.set(true);
        }
    }
    let eligible = matches!(existing.read().as_ref(), Some(Ok(state)) if state.can_submit);

    let empty_work_error = locale.t("student.assignments.enter_work");
    let save_failed_error = locale.t("student.assignments.submit_unconfirmed");
    let invalid_work_error = locale.t("student.assignments.composer_invalid_work");
    let conflict_error = locale.t("student.assignments.submit_conflict");
    let limit_error = locale.t("student.assignments.attempt_limit_reached");
    let graded_error = locale.t("student.assignments.graded_locked");
    let mut write_blocked = use_signal(|| false);
    let disabled_reason = if busy() {
        Some("student.assignments.composer_busy")
    } else if write_blocked() {
        Some("student.assignments.composer_review_latest")
    } else if !initialized() {
        Some("student.assignments.saved_work_loading")
    } else if !eligible {
        Some("student.assignments.composer_ineligible")
    } else if !files_loaded() {
        Some("submission.files.refreshing")
    } else if unuploaded() {
        Some("submission.files.upload_before_submit")
    } else if content().trim().is_empty() && attachments().is_empty() {
        Some("student.assignments.enter_work")
    } else {
        None
    };
    let submit = move |_| {
        if !eligible
            || busy()
            || unuploaded()
            || !files_loaded()
            || !initialized()
            || write_blocked()
        {
            return;
        }
        let text = content().trim().to_string();
        if text.is_empty() && attachments().is_empty() {
            error.set(Some(empty_work_error.clone()));
            return;
        }
        busy.set(true);
        finalizing.set(true);
        error.set(None);
        let id = id_for_submit.clone();
        let save_failed_error = save_failed_error.clone();
        let invalid_work_error = invalid_work_error.clone();
        let conflict_error = conflict_error.clone();
        let limit_error = limit_error.clone();
        let graded_error = graded_error.clone();
        let expected_revision = revision();
        let mut ids: Vec<_> = attachments().iter().map(|a| a.id).collect();
        ids.sort_unstable();
        // A lost response must replay the same request. Changed text or file
        // references are a new intent and never reuse the previous token.
        let token = match finalization_intent() {
            Some((previous_text, previous_ids, token))
                if previous_text == text && previous_ids == ids =>
            {
                token
            }
            _ => {
                let token = uuid::Uuid::new_v4();
                finalization_intent.set(Some((text.clone(), ids.clone(), token)));
                token
            }
        };
        spawn(async move {
            match finalize_student_submission(id, text, token, expected_revision, ids).await {
                Ok(accepted) => {
                    receipt.set(Some(accepted));
                    unconfirmed.set(false);
                    finalizing.set(false);
                    busy.set(false);
                }
                Err(failure) => {
                    let raw = failure.to_string();
                    let message = if raw.contains("Invalid submission content") {
                        // The server rejects invalid content before accepting an attempt.
                        // Let the student correct the answer without losing the draft.
                        unconfirmed.set(false);
                        invalid_work_error
                    } else if raw.contains("submission_conflict") {
                        write_blocked.set(true);
                        conflict_error
                    } else if raw.contains("submission_attempt_limit") {
                        write_blocked.set(true);
                        limit_error
                    } else if raw.contains("already been graded") {
                        write_blocked.set(true);
                        graded_error
                    } else {
                        // The response might be lost after commit. Preserve the
                        // request token and avoid falsely claiming failure.
                        unconfirmed.set(true);
                        save_failed_error
                    };
                    error.set(Some(message));
                    finalizing.set(false);
                    busy.set(false);
                }
            }
        });
    };

    let request_close = EventHandler::new(move |_: ()| {
        if busy() {
            return;
        }
        if receipt().is_some() {
            on_saved.call(());
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if !content().is_empty() || unuploaded() || !attachments().is_empty() || unconfirmed() {
            let accepted = web_sys::window()
                .and_then(|w| {
                    w.confirm_with_message(&locale.t("submission.files.discard"))
                        .ok()
                })
                .unwrap_or(false);
            if !accepted {
                return;
            }
        }
        on_close.call(());
    });
    rsx! {
        crate::ui::Dialog {
            title: locale.t("student.assignments.work_title"),
            open: true,
            busy: busy(),
            close_label: locale.t("common.close"),
            on_close: request_close,
            children: rsx! {
                div { class: "et-submission-composer min-w-0 space-y-5",
                    if let Some(accepted) = receipt() {
                        section { class: "space-y-3 rounded-xl border border-gray-200 p-4 dark:border-gray-700", role: "status", "data-testid": "submission-receipt",
                            h3 { id: "submission-receipt-heading", tabindex: "-1", class: "text-xl font-semibold", "{locale.t(\"student.assignments.composer_sent\")}" }
                            p { "{locale.t(\"student.assignments.composer_received\")}" }
                            p { "{locale.t(\"student.assignments.attempt_number\")}: {accepted.attempt_number}" }
                            if let Some(timestamp) = accepted.submitted_at.as_deref() {
                                p { "{locale.t(\"student.assignments.accepted_at\")}: {format_product_datetime_text(timestamp, locale.current())}" }
                            }
                            p { "{locale.t(\"student.assignments.accepted_file_count\")}: {accepted.accepted_file_count}" }
                            button { class: "et-ui-button et-ui-button--lg et-ui-button--primary", onclick: move |_| on_saved.call(()), "{locale.t(\"common.close\")}" }
                        }
                    } else {
                    if let Some(Ok(Some(item))) = assignment_context.read().as_ref() {
                        h3 { class: "break-words text-xl font-semibold", "{item.title}" }
                        p { class: "text-sm", "{locale.t(\"student.assignments.due_label\")}: {format_product_date(item.due_at, locale.current())}" }
                        if item.due_at < chrono::Utc::now() {
                            p { class: "text-sm font-medium", "{locale.t(\"student.assignments.composer_late\")}" }
                        }
                    }
                    match existing.read().as_ref() {
                        None => rsx! { p { class: "text-sm text-gray-500", "{locale.t(\"student.assignments.saved_work_loading\")}" } },
                        Some(Err(_)) => rsx! { p { class: "text-sm text-amber-700", "{locale.t(\"student.assignments.saved_work_load_error\")}" } },
                        _ => rsx! {},
                    }
                    if let Some(message) = error() {
                        div { class: "rounded-lg bg-red-50 p-3 text-sm text-red-800 dark:bg-red-900/20 dark:text-red-200", role: "alert", "{message}" }
                    }
                    if let Some(Ok(state)) = existing.read().as_ref() {
                        if state.can_submit {
                            p { class: "text-sm font-medium", "{locale.t(\"student.assignments.attempt_number\")}: {state.used_attempts + 1} / {state.max_attempts}" }
                        }
                        p { class: "text-sm", "{locale.t(\"student.assignments.attempts_remaining\")}: {state.remaining_attempts}" }
                        if !state.can_submit {
                            p { role: "status", if state.graded { "{locale.t(\"student.assignments.graded_locked\")}" } else { "{locale.t(\"student.assignments.attempt_limit_reached\")}" } }
                        }
                    }
                    div { class: "space-y-2",
                        h3 { class: "font-semibold", "1. {locale.t(\"student.assignments.composer_answer\")}" }
                        label {
                            r#for: "student-assignment-work",
                            class: "mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300",
                            "{locale.t(\"student.assignments.work_title\")}"
                        }
                        p { class: "text-sm", id: "student-assignment-work-help", "{locale.t(\"student.assignments.composer_optional_answer\")}" }
                        textarea {
                            id: "student-assignment-work",
                            "aria-describedby": "student-assignment-work-help",
                            class: "min-h-64 w-full rounded-lg border border-gray-300 bg-white px-3 py-2.5 dark:border-gray-700 dark:bg-gray-900",
                            value: "{content}",
                            oninput: move |event| {
                                if eligible && !busy() && !write_blocked() && !unconfirmed() {
                                    content.set(event.value());
                                }
                            },
                            readonly: busy() || !eligible || write_blocked() || unconfirmed(),
                        }
                    }
                    if eligible && !write_blocked() && !unconfirmed() {
                        h3 { class: "font-semibold", "2. {locale.t(\"student.assignments.composer_files\")}" }
                        if let Ok(id)=uuid::Uuid::parse_str(&assignment_id) {
                            SubmissionFiles {assignment_id:id,editable:true,attachments,busy,loaded:files_loaded,unuploaded}
                        }
                    }
                    div { class: "et-submission-composer__footer space-y-2",
                        h3 { class: "font-semibold", "3. {locale.t(\"student.assignments.composer_review\")}" }
                        if files_loaded() {
                            p { class: "text-sm", "{locale.t(\"submission.files.verified_count\")}: {attachments().iter().filter(|file| file.status != api::server_functions::submission_attachment_functions::AttachmentStatus::Pending).count()}" }
                        }
                        if let Some(Ok(state)) = existing.read().as_ref() {
                            p { class: "text-sm", "{locale.t(\"student.assignments.attempts_remaining\")}: {state.remaining_attempts}" }
                            if state.can_submit && state.remaining_attempts == 1 {
                                p { class: "text-sm font-medium", "{locale.t(\"student.assignments.composer_last_attempt\")}" }
                            }
                        }
                        if let Some(reason) = disabled_reason {
                            p { role: "status", id: "submission-send-reason", class: "text-sm", "{locale.t(reason)}" }
                        }
                        div { class: "flex flex-wrap justify-end gap-3",
                        button {
                            class: "et-ui-button et-ui-button--lg et-ui-button--secondary",
                            disabled: busy(),
                            onclick: move |_| request_close.call(()),
                            "{locale.t(\"common.cancel\")}"
                        }
                        button {
                            class: "et-ui-button et-ui-button--lg et-ui-button--primary",
                            disabled: disabled_reason.is_some(),
                            "aria-describedby": if disabled_reason.is_some() { "submission-send-reason" } else { "" },
                            onclick: submit,
                            if finalizing() {
                                "{locale.t(\"student.assignments.submitting\")}"
                            } else if unconfirmed() {
                                "{locale.t(\"student.assignments.composer_retry\")}"
                            } else {
                                "{locale.t(\"student.assignments.submit_work\")}"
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
    use super::*;

    #[test]
    fn missing_points_are_not_invented_and_are_localized() {
        let source = include_str!("assignments.rs");
        assert!(source.contains("student.assignments.points_unspecified"));
        assert!(!source.contains("unwrap_or_else(|| \"100\""));
    }

    #[test]
    fn filters_use_the_canonical_presentation_state() {
        assert!(assignment_matches_filter(
            StudentAssignmentPresentationState::Pending,
            "pending"
        ));
        assert!(assignment_matches_filter(
            StudentAssignmentPresentationState::Overdue,
            "overdue"
        ));
        assert!(!assignment_matches_filter(
            StudentAssignmentPresentationState::Overdue,
            "pending"
        ));
        assert!(assignment_matches_filter(
            StudentAssignmentPresentationState::Submitted,
            "submitted"
        ));
        assert!(assignment_matches_filter(
            StudentAssignmentPresentationState::Graded,
            "graded"
        ));
    }

    #[test]
    fn milestones_only_advance_on_confirmed_submission_or_grade() {
        use StudentAssignmentPresentationState::*;
        assert_eq!(completed_assignment_milestones(Pending), 0);
        assert_eq!(completed_assignment_milestones(Overdue), 0);
        assert_eq!(completed_assignment_milestones(Submitted), 1);
        assert_eq!(completed_assignment_milestones(Graded), 3);
    }

    #[test]
    fn overdue_work_uses_localized_late_submission_action() {
        assert_eq!(
            assignment_action_label(StudentAssignmentPresentationState::Overdue, Locale::En),
            "Submit late"
        );
        assert_eq!(
            assignment_action_label(StudentAssignmentPresentationState::Overdue, Locale::Fa),
            "ارسال با تأخیر"
        );
    }

    #[test]
    fn graded_detail_uses_submission_feedback_instead_of_persistence_status() {
        let source = include_str!("assignments.rs");
        let implementation = source
            .split("#[cfg(test)]")
            .next()
            .expect("assignment implementation before tests");
        assert!(implementation.contains("get_submission_for_assignment"));
        assert!(!implementation.contains("Status: {item.status}"));
        assert!(!implementation.contains("{e}"));
    }

    #[test]
    fn assignment_filters_and_submission_editor_expose_accessibility_semantics() {
        let source = include_str!("assignments.rs");
        let implementation = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(implementation.contains("\"aria-pressed\""));
        assert!(implementation.contains("r#for: \"student-assignment-work\""));
        assert!(implementation.contains("id: \"student-assignment-work\""));
        assert!(!implementation
            .contains("\"aria-label\": \"{locale.t(\\\"student.assignments.work_title\\\")}\""));
    }
}
