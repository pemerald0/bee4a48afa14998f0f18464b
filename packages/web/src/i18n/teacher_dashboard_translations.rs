use super::Locale;

pub(crate) fn teacher_dashboard_translation(
    key: &'static str,
    locale: Locale,
) -> Option<&'static str> {
    match (locale, key) {
        (Locale::En, "teacher.dashboard.class_filter") => Some("Filter by class name"),
        (Locale::Fa, "teacher.dashboard.class_filter") => Some("فیلتر بر اساس نام کلاس"),
        (Locale::En, "teacher.dashboard.all_classes") => Some("All classes"),
        (Locale::Fa, "teacher.dashboard.all_classes") => Some("همهٔ کلاس‌ها"),
        (Locale::En, "teacher.dashboard.matches") => Some("Matching assignments"),
        (Locale::Fa, "teacher.dashboard.matches") => Some("تکلیف‌های مطابق فیلتر"),
        (Locale::En, "teacher.dashboard.no_matches") => Some("No assignments match these filters."),
        (Locale::Fa, "teacher.dashboard.no_matches") => Some("هیچ تکلیفی با این فیلترها پیدا نشد."),
        (Locale::En, "teacher.dashboard.eyebrow") => Some("Teaching workspace"),
        (Locale::Fa, "teacher.dashboard.eyebrow") => Some("فضای کاری معلم"),
        (Locale::En, "teacher.dashboard.title") => Some("Your teaching dashboard"),
        (Locale::Fa, "teacher.dashboard.title") => Some("داشبورد تدریس شما"),
        (Locale::En, "teacher.dashboard.overview_intro") => Some(
            "Review submissions that need a grade, track published assignments, and jump to your classes.",
        ),
        (Locale::Fa, "teacher.dashboard.overview_intro") => Some(
            "تکلیف‌های در انتظار ارزیابی را بررسی کنید، تحویل تکلیف‌های منتشرشده را پیگیری کنید و به کلاس‌های خود بروید.",
        ),
        (Locale::En, "teacher.dashboard.grading_clear") => {
            Some("No submissions are waiting for a grade.")
        }
        (Locale::Fa, "teacher.dashboard.grading_clear") => {
            Some("هیچ تکلیف تحویل‌شده‌ای در انتظار ارزیابی نیست.")
        }
        (Locale::En, "teacher.dashboard.grading_waiting") => {
            Some("Student submissions are waiting for you to review and grade.")
        }
        (Locale::Fa, "teacher.dashboard.grading_waiting") => {
            Some("تکلیف‌های تحویل‌شدهٔ دانش‌آموزان در انتظار بررسی و ارزیابی شما هستند.")
        }
        (Locale::En, "teacher.dashboard.open_grading") => Some("Open grading queue"),
        (Locale::Fa, "teacher.dashboard.open_grading") => Some("باز کردن صف ارزیابی"),
        (Locale::En, "teacher.dashboard.published_work") => Some("Assignment activity"),
        (Locale::Fa, "teacher.dashboard.published_work") => Some("وضعیت تکلیف‌ها"),
        (Locale::En, "teacher.dashboard.no_expected_work") => {
            Some("There are no expected submissions for the published assignments in this snapshot.")
        }
        (Locale::Fa, "teacher.dashboard.no_expected_work") => {
            Some("در این نمای خلاصه، هیچ مورد تحویلی برای تکلیف‌های منتشرشده در نظر گرفته نشده است.")
        }
        (Locale::En, "teacher.dashboard.report_display_limit") => {
            Some("Showing up to 5 matching assignments below.")
        }
        (Locale::Fa, "teacher.dashboard.report_display_limit") => {
            Some("در فهرست زیر حداکثر ۵ تکلیف مطابق فیلتر نمایش داده می‌شود.")
        }
        (Locale::En, "teacher.dashboard.tools") => Some("Teaching tools"),
        (Locale::Fa, "teacher.dashboard.tools") => Some("ابزارهای تدریس"),
        (Locale::En, "teacher.dashboard.classes_description") => {
            Some("Open your class sections and see who is enrolled.")
        }
        (Locale::Fa, "teacher.dashboard.classes_description") => {
            Some("کلاس‌های خود و دانش‌آموزان ثبت‌نام‌شده در هر کلاس را ببینید.")
        }
        (Locale::En, "teacher.dashboard.assignments_description") => {
            Some("Create a new assignment or manage drafts and published work.")
        }
        (Locale::Fa, "teacher.dashboard.assignments_description") => {
            Some("تکلیف تازه بسازید یا پیش‌نویس‌ها و تکلیف‌های منتشرشده را مدیریت کنید.")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teacher_workspace_copy_has_bilingual_parity_without_raw_keys() {
        for key in [
            "teacher.dashboard.eyebrow",
            "teacher.dashboard.title",
            "teacher.dashboard.overview_intro",
            "teacher.dashboard.grading_clear",
            "teacher.dashboard.grading_waiting",
            "teacher.dashboard.open_grading",
            "teacher.dashboard.published_work",
            "teacher.dashboard.no_expected_work",
            "teacher.dashboard.report_display_limit",
            "teacher.dashboard.tools",
            "teacher.dashboard.classes_description",
            "teacher.dashboard.assignments_description",
        ] {
            let english = teacher_dashboard_translation(key, Locale::En)
                .unwrap_or_else(|| panic!("missing English translation for {key}"));
            let persian = teacher_dashboard_translation(key, Locale::Fa)
                .unwrap_or_else(|| panic!("missing Persian translation for {key}"));
            assert!(!english.is_empty() && !persian.is_empty(), "{key}");
            assert_ne!(english, key);
            assert_ne!(persian, key);
            assert_ne!(english, persian);
        }
    }
}
