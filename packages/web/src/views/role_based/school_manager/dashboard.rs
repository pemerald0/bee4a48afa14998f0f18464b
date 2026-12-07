use super::{
    ClassManagementSection, ManagerKnowledgeUploadSection, ReportsSection, UserManagementSection,
};
use crate::application::AuthHooks;
use crate::domain::SystemRole;
use crate::i18n::{use_locale, Locale};
use crate::ui::{DataState, DataStateKind};
use crate::views::role_based::components::ResponsiveDashboardLayout;
use api::server_functions::profile_change_requests::get_pending_requests;
use dioxus::prelude::*;

#[component]
pub fn SchoolManagerDashboard(section: String) -> Element {
    let current_user = AuthHooks::use_current_user().ok().flatten();
    let locale = use_locale();

    if let Some(user) = current_user {
        if user.role != SystemRole::SchoolManager {
            return rsx! {
                DataState {
                    kind: DataStateKind::Permission,
                    title: locale.t("errors.access_denied"),
                    description: locale.t("errors.access_denied_description"),
                }
            };
        }

        let content = match section.as_str() {
            "users" => rsx! { UserManagementSection {} },
            "classes" => rsx! { ClassManagementSection {} },
            "knowledge-submissions" => rsx! { ManagerKnowledgeUploadSection {} },
            "reports"
                if api::product_capabilities::PRODUCTION_PRODUCT_CAPABILITIES
                    .school_manager_reports =>
            {
                rsx! { ReportsSection {} }
            }
            _ => rsx! { SchoolManagerOverviewSection {} },
        };

        rsx! {
            ResponsiveDashboardLayout {
                user,
                active_section: section,
                children: rsx! { {content} }
            }
        }
    } else {
        rsx! {
            DataState {
                kind: DataStateKind::Loading,
                title: locale.t("common.loading"),
                description: locale.t("session.checking"),
            }
        }
    }
}

#[component]
pub fn SchoolManagerOverviewSection() -> Element {
    let locale = use_locale();
    let is_fa = locale.current() == Locale::Fa;
    let tr = |en: &'static str, fa: &'static str| if is_fa { fa } else { en };
    // Only the existence of scoped requests is displayed. Identity and proposed
    // changes stay inside the approval workflow.
    let mut queue =
        use_resource(
            move || async move { get_pending_requests().await.map(|items| !items.is_empty()) },
        );
    let queue_state = queue.read();

    rsx! {
        div { class: "et-role-home et-role-home--manager et-page-stack", "data-testid": "school-manager-home",
            header { class: "et-role-home__intro",
                p { class: "et-role-home__eyebrow", {tr("School manager", "مدیر مدرسه")} }
                h2 { class: "et-role-home__heading", {tr("School operations", "امور مدرسه")} }
                p { {tr("Review account changes, organize classes, and manage your school directory.", "درخواست‌های تغییر حساب را بررسی کنید، کلاس‌ها را سامان دهید و فهرست کاربران مدرسه را مدیریت کنید.")} }
            }
            section {
                class: "et-role-home__hero et-feature-panel",
                "aria-labelledby": "manager-approvals-heading",
                span { class: "et-feature-panel__icon", "aria-hidden": "true",
                    span { class: "material-icons-outlined", "fact_check" }
                }
                div { class: "et-feature-panel__body",
                    h3 { id: "manager-approvals-heading", class: "et-feature-panel__title", {locale.t("account.approvals.title")} }
                    p { class: "et-feature-panel__description", {tr("Review changes requested by parents, teachers, and students at your school.", "درخواست‌های تغییر اطلاعات والدین، معلمان و دانش‌آموزان مدرسه را بررسی کنید.")} }
                    p {
                        class: "et-section-support", role: "status", "data-testid": "manager-approval-status",
                        {match queue_state.as_ref() {
                            None => tr("Checking your approval queue…", "در حال بررسی صف تأیید…"),
                            Some(Ok(true)) => tr("Requests are waiting for review.", "درخواست‌هایی در انتظار بررسی هستند."),
                            Some(Ok(false)) => tr("No requests are waiting for review.", "درخواستی در انتظار بررسی نیست."),
                            Some(Err(_)) => tr("The approval queue could not be checked.", "بررسی صف تأیید ممکن نشد."),
                        }}
                    }
                    if matches!(queue_state.as_ref(), Some(Err(_))) {
                        button { class: "et-account__button", r#type: "button", onclick: move |_| queue.restart(),
                            {locale.t("common.retry")}
                        }
                    }
                }
                Link {
                    class: "et-feature-panel__action",
                    to: crate::Route::DashboardSectionRoute { section: "profile-approvals".to_string() },
                    {tr("Open approval queue", "باز کردن صف تأیید")}
                    span { class: "material-icons-outlined", "aria-hidden": "true", "arrow_forward" }
                }
            }

            section { class: "et-section", "aria-labelledby": "manager-workspaces-heading",
                div { class: "et-section-heading",
                    h3 { id: "manager-workspaces-heading", class: "et-section-title", {tr("School workspaces", "فضاهای کاری مدرسه")} }
                }
                div { class: "et-action-grid",
                    ManagerAction {
                        icon: "groups", section: "users",
                        title: tr("School directory", "فهرست کاربران مدرسه").to_owned(),
                        description: tr("Add and manage accounts for teachers, students, and parents.", "حساب‌های معلمان، دانش‌آموزان و والدین را ایجاد و مدیریت کنید.").to_owned(),
                    }
                    ManagerAction {
                        icon: "class", section: "classes",
                        title: tr("Classes", "کلاس‌ها").to_owned(),
                        description: tr("Create classes and manage student enrollment.", "کلاس‌ها را ایجاد کنید و ثبت‌نام دانش‌آموزان را مدیریت کنید.").to_owned(),
                    }
                    ManagerAction {
                        icon: "upload_file", section: "knowledge-submissions",
                        title: tr("Knowledge submissions", "ارسال منابع دانشی").to_owned(),
                        description: tr("Submit school learning resources for review.", "منابع آموزشی مدرسه را برای بررسی ارسال کنید.").to_owned(),
                    }
                }
            }
        }
    }
}

#[component]
fn ManagerAction(
    icon: &'static str,
    section: &'static str,
    title: String,
    description: String,
) -> Element {
    rsx! {
        Link {
            class: "et-action-card",
            "aria-label": title.clone(),
            to: crate::Route::DashboardSectionRoute { section: section.to_string() },
            div { class: "et-action-card-top",
                span { class: "et-action-icon",
                    span { class: "material-icons-outlined text-xl", "aria-hidden": "true", "{icon}" }
                }
                span { class: "material-icons-outlined et-action-arrow", "aria-hidden": "true", "arrow_forward" }
            }
            div {
                h4 { class: "et-action-title", "{title}" }
                p { class: "et-action-description", "{description}" }
            }
        }
    }
}
