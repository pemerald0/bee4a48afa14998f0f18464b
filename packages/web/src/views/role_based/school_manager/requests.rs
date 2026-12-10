use crate::i18n::{format_product_datetime_text, use_locale};
use api::domain::PcrStatus;
use api::server_functions::profile_change_requests::{decide_profile_change, get_pending_requests};
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
struct RequestFilter {
    field: Option<&'static str>,
    label: &'static str,
}

const REQUEST_FILTERS: [RequestFilter; 4] = [
    RequestFilter {
        field: None,
        label: "account.approvals.filter_all",
    },
    RequestFilter {
        field: Some("name"),
        label: "account.name",
    },
    RequestFilter {
        field: Some("email"),
        label: "account.email",
    },
    RequestFilter {
        field: Some("phone_number"),
        label: "account.phone",
    },
];

impl RequestFilter {
    fn matches(self, diff: &serde_json::Value) -> bool {
        self.field.is_none_or(|field| diff.get(field).is_some())
    }
}

#[component]
pub fn PendingRequests() -> Element {
    let locale = use_locale();
    let mut requests = use_resource(move || async move { get_pending_requests().await });
    let mut filter = use_signal(|| REQUEST_FILTERS[0]);
    let mut busy = use_signal(|| false);
    let mut feedback = use_signal(|| None::<bool>);

    let decide = move |id: String, status: PcrStatus| {
        if busy() {
            return;
        }
        busy.set(true);
        feedback.set(None);
        spawn(async move {
            let success = decide_profile_change(id, status, None).await.is_ok();
            feedback.set(Some(success));
            if success {
                requests.restart();
            }
            busy.set(false);
        });
    };
    let feedback_text = feedback().map(|ok| {
        locale.t(if ok {
            "account.approvals.saved"
        } else {
            "account.approvals.error"
        })
    });

    rsx! {
        section { class: "et-account", "aria-labelledby": "account-approvals-heading",
            div { class: "et-account__card", "data-testid": "profile-approvals",
                div { class: "et-account__card-title",
                    h3 { id: "account-approvals-heading", "{locale.t(\"account.approvals.title\")}" }
                    p { "{locale.t(\"account.approvals.scope\")}" }
                }
                if let Some(status) = feedback() {
                    p { class: if status { "et-account__notice" } else { "et-account__notice et-account__notice--error" },
                        role: if status { "status" } else { "alert" },
                        "{feedback_text.as_deref().unwrap_or_default()}"
                    }
                }
                match requests.read().as_ref() {
                    None => rsx! { p { role: "status", "{locale.t(\"common.loading\")}" } },
                    Some(Err(_)) => rsx! {
                        p { role: "alert", "{locale.t(\"account.approvals.load_error\")}" }
                        button { class: "et-account__button", r#type: "button", onclick: move |_| requests.restart(), "{locale.t(\"common.retry\")}" }
                    },
                    Some(Ok(items)) if items.is_empty() => rsx! {
                        p { class: "et-account__description", "{locale.t(\"school_manager.requests.empty\")}" }
                    },
                    Some(Ok(items)) => {
                        let selected = filter();
                        let visible = items.iter().filter(|item| selected.matches(&item.payload_diff));
                        let count = visible.clone().count();
                        let total = items.len();
                        rsx! {
                            div { class: "et-account__approval-toolbar",
                                div {
                                    p { class: "et-account__approval-filter-heading", "{locale.t(\"account.approvals.filter_heading\")}" }
                                    p { class: "et-account__description", "{locale.t(\"account.approvals.filter_hint\")}" }
                                }
                                div { class: "et-account__approval-filters", role: "group", "aria-label": locale.t("account.approvals.filter_heading"),
                                    for option in REQUEST_FILTERS {
                                        {
                                            let hits = items.iter().filter(|item| option.matches(&item.payload_diff)).count();
                                            rsx! {
                                                button {
                                                    key: "{option.label}",
                                                    class: "et-account__approval-filter",
                                                    r#type: "button",
                                                    "aria-pressed": if selected == option { "true" } else { "false" },
                                                    onclick: move |_| filter.set(option),
                                                    span { "{locale.t(option.label)}" }
                                                    strong { "{hits}" }
                                                }
                                            }
                                        }
                                    }
                                }
                                p { class: "et-account__description", role: "status",
                                    "{locale.t(\"account.approvals.showing\")}: "
                                    bdi { dir: "ltr", "{count} / {total}" }
                                }
                            }
                            if count == 0 {
                                p { class: "et-account__approval-empty", "{locale.t(\"account.approvals.filter_empty\")}" }
                            }
                            for item in visible {
                                {
                                    let id = item.id.to_string();
                                    let reject_id = id.clone();
                                    let mut approve = decide.clone();
                                    let mut decline = decide.clone();
                                    let date = format_product_datetime_text(&item.created_at.to_rfc3339(), locale.current());
                                    rsx! {
                                        article { key: "{item.id}", class: "et-account__approval-row",
                                            h4 { dir: "auto", "{item.user.name}" }
                                            p { class: "et-account__description", "{date}" }
                                            div { class: "et-account__approval-values",
                                                for (field, label) in [("name", "account.name"), ("email", "account.email"), ("phone_number", "account.phone")] {
                                                    if let Some(value) = item.payload_diff.get(field).and_then(serde_json::Value::as_str) {
                                                        p {
                                                            strong { "{locale.t(label)}: " }
                                                            bdi { dir: if field == "name" { "auto" } else { "ltr" }, "{value}" }
                                                        }
                                                    } else if field == "phone_number" && item.payload_diff.get(field).is_some_and(serde_json::Value::is_null) {
                                                        p { "{locale.t(\"account.approvals.remove_phone\")}" }
                                                    }
                                                }
                                            }
                                            div { class: "et-account__actions",
                                                button { class: "et-account__button", r#type: "button", disabled: busy(),
                                                    onclick: move |_| decline(reject_id.clone(), PcrStatus::Rejected),
                                                    "{locale.t(\"school_manager.requests.reject\")}" }
                                                button { class: "et-account__button et-account__button--primary", r#type: "button", disabled: busy(),
                                                    onclick: move |_| approve(id.clone(), PcrStatus::Approved),
                                                    "{locale.t(\"school_manager.requests.approve\")}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod filter_tests {
    use super::REQUEST_FILTERS;
    use serde_json::json;

    #[test]
    fn pending_fields_are_non_exclusive_and_a_null_phone_means_removal() {
        let diff = json!({ "name": "Synthetic", "phone_number": null });
        assert!(REQUEST_FILTERS[0].matches(&diff));
        assert!(REQUEST_FILTERS[1].matches(&diff));
        assert!(!REQUEST_FILTERS[2].matches(&diff));
        assert!(REQUEST_FILTERS[3].matches(&diff));
        assert!(!REQUEST_FILTERS[3].matches(&json!({ "email": "qa@example.test" })));
    }
}
