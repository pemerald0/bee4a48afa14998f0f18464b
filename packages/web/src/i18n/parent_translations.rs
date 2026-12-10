use super::Locale;

pub(crate) fn parent_translation(key: &'static str, locale: Locale) -> Option<&'static str> {
    match (locale, key) {
        (Locale::En, "parent.home.eyebrow") => Some("Family space"),
        (Locale::Fa, "parent.home.eyebrow") => Some("فضای خانواده"),
        (Locale::En, "parent.home.title") => Some("Family overview"),
        (Locale::Fa, "parent.home.title") => Some("نمای کلی خانواده"),
        (Locale::En, "parent.home.learning") => Some("Learning snapshot"),
        (Locale::Fa, "parent.home.learning") => Some("خلاصه وضعیت تحصیلی"),
        (Locale::En, "parent.home.learning_description") => Some("Select a child to see their grade level and class enrollment. Open Children for assignments and recorded grades."),
        (Locale::Fa, "parent.home.learning_description") => Some("برای دیدن پایه تحصیلی و کلاس‌ها، فرزندتان را انتخاب کنید. تکلیف‌ها و نمره‌های ثبت‌شده در بخش فرزندان در دسترس‌اند."),
        (Locale::En, "parent.home.selected_child") => Some("Selected child"),
        (Locale::Fa, "parent.home.selected_child") => Some("فرزند انتخاب‌شده"),
        (Locale::En, "parent.home.next") => Some("Stay connected"),
        (Locale::Fa, "parent.home.next") => Some("در جریان بمانید"),
        (Locale::En, "parent.home.notices") => Some("Notifications"),
        (Locale::Fa, "parent.home.notices") => Some("اعلان‌ها"),
        (Locale::En, "parent.home.notices_description") => Some("Open the bell in the top bar to check unread notices and any scheduled learning updates you’ve enabled."),
        (Locale::Fa, "parent.home.notices_description") => Some("برای دیدن اعلان‌های خوانده‌نشده و گزارش‌های تحصیلی زمان‌بندی‌شده‌ای که فعال کرده‌اید، زنگولهٔ نوار بالا را باز کنید."),
        (Locale::En, "parent.dashboard.intro") => {
            Some("Review your linked children, their classes, assignments, and recorded grades.")
        }
        (Locale::Fa, "parent.dashboard.intro") => {
            Some("فرزندان متصل، کلاس‌ها، تکلیف‌ها و نمره‌های ثبت‌شده آن‌ها را مرور کنید.")
        }
        (Locale::En, "parent.dashboard.loading") => Some("Loading family information…"),
        (Locale::Fa, "parent.dashboard.loading") => Some("در حال بارگذاری اطلاعات خانواده…"),
        (Locale::En, "parent.dashboard.load_error") => Some("Family information could not be loaded."),
        (Locale::Fa, "parent.dashboard.load_error") => Some("بارگذاری اطلاعات خانواده ممکن نشد."),
        (Locale::En, "parent.dashboard.empty_title") => {
            Some("No student is linked to this parent account yet")
        }
        (Locale::Fa, "parent.dashboard.empty_title") => {
            Some("هنوز دانش‌آموزی به این حساب والد متصل نشده است")
        }
        (Locale::En, "parent.dashboard.empty_description") => {
            Some("School administration must link a student before academic information appears.")
        }
        (Locale::Fa, "parent.dashboard.empty_description") => {
            Some("مدیریت مدرسه باید یک دانش‌آموز را به این حساب متصل کند تا اطلاعات تحصیلی نمایش داده شود.")
        }
        (Locale::En, "parent.dashboard.stats.enrolled_classes") => Some("Enrolled classes"),
        (Locale::Fa, "parent.dashboard.stats.enrolled_classes") => Some("کلاس‌های ثبت‌نام‌شده"),
        (Locale::En, "parent.dashboard.view_details") => Some("View details"),
        (Locale::Fa, "parent.dashboard.view_details") => Some("مشاهده جزئیات"),
        (Locale::En, "parent.child.grade_not_recorded") => Some("Grade level not recorded"),
        (Locale::Fa, "parent.child.grade_not_recorded") => Some("پایه تحصیلی ثبت نشده است"),

        (Locale::En, "parent.children.load_error") => Some("Children could not be loaded."),
        (Locale::Fa, "parent.children.load_error") => Some("بارگذاری فرزندان ممکن نشد."),
        (Locale::En, "parent.children.grades.loading") => Some("Loading recorded grades…"),
        (Locale::Fa, "parent.children.grades.loading") => Some("در حال بارگذاری نمره‌های ثبت‌شده…"),
        (Locale::En, "parent.children.grades.load_error") => {
            Some("Recorded grades could not be loaded.")
        }
        (Locale::Fa, "parent.children.grades.load_error") => {
            Some("بارگذاری نمره‌های ثبت‌شده ممکن نشد.")
        }
        (Locale::En, "parent.children.assignments.loading") => Some("Loading assignments…"),
        (Locale::Fa, "parent.children.assignments.loading") => Some("در حال بارگذاری تکلیف‌ها…"),
        (Locale::En, "parent.children.assignments.load_error") => {
            Some("Assignments could not be loaded.")
        }
        (Locale::Fa, "parent.children.assignments.load_error") => {
            Some("بارگذاری تکلیف‌ها ممکن نشد.")
        }
        (Locale::En, "parent.children.assignments.empty") => Some("No assignments available."),
        (Locale::Fa, "parent.children.assignments.empty") => Some("تکلیفی برای نمایش وجود ندارد."),
        (Locale::En, "parent.children.assignments.due_label") => Some("Due"),
        (Locale::Fa, "parent.children.assignments.due_label") => Some("مهلت"),
        (Locale::En, "parent.ai.title") => Some("AI chat about your child's learning"),
        (Locale::Fa, "parent.ai.title") => Some("گفت‌وگو با هوش مصنوعی درباره وضعیت تحصیلی فرزندم"),
        (Locale::En, "parent.ai.intro") => Some("Ask about recorded assignments, grades, and practical learning suggestions."),
        (Locale::Fa, "parent.ai.intro") => Some("درباره تکلیف‌ها، نمره‌های ثبت‌شده و پیشنهادهای کمک آموزشی پرسش کنید."),
        (Locale::En, "parent.ai.privacy") => Some("When you send a question, limited academic facts are shared with the school’s AI provider. These questions and replies are not saved on the server. Separately enabled scheduled updates are saved. Check guidance against original grades and assignments."),
        (Locale::Fa, "parent.ai.privacy") => Some("هنگام ارسال پرسش، اطلاعات تحصیلی محدودی با ارائه‌دهندهٔ هوش مصنوعی مدرسه به اشتراک گذاشته می‌شود. این پرسش‌ها و پاسخ‌ها در سرور ذخیره نمی‌شوند. به‌روزرسانی‌های زمان‌بندی‌شده که جداگانه فعال می‌کنید، ذخیره می‌شوند. راهنمایی را با نمره‌ها و تکلیف‌های اصلی بسنجید."),
        (Locale::En, "parent.ai.consent") => Some("Questions you send and limited school records for this student go to the school’s AI provider. This choice is saved only for this student and can be turned off in Privacy."),
        (Locale::Fa, "parent.ai.consent") => Some("پرسش‌های ارسالی و اطلاعات تحصیلی محدود این دانش‌آموز به ارائه‌دهندهٔ هوش مصنوعی مدرسه ارسال می‌شوند. این انتخاب فقط برای همین دانش‌آموز ذخیره می‌شود و در بخش حریم خصوصی می‌توانید آن را خاموش کنید."),
        (Locale::En, "parent.ai.open") => Some("Open academic AI chat"),
        (Locale::Fa, "parent.ai.open") => Some("باز کردن گفت‌وگوی تحصیلی"),
        (Locale::En, "parent.ai.select_child") => Some("Student"),
        (Locale::Fa, "parent.ai.select_child") => Some("دانش‌آموز"),
        (Locale::En, "parent.ai.choose_child") => Some("Choose a linked child"),
        (Locale::Fa, "parent.ai.choose_child") => Some("فرزند متصل را انتخاب کنید"),
        (Locale::En, "parent.ai.empty") => Some("Ask your first question. Only this child's current authorized records are used."),
        (Locale::Fa, "parent.ai.empty") => Some("پرسش نخست خود را بنویسید. فقط سوابق مجاز و فعلی این فرزند بررسی می‌شوند."),
        (Locale::En, "parent.ai.question") => Some("Your question"),
        (Locale::Fa, "parent.ai.question") => Some("پرسش شما"),
        (Locale::En, "parent.ai.history") => Some("Current child's chat history"),
        (Locale::Fa, "parent.ai.history") => Some("تاریخچه گفت‌وگوی فرزند انتخاب‌شده"),
        (Locale::En, "parent.ai.ask") => Some("Ask AI"),
        (Locale::Fa, "parent.ai.ask") => Some("پرسش از هوش مصنوعی"),
        (Locale::En, "parent.ai.generating") => Some("Preparing grounded answer…"),
        (Locale::Fa, "parent.ai.generating") => Some("در حال آماده‌سازی پاسخ مستند…"),
        (Locale::En, "parent.ai.unavailable") => Some("AI guidance is unavailable. Your child's recorded grades and assignments remain accessible in Children."),
        (Locale::Fa, "parent.ai.unavailable") => Some("راهنمایی هوش مصنوعی در دسترس نیست. نمره‌ها و تکلیف‌های ثبت‌شدهٔ فرزندتان در بخش فرزندان قابل مشاهده‌اند."),
        (Locale::En, "parent.ai.example_missing") => Some("Which assignments are still pending?"),
        (Locale::Fa, "parent.ai.example_missing") => Some("کدام تکلیف‌ها هنوز انجام نشده‌اند؟"),
        (Locale::En, "parent.ai.example_home") => Some("How can I help with study at home?"),
        (Locale::Fa, "parent.ai.example_home") => Some("در خانه چطور به درس خواندن کمک کنم؟"),
        (Locale::En, "parent.ai.welcome") => Some("How can I help with learning today?"),
        (Locale::Fa, "parent.ai.welcome") => Some("برای یادگیری امروز چطور می‌توانم کمک کنم؟"),
        (Locale::En, "parent.ai.assistant") => Some("EduTalent AI"),
        (Locale::Fa, "parent.ai.assistant") => Some("هوش مصنوعی ادوتلنت"),
        (Locale::En, "parent.ai.placeholder") => Some("Ask about schoolwork, progress, or studying at home…"),
        (Locale::Fa, "parent.ai.placeholder") => Some("دربارهٔ تکلیف‌ها، پیشرفت یا درس خواندن در خانه بپرسید…"),
        (Locale::En, "parent.ai.updates") => Some("Automatic student updates"),
        (Locale::Fa, "parent.ai.updates") => Some("به‌روزرسانی خودکار دانش‌آموز"),
        (Locale::En, "parent.ai.updates_consent") => Some("EduTalent prepares periodic summaries. AI writes an introduction without student information; academic details are added inside EduTalent. Summaries are saved here and appear in Notifications. Turn this off anytime."),
        (Locale::Fa, "parent.ai.updates_consent") => Some("ادوتلنت خلاصه‌های دوره‌ای تهیه می‌کند. هوش مصنوعی مقدمه را بدون دریافت اطلاعات دانش‌آموز می‌نویسد؛ جزئیات تحصیلی داخل ادوتلنت اضافه می‌شوند. خلاصه‌ها اینجا ذخیره می‌شوند و در اعلان‌ها نمایش داده می‌شوند. هر زمان بخواهید می‌توانید آن را خاموش کنید."),
        (Locale::En, "parent.ai.updates_error") => Some("Couldn’t save your preference. Please try again."),
        (Locale::Fa, "parent.ai.updates_error") => Some("ذخیرهٔ تنظیمات ممکن نشد. دوباره تلاش کنید."),
        (Locale::En, "parent.ai.updates_load_error") => Some("Chat settings could not be loaded. Try again to check your saved permission."),
        (Locale::Fa, "parent.ai.updates_load_error") => Some("بارگذاری تنظیمات گفت‌وگو ممکن نشد. برای بررسی مجوز ذخیره‌شده دوباره تلاش کنید."),
        (Locale::En, "parent.ai.activity") => Some("Activity for this student"),
        (Locale::Fa, "parent.ai.activity") => Some("فعالیت‌های این دانش‌آموز"),
        (Locale::En, "parent.ai.activity_all") => Some("All"),
        (Locale::Fa, "parent.ai.activity_all") => Some("همه"),
        (Locale::En, "parent.ai.activity_chat") => Some("AI chat"),
        (Locale::Fa, "parent.ai.activity_chat") => Some("گفت‌وگوی هوش مصنوعی"),
        (Locale::En, "parent.ai.activity_updates") => Some("School updates"),
        (Locale::Fa, "parent.ai.activity_updates") => Some("گزارش‌های مدرسه"),
        (Locale::En, "parent.ai.activity_empty_updates") => Some("No school updates have been saved for this student yet."),
        (Locale::Fa, "parent.ai.activity_empty_updates") => Some("هنوز گزارشی از مدرسه برای این دانش‌آموز ذخیره نشده است."),
        (Locale::En, "parent.ai.scheduled") => Some("Scheduled update"),
        (Locale::Fa, "parent.ai.scheduled") => Some("گزارش زمان‌بندی‌شده"),
        (Locale::En, "parent.ai.updates_sender") => Some("EduTalent"),
        (Locale::Fa, "parent.ai.updates_sender") => Some("ادوتلنت"),
        (Locale::En, "parent.ai.enable") => Some("Chat permission"),
        (Locale::Fa, "parent.ai.enable") => Some("مجوز گفت‌وگو"),
        (Locale::En, "parent.ai.enable_action") => Some("Enable AI chat"),
        (Locale::Fa, "parent.ai.enable_action") => Some("فعال‌کردن گفت‌وگوی هوش مصنوعی"),
        (Locale::En, "parent.ai.revoke_action") => Some("Turn off AI chat"),
        (Locale::Fa, "parent.ai.revoke_action") => Some("غیرفعال‌کردن گفت‌وگوی هوش مصنوعی"),
        (Locale::En, "parent.ai.privacy_controls") => Some("Privacy and controls"),
        (Locale::Fa, "parent.ai.privacy_controls") => Some("حریم خصوصی و تنظیمات"),
        (Locale::En, "parent.ai.chat_consent_error") => Some("Couldn’t save your chat permission. Please try again."),
        (Locale::Fa, "parent.ai.chat_consent_error") => Some("ذخیرهٔ مجوز گفت‌وگو ممکن نشد. دوباره تلاش کنید."),
        _ => None,
    }
}

pub(crate) fn format_parent_class_count(count: i64, locale: Locale) -> String {
    match locale {
        Locale::En if count == 1 => "1 class".to_string(),
        Locale::En => format!("{count} classes"),
        Locale::Fa => format!("{count} کلاس"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &[&str] = &[
        "parent.dashboard.intro",
        "parent.ai.title",
        "parent.ai.intro",
        "parent.ai.privacy",
        "parent.ai.welcome",
        "parent.ai.assistant",
        "parent.ai.placeholder",
        "parent.ai.updates",
        "parent.ai.updates_sender",
        "parent.ai.updates_consent",
        "parent.ai.updates_error",
        "parent.ai.updates_load_error",
        "parent.ai.activity",
        "parent.ai.activity_all",
        "parent.ai.activity_chat",
        "parent.ai.activity_updates",
        "parent.ai.activity_empty_updates",
        "parent.ai.scheduled",
        "parent.ai.enable",
        "parent.ai.enable_action",
        "parent.ai.revoke_action",
        "parent.ai.privacy_controls",
        "parent.ai.chat_consent_error",
        "parent.ai.open",
        "parent.ai.consent",
        "parent.ai.select_child",
        "parent.ai.choose_child",
        "parent.ai.empty",
        "parent.ai.question",
        "parent.ai.history",
        "parent.ai.ask",
        "parent.ai.generating",
        "parent.ai.unavailable",
        "parent.ai.example_missing",
        "parent.ai.example_home",
        "parent.dashboard.loading",
        "parent.dashboard.load_error",
        "parent.dashboard.empty_title",
        "parent.dashboard.empty_description",
        "parent.dashboard.stats.enrolled_classes",
        "parent.dashboard.view_details",
        "parent.child.grade_not_recorded",
        "parent.children.load_error",
        "parent.children.grades.loading",
        "parent.children.grades.load_error",
        "parent.children.assignments.loading",
        "parent.children.assignments.load_error",
        "parent.children.assignments.empty",
        "parent.children.assignments.due_label",
    ];

    #[test]
    fn parent_translation_keys_have_en_fa_parity() {
        for key in KEYS {
            let en = parent_translation(key, Locale::En);
            let fa = parent_translation(key, Locale::Fa);
            assert!(en.is_some(), "missing English {key}");
            assert!(fa.is_some(), "missing Farsi {key}");
            assert_ne!(en, Some(*key), "raw English key leaked for {key}");
            assert_ne!(fa, Some(*key), "raw Farsi key leaked for {key}");
        }
    }

    #[test]
    fn parent_class_count_has_meaningful_localized_context() {
        assert_eq!(format_parent_class_count(1, Locale::En), "1 class");
        assert_eq!(format_parent_class_count(2, Locale::En), "2 classes");
        assert_eq!(format_parent_class_count(2, Locale::Fa), "2 کلاس");
    }
}
