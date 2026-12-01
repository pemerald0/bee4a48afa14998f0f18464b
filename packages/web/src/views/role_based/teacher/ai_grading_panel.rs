//! Explicit teacher-authored rubric and review of immutable AI suggestions.
//! Never uses the model output as an official grade without a Teacher decision.
use crate::i18n::{format_product_datetime_text, use_locale};
use api::ai_grading_contract::{validate_authoritative_rubric, ExpectedCriterion};
use api::server_functions::ai_grading_decision_functions::{
    review_teacher_ai_grading_suggestion, AiGradingDecision,
};
use api::server_functions::ai_grading_rubric_functions::{
    approve_teacher_grading_rubric, get_teacher_grading_rubric, revoke_teacher_grading_rubric,
};
use api::server_functions::ai_grading_suggestion_functions::{
    generate_teacher_grading_suggestion_for_review, get_current_teacher_grading_suggestion,
};
use dioxus::prelude::*;
use uuid::Uuid;

#[derive(Clone, PartialEq)]
struct RubricRow {
    key: u32,
    label: String,
    points: String,
}

fn parse_points(points: &str) -> Option<f64> {
    let normalized: String = points
        .trim()
        .chars()
        .map(|digit| match digit {
            '۰' | '٠' => '0',
            '۱' | '١' => '1',
            '۲' | '٢' => '2',
            '۳' | '٣' => '3',
            '۴' | '٤' => '4',
            '۵' | '٥' => '5',
            '۶' | '٦' => '6',
            '۷' | '٧' => '7',
            '۸' | '٨' => '8',
            '۹' | '٩' => '9',
            '٫' => '.',
            other => other,
        })
        .collect();
    normalized
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// The existing server validator remains authoritative; form rows only normalize
/// teacher input and never synthesize a criterion or approve a sample.
fn parse_teacher_criteria(rows: &[RubricRow], grade_scale: i16) -> Option<Vec<ExpectedCriterion>> {
    let entries = rows
        .iter()
        .map(|row| {
            Some(ExpectedCriterion {
                criterion_id: row.label.trim().to_string(),
                possible_points: parse_points(&row.points)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    validate_authoritative_rubric(&entries, grade_scale).ok()?;
    Some(entries)
}

/// Explain individual field errors without replacing the canonical validator.
/// A synthetic single-criterion check uses the authoritative identifier rules;
/// the actual approval still validates every criterion and the complete total.
fn rubric_row_errors(
    row: &RubricRow,
    rows: &[RubricRow],
    grade_scale: i16,
) -> (Option<&'static str>, Option<&'static str>) {
    let label = row.label.trim();
    let name_error = if label.is_empty() {
        Some("ai_grading.name_required")
    } else if validate_authoritative_rubric(
        &[ExpectedCriterion {
            criterion_id: label.to_string(),
            possible_points: f64::from(grade_scale),
        }],
        grade_scale,
    )
    .is_err()
    {
        Some("ai_grading.name_invalid")
    } else if rows
        .iter()
        .any(|other| other.key != row.key && other.label.trim() == label)
    {
        Some("ai_grading.name_duplicate")
    } else {
        None
    };
    let points_error = if parse_points(&row.points)
        .is_some_and(|value| value > 0.0 && value <= f64::from(grade_scale))
    {
        None
    } else {
        Some("ai_grading.points_invalid")
    };
    (name_error, points_error)
}

/// Model confidence is a fraction in [0, 1], not a percentage.
/// Treat this as model-reported confidence, never as a calibrated probability.
fn format_model_confidence(value: f64) -> String {
    format!("{:.0}%", value * 100.0)
}

#[component]
pub(super) fn AiGradingPanel(
    submission_id: Uuid,
    expected_revision: Uuid,
    custom_assignment_id: Uuid,
    grade_scale: i16,
    on_graded: EventHandler,
    mut busy: Signal<bool>,
) -> Element {
    let locale = use_locale();
    let mut rows = use_signal(|| {
        vec![RubricRow {
            key: 0,
            label: String::new(),
            points: String::new(),
        }]
    });
    let mut next_key = use_signal(|| 1_u32);
    let mut show_rubric_errors = use_signal(|| false);
    let draft_rows = rows();
    let allocated: f64 = draft_rows
        .iter()
        .filter_map(|row| parse_points(&row.points))
        .sum();
    let row_states: Vec<_> = draft_rows
        .iter()
        .map(|row| {
            let (name_error, points_error) = if show_rubric_errors() {
                rubric_row_errors(row, &draft_rows, grade_scale)
            } else {
                (None, None)
            };
            (row.clone(), name_error, points_error)
        })
        .collect();
    let total_error =
        show_rubric_errors() && (allocated - f64::from(grade_scale)).abs() > 0.000001;
    let mut confirm_publish = use_signal(|| None::<Uuid>);
    let mut notice = use_signal(|| None::<String>);
    let mut refreshing = use_signal(|| true);
    let mut generation_blocked = use_signal(|| false);
    let mut last_checked = use_signal(|| None::<String>);
    // Explicitly restart the resource once after each completed mutation.
    // Combining a reactive revision increment with restart() schedules two
    // refreshes and can cancel the first in-flight evidence read.
    let mut evidence = use_resource(move || async move {
        let rubric = get_teacher_grading_rubric(custom_assignment_id).await;
        let suggestion = get_current_teacher_grading_suggestion(submission_id).await;
        if rubric.is_ok() && suggestion.is_ok() {
            last_checked.set(Some(chrono::Utc::now().to_rfc3339()));
        }
        refreshing.set(false);
        (rubric, suggestion)
    });
    let refresh = Callback::new(move |_: ()| {
        if !busy() && !refreshing() {
            confirm_publish.set(None);
            refreshing.set(true);
            evidence.restart();
        }
    });
    let poll_active = use_memo(move || {
        !busy()
            && !refreshing()
            && notice().is_none()
            && matches!(evidence.read().as_ref(), Some((Ok(Some(_)), Ok(None))))
    });
    use_grading_evidence_poll(poll_active, refresh);
    use_grading_focus_refresh(refresh);

    let current = evidence.read();
    let loading = refreshing() || current.is_none();
    let read_failed = current
        .as_ref()
        .is_some_and(|(r, s)| r.is_err() || s.is_err());
    let rubric = current
        .as_ref()
        .and_then(|(r, _)| r.as_ref().ok())
        .and_then(|v| v.clone());
    let suggestion = current
        .as_ref()
        .and_then(|(_, s)| s.as_ref().ok())
        .and_then(|v| v.clone());
    drop(current);
    let stale = rubric.as_ref().is_some_and(|approved| {
        approved.custom_assignment_id != custom_assignment_id || approved.grade_scale != grade_scale
    }) || suggestion.as_ref().is_some_and(|stored| {
        stored.submission_id != submission_id
            || stored.suggestion.submission_revision != expected_revision
            || rubric.as_ref().map(|approved| approved.id) != Some(stored.rubric_approval_id)
    });
    let approval_id = rubric.as_ref().map(|approved| approved.id);

    rsx! {
        section {
            class: "rounded-2xl border border-indigo-200 dark:border-indigo-800/60 bg-gradient-to-br from-indigo-50/70 to-white dark:from-indigo-950/30 dark:to-gray-900 p-4 md:p-5 space-y-3",
            h4 { class: "text-base font-semibold text-gray-900 dark:text-white flex items-center gap-2",
                span { class: "material-icons-outlined text-indigo-600", "auto_awesome" }
                "{locale.t(\"ai_grading.heading\")}"
            }
            p { class: "text-sm text-gray-600 dark:text-gray-300", "{locale.t(\"ai_grading.description\")}" }

            if let Some(approved) = rubric.clone().filter(|_| !read_failed && !loading && !stale) {
                div { class: "rounded-xl border border-gray-200 dark:border-gray-700 p-3 space-y-2", "data-testid": "approved-rubric",
                    h5 { class: "font-semibold", "{locale.t(\"ai_grading.approved_rubric\")}: {approved.grade_scale}" }
                    for criterion in approved.criteria.iter() {
                        p { key: "{criterion.criterion_id}", class: "text-sm break-words",
                            "{criterion.criterion_id}: {criterion.possible_points:.2}"
                        }
                    }
                    button {
                        class: "et-ui-button et-ui-button--md et-ui-button--secondary min-h-[44px]",
                        disabled: busy() || refreshing(),
                        onclick: move |_| {
                            if busy() || refreshing() { return; }
                            busy.set(true);
                            notice.set(None);
                            confirm_publish.set(None);
                            let approval = approved.clone();
                            spawn(async move {
                                let result = revoke_teacher_grading_rubric(approval.id).await;
                                if matches!(result, Ok(true)) {
                                    let draft: Vec<_> = approval.criteria.iter().enumerate().map(|(index, criterion)| RubricRow {
                                        key: index as u32,
                                        label: criterion.criterion_id.clone(),
                                        points: criterion.possible_points.to_string(),
                                    }).collect();
                                    next_key.set(draft.len() as u32);
                                    rows.set(draft);
                                    show_rubric_errors.set(false);
                                    generation_blocked.set(false);
                                } else {
                                    notice.set(Some(locale.t("ai_grading.failed")));
                                }
                                refreshing.set(true);
                                evidence.restart();
                                busy.set(false);
                            });
                        },
                        "{locale.t(\"ai_grading.revoke_edit\")}"
                    }
                }
            }

            button {
                class: "et-ui-button et-ui-button--md et-ui-button--secondary min-h-[44px]",
                "data-testid": "refresh-ai-grading",
                disabled: busy() || loading,
                onclick: move |_| refresh.call(()),
                "{locale.t(\"common.refresh\")}"
            }
            if let Some(checked_at) = last_checked() {
                p { class: "text-sm", "data-testid": "grading-last-checked",
                    "{locale.t(\"ai_grading.last_checked\")}: "
                    bdi { {format_product_datetime_text(&checked_at, locale.current())} }
                }
            }
            if loading {
                p { class: "text-sm text-gray-500", "{locale.t(\"common.loading\")}" }
            } else if stale {
                p { role: "alert", class: "text-sm text-red-700 dark:text-red-300", "{locale.t(\"ai_grading.stale\")}" }
            } else if read_failed {
                p { class: "text-sm text-red-600", "{locale.t(\"ai_grading.load_failed\")}" }
            } else if rubric.is_none() {
                fieldset { class: "space-y-3 min-w-0",
                    legend { class: "text-sm font-semibold", "{locale.t(\"ai_grading.rubric_label\")}" }
                    p { class: "text-sm", "{locale.t(\"ai_grading.total_allocated\")}: {allocated:.2} / {grade_scale}" }
                    if total_error {
                        p { class: "text-sm text-red-700 dark:text-red-300", "data-testid": "rubric-total-error", "{locale.t(\"ai_grading.total_invalid\")}" }
                    }
                    for (index, (row, name_error, points_error)) in row_states.into_iter().enumerate() {
                        div { key: "{row.key}", class: "rounded-xl border border-gray-200 dark:border-gray-700 p-3 space-y-2 min-w-0", "data-testid": "rubric-row",
                            label { class: "block text-sm font-medium", r#for: "rubric-name-{row.key}", "{locale.t(\"ai_grading.criterion_name\")} {index + 1}" }
                            input {
                                id: "rubric-name-{row.key}",
                                class: "w-full min-h-[44px] rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-950 px-3",
                                "data-testid": "rubric-name",
                                "aria-invalid": if name_error.is_some() { "true" } else { "false" },
                                "aria-describedby": "rubric-name-error-{row.key}",
                                disabled: busy() || refreshing(),
                                value: "{row.label}",
                                oninput: move |e| {
                                    rows.with_mut(|items| {
                                        if let Some(item) = items.iter_mut().find(|item| item.key == row.key) {
                                            item.label = e.value();
                                        }
                                    });
                                    notice.set(None);
                                },
                            }
                            div { id: "rubric-name-error-{row.key}",
                                if let Some(error) = name_error {
                                    p { class: "text-sm text-red-700 dark:text-red-300", "data-testid": "rubric-name-error", "{locale.t(error)}" }
                                }
                            }
                            label { class: "block text-sm font-medium", r#for: "rubric-points-{row.key}", "{locale.t(\"ai_grading.criterion_points\")}" }
                            input {
                                id: "rubric-points-{row.key}",
                                class: "w-full min-h-[44px] rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-950 px-3",
                                "data-testid": "rubric-points",
                                "aria-invalid": if points_error.is_some() { "true" } else { "false" },
                                "aria-describedby": "rubric-points-error-{row.key}",
                                inputmode: "decimal",
                                disabled: busy() || refreshing(),
                                value: "{row.points}",
                                oninput: move |e| {
                                    rows.with_mut(|items| {
                                        if let Some(item) = items.iter_mut().find(|item| item.key == row.key) {
                                            item.points = e.value();
                                        }
                                    });
                                    notice.set(None);
                                },
                            }
                            div { id: "rubric-points-error-{row.key}",
                                if let Some(error) = points_error {
                                    p { class: "text-sm text-red-700 dark:text-red-300", "data-testid": "rubric-points-error", "{locale.t(error)}" }
                                }
                            }
                            button {
                                class: "et-ui-button et-ui-button--md et-ui-button--secondary min-h-[44px]",
                                disabled: busy() || rows().len() <= 1,
                                onclick: move |_| {
                                    rows.with_mut(|items| items.retain(|item| item.key != row.key));
                                    notice.set(None);
                                },
                                "{locale.t(\"ai_grading.remove_criterion\")}"
                            }
                        }
                    }
                    button {
                        class: "et-ui-button et-ui-button--md et-ui-button--secondary min-h-[44px]",
                        "data-testid": "rubric-add",
                        disabled: busy() || rows().len() >= 20,
                        onclick: move |_| {
                            let key = next_key();
                            next_key.set(key + 1);
                            rows.with_mut(|items| items.push(RubricRow { key, label: String::new(), points: String::new() }));
                            notice.set(None);
                        },
                        "{locale.t(\"ai_grading.add_criterion\")}"
                    }
                }
                button {
                    class: "rounded-xl px-4 py-2.5 bg-indigo-600 hover:bg-indigo-700 text-white text-sm font-semibold disabled:opacity-50",
                    disabled: busy() || refreshing(),
                    onclick: move |_| {
                        if busy() || refreshing() {
                            return;
                        }
                        if let Some(criteria) = parse_teacher_criteria(&rows(), grade_scale) {
                            show_rubric_errors.set(false);
                            notice.set(None);
                            busy.set(true);
                            spawn(async move {
                                let result = approve_teacher_grading_rubric(
                                    custom_assignment_id, grade_scale, criteria,
                                ).await;
                                busy.set(false);
                                match result {
                                    Ok(_) => {
                                        generation_blocked.set(false);
                                        refreshing.set(true);
                                        evidence.restart();
                                    }
                                    Err(_) => notice.set(Some(locale.t("ai_grading.failed"))),
                                }
                            });
                        } else {
                            show_rubric_errors.set(true);
                            notice.set(Some(locale.t("ai_grading.invalid_rubric")));
                        }
                    },
                    "{locale.t(\"ai_grading.approve\")}"
                }
            } else if let Some(stored) = suggestion.clone() {
                div {
                    class: "rounded-xl bg-white dark:bg-gray-900 p-4 border border-indigo-200 dark:border-indigo-800 space-y-3",
                    div { class: "flex items-center justify-between gap-3 flex-wrap",
                        div {
                            p { class: "text-xs uppercase tracking-wide text-indigo-700 dark:text-indigo-300", "{locale.t(\"ai_grading.suggestion\")}" }
                            p { class: "text-2xl font-bold text-gray-900 dark:text-white",
                                "{stored.suggestion.suggested_grade:.2} / {stored.suggestion.grade_scale}"
                            }
                        }
                        p { class: "text-xs text-gray-500 dark:text-gray-400",
                            "{locale.t(\"ai_grading.confidence\")}: {format_model_confidence(stored.suggestion.confidence)}"
                        }
                    }
                    p { class: "text-sm font-medium text-gray-900 dark:text-white", "{locale.t(\"ai_grading.feedback\")}" }
                    p { class: "whitespace-pre-wrap text-sm text-gray-700 dark:text-gray-300", "{stored.suggestion.feedback}" }
                    p { class: "text-sm font-medium text-gray-900 dark:text-white", "{locale.t(\"ai_grading.evidence\")}" }
                    for scored in stored.suggestion.criteria.iter() {
                        div { key: "{scored.criterion_id}", class: "rounded-lg bg-gray-50 dark:bg-gray-800 p-3",
                            p { class: "text-sm font-semibold text-gray-800 dark:text-gray-100",
                                "{scored.criterion_id}: {scored.awarded_points:.2}/{scored.possible_points:.2}"
                            }
                            p { class: "text-xs text-gray-600 dark:text-gray-300", "{scored.evidence}" }
                        }
                    }
                    if confirm_publish() == Some(stored.id) {
                        div { class: "rounded-xl border border-gray-300 dark:border-gray-600 p-3 space-y-2", "data-testid": "confirm-ai-publication",
                            p { class: "text-sm font-medium", "{locale.t(\"ai_grading.confirm_body\")}" }
                            div { class: "flex flex-wrap gap-2",
                                button {
                                    class: "et-ui-button et-ui-button--md et-ui-button--secondary min-h-[44px]",
                                    disabled: busy() || refreshing(),
                                    onclick: move |_| confirm_publish.set(None),
                                    "{locale.t(\"common.cancel\")}"
                                }
                                button {
                                    class: "et-ui-button et-ui-button--md et-ui-button--primary min-h-[44px]",
                                    "data-testid": "confirm-ai-publish",
                                    disabled: busy() || refreshing(),
                                    onclick: move |_| {
                                        if busy() || refreshing() || confirm_publish() != Some(stored.id) { return; }
                                        busy.set(true);
                                        confirm_publish.set(None);
                                        notice.set(None);
                                        let id = stored.id;
                                        let graded = on_graded.clone();
                                        spawn(async move {
                                            let result = review_teacher_ai_grading_suggestion(id, AiGradingDecision::Accept).await;
                                            if matches!(result, Ok(true)) {
                                                graded.call(());
                                            } else {
                                                notice.set(Some(locale.t("ai_grading.failed")));
                                                refreshing.set(true);
                                                evidence.restart();
                                                busy.set(false);
                                            }
                                        });
                                    },
                                    "{locale.t(\"ai_grading.confirm_publish\")}"
                                }
                            }
                        }
                    } else {
                    div { class: "flex gap-2 flex-wrap",
                        button {
                            class: "rounded-xl px-4 py-2.5 bg-emerald-700 hover:bg-emerald-800 text-white text-sm font-semibold disabled:opacity-50",
                            disabled: busy() || refreshing(),
                            onclick: move |_| {
                                if !busy() && !refreshing() { confirm_publish.set(Some(stored.id)); }
                            },
                            "{locale.t(\"ai_grading.accept\")}"
                        }
                        button {
                            class: "rounded-xl px-4 py-2.5 border border-red-300 dark:border-red-800 text-red-700 dark:text-red-300 text-sm font-semibold hover:bg-red-50 dark:hover:bg-red-950 disabled:opacity-50",
                            disabled: busy() || refreshing(),
                            onclick: move |_| {
                                if busy() || refreshing() { return; }
                                busy.set(true);
                                notice.set(None);
                                let id = stored.id;
                                spawn(async move {
                                    let result = review_teacher_ai_grading_suggestion(id, AiGradingDecision::Reject).await;
                                    busy.set(false);
                                    if matches!(result, Ok(true)) {
                                        generation_blocked.set(true);
                                        notice.set(Some(locale.t("ai_grading.rejected")));
                                    } else {
                                        notice.set(Some(locale.t("ai_grading.failed")));
                                    }
                                    refreshing.set(true);
                                    evidence.restart();
                                });
                            },
                            "{locale.t(\"ai_grading.reject\")}"
                        }
                    }
                    }
                }
            } else {
                p { class: "text-sm text-gray-600 dark:text-gray-300",
                    "{locale.t(\"ai_grading.pending\")}"
                }
                button {
                    class: "rounded-xl px-4 py-2.5 bg-indigo-600 hover:bg-indigo-700 text-white text-sm font-semibold disabled:opacity-50",
                    disabled: busy() || refreshing() || generation_blocked(),
                    onclick: move |_| {
                        if busy() || refreshing() || generation_blocked() { return; }
                        busy.set(true);
                        notice.set(None);
                        spawn(async move {
                            let Some(approval_id) = approval_id else {
                                busy.set(false);
                                return;
                            };
                            let result = generate_teacher_grading_suggestion_for_review(submission_id, expected_revision, approval_id).await;
                            busy.set(false);
                            if let Err(error) = result {
                                let detail = error.to_string();
                                let key = if detail.contains("grading.pdf_school_disabled") {
                                    "ai_grading.school_disabled"
                                } else if detail.contains("grading.pdf_budget_exhausted") {
                                    "ai_grading.budget_exhausted"
                                } else if detail.contains("grading.text_required") || detail.contains("grading.not_found") {
                                    "ai_grading.unsupported_input"
                                } else if detail.contains("grading.stale_submission") || detail.contains("grading.rubric_conflict") || detail.contains("grading.rubric_revoked") {
                                    generation_blocked.set(true);
                                    "ai_grading.stale"
                                } else if detail.contains("grading.generation_in_progress") {
                                    "ai_grading.generation_in_progress"
                                } else if detail.contains("grading.suggestion_reviewed") {
                                    generation_blocked.set(true);
                                    "ai_grading.reviewed"
                                } else if detail.contains("grading.unavailable") {
                                    "ai_grading.provider_unavailable"
                                } else {
                                    "ai_grading.failed"
                                };
                                notice.set(Some(locale.t(key)));
                            }
                            refreshing.set(true);
                            evidence.restart();
                        });
                    },
                    "{locale.t(\"ai_grading.generate\")}"
                }
            }
            if busy() {
                p { class: "text-xs font-medium text-indigo-600 dark:text-indigo-300",
                    "{locale.t(\"ai_grading.busy\")}"
                }
            }
            if let Some(message) = notice() {
                p { role: "status", class: "text-sm text-amber-700 dark:text-amber-300", "{message}" }
            }
        }
    }
}

fn use_grading_focus_refresh(refresh: Callback<()>) {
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

/// Read-only bounded polling. No provider call or mutation is ever scheduled
/// from a timer. Stop when a candidate, error or decision is observed.
fn use_grading_evidence_poll(active: Memo<bool>, refresh: Callback<()>) {
    #[cfg(target_arch = "wasm32")]
    {
        use gloo_timers::callback::Timeout;
        use std::{
            cell::{Cell, RefCell},
            rc::Rc,
        };
        let timer = use_hook(|| Rc::new(RefCell::new(None::<Timeout>)));
        let remaining = use_hook(|| Rc::new(Cell::new(12_u8)));
        let effect_timer = timer.clone();
        use_effect(move || {
            effect_timer.borrow_mut().take();
            if active() && remaining.get() > 0 {
                let remaining = remaining.clone();
                let next = Timeout::new(5_000, move || {
                    if active()
                        && web_sys::window()
                            .and_then(|window| window.document())
                            .is_some_and(|document| !document.hidden())
                    {
                        remaining.set(remaining.get() - 1);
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
    let _ = (active, refresh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_fraction_is_displayed_as_percentage() {
        assert_eq!(format_model_confidence(0.0), "0%");
        assert_eq!(format_model_confidence(0.85), "85%");
        assert_eq!(format_model_confidence(0.995), "100%");
        assert_eq!(format_model_confidence(1.0), "100%");
    }

    #[test]
    fn only_explicit_valid_teacher_criteria_pass() {
        let row = |key, label: &str, points: &str| RubricRow {
            key,
            label: label.to_string(),
            points: points.to_string(),
        };
        assert!(
            parse_teacher_criteria(&[row(0, "reasoning", "12"), row(1, "accuracy", "8")], 20)
                .is_some()
        );
        assert!(
            parse_teacher_criteria(&[row(0, "استدلال", "۱۲"), row(1, "دقت", "۸")], 20).is_some()
        );
        assert!(parse_teacher_criteria(&[row(0, "", "20")], 20).is_none());
        assert!(parse_teacher_criteria(&[row(0, "wrong", "30")], 20).is_none());
        assert!(parse_teacher_criteria(&[row(0, "wrong", "-20")], 20).is_none());
        assert!(parse_teacher_criteria(&[row(0, "wrong", "NaN")], 20).is_none());
        assert!(parse_teacher_criteria(
            &[row(0, "duplicate", "10"), row(1, "duplicate", "10")],
            20
        )
        .is_none());
    }
}
