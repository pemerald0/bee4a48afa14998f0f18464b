use super::Locale;

pub(crate) fn student_translation(key: &'static str, locale: Locale) -> Option<&'static str> {
    match (locale, key) {
        (Locale::En, "student.today.activity") => Some("Your work at a glance"),
        (Locale::Fa, "student.today.activity") => Some("نمای کلی تکلیف‌های شما"),
        (Locale::En, "student.today.activity_hint") => Some("Choose a view to find what you need."),
        (Locale::Fa, "student.today.activity_hint") => Some("برای پیدا کردن تکلیف موردنظر، یک بخش را انتخاب کنید."),
        (Locale::En, "student.today.activity_all") => Some("All activity"),
        (Locale::Fa, "student.today.activity_all") => Some("همهٔ موارد"),
        (Locale::En, "student.today.activity_todo") => Some("To do"),
        (Locale::Fa, "student.today.activity_todo") => Some("برای انجام"),
        (Locale::En, "student.today.activity_waiting") => Some("In review"),
        (Locale::Fa, "student.today.activity_waiting") => Some("در حال بررسی"),
        (Locale::En, "student.today.activity_feedback") => Some("Feedback"),
        (Locale::Fa, "student.today.activity_feedback") => Some("بازخورد"),
        (Locale::En, "submission.files.reuse_title") => Some("Reuse accepted originals"),
        (Locale::Fa, "submission.files.reuse_title") => Some("استفاده دوباره از فایل‌های پذیرفته‌شده"),
        (Locale::En, "submission.files.reuse_help") => Some("Select files to include in this new attempt. Previous accepted work stays unchanged."),
        (Locale::Fa, "submission.files.reuse_help") => Some("فایل‌های موردنظر برای ارسال جدید را انتخاب کنید. ارسال‌های پذیرفته‌شده قبلی بدون تغییر می‌مانند."),
        (Locale::En, "submission.files.title") => Some("Files"),
        (Locale::Fa, "submission.files.title") => Some("فایل‌ها"),
        (Locale::En, "submission.files.error") => Some("Unable to upload files. Check the formats and limits, then retry. Your text is preserved."),
        (Locale::Fa, "submission.files.error") => Some("بارگذاری فایل‌ها ممکن نشد. قالب و محدودیت‌ها را بررسی و دوباره تلاش کنید. متن شما حفظ شده است."),
        (Locale::En, "submission.files.pending") => Some("Not uploaded"),
        (Locale::Fa, "submission.files.pending") => Some("بارگذاری نشده"),
        (Locale::En, "submission.files.ready") => Some("Uploaded; not submitted"),
        (Locale::Fa, "submission.files.ready") => Some("بارگذاری شده؛ هنوز ارسال نشده"),
        (Locale::En, "submission.files.submitted") => Some("Submitted original"),
        (Locale::Fa, "submission.files.submitted") => Some("اصل فایل ارسال‌شده"),
        (Locale::En, "submission.files.remove") => Some("Remove file"),
        (Locale::Fa, "submission.files.remove") => Some("حذف فایل"),
        (Locale::En, "submission.files.limits") => Some("PDF, JPG or PNG. Up to 5 files; 10 MiB per file and 25 MiB in total."),
        (Locale::Fa, "submission.files.limits") => Some("PDF، JPG یا PNG. حداکثر ۵ فایل؛ هر فایل ۱۰ مِبی‌بایت (MiB) و مجموع فایل‌ها ۲۵ مِبی‌بایت."),
        (Locale::En, "submission.files.choose") => Some("Choose files"),
        (Locale::Fa, "submission.files.choose") => Some("انتخاب فایل‌ها"),
        (Locale::En, "submission.files.upload_selected") => Some("Upload selected files"),
        (Locale::Fa, "submission.files.upload_selected") => Some("بارگذاری فایل‌های انتخاب‌شده"),
        (Locale::En, "submission.files.selected") => Some("Selected — not uploaded"),
        (Locale::Fa, "submission.files.selected") => Some("انتخاب شده؛ هنوز بارگذاری نشده"),
        (Locale::En, "submission.files.checking") => Some("Checking file…"),
        (Locale::Fa, "submission.files.checking") => Some("در حال بررسی فایل…"),
        (Locale::En, "submission.files.transferring") => Some("Uploading and verifying…"),
        (Locale::Fa, "submission.files.transferring") => Some("در حال بارگذاری و اعتبارسنجی…"),
        (Locale::En, "submission.files.failed") => Some("Upload not confirmed — retry or remove"),
        (Locale::Fa, "submission.files.failed") => Some("بارگذاری تأیید نشد؛ دوباره تلاش کنید یا فایل را حذف کنید"),
        (Locale::En, "submission.files.retry_one") => Some("Retry this file"),
        (Locale::Fa, "submission.files.retry_one") => Some("تلاش دوباره این فایل"),
        (Locale::En, "submission.files.verified_count") => Some("Verified files"),
        (Locale::Fa, "submission.files.verified_count") => Some("فایل‌های تأییدشده"),
        (Locale::En, "submission.files.refreshing") => Some("Checking saved files…"),
        (Locale::Fa, "submission.files.refreshing") => Some("در حال بررسی فایل‌های ذخیره‌شده…"),
        (Locale::En, "student.assignments.composer_busy") => Some("An operation is in progress. Please keep this window open."),
        (Locale::Fa, "student.assignments.composer_busy") => Some("عملیات در حال انجام است. این پنجره را باز نگه دارید."),
        (Locale::En, "student.assignments.composer_review_latest") => Some("Review the latest accepted work before starting again."),
        (Locale::Fa, "student.assignments.composer_review_latest") => Some("پیش از شروع دوباره، آخرین ارسال پذیرفته‌شده را بررسی کنید."),
        (Locale::En, "student.assignments.composer_ineligible") => Some("This assignment cannot accept another submission right now."),
        (Locale::Fa, "student.assignments.composer_ineligible") => Some("اکنون امکان ارسال دوباره این تکلیف وجود ندارد."),
        (Locale::En, "student.assignments.composer_sent") => Some("Sent!"),
        (Locale::Fa, "student.assignments.composer_sent") => Some("ارسال شد!"),
        (Locale::En, "student.assignments.composer_received") => Some("Your teacher can now review your work."),
        (Locale::Fa, "student.assignments.composer_received") => Some("معلم می‌تواند کار شما را بررسی کند."),
        (Locale::En, "student.assignments.composer_answer") => Some("Your answer"),
        (Locale::Fa, "student.assignments.composer_answer") => Some("پاسخ شما"),
        (Locale::En, "student.assignments.composer_files") => Some("Add files"),
        (Locale::Fa, "student.assignments.composer_files") => Some("افزودن فایل"),
        (Locale::En, "student.assignments.composer_review") => Some("Review and send"),
        (Locale::Fa, "student.assignments.composer_review") => Some("بررسی و ارسال"),
        (Locale::En, "student.assignments.composer_retry") => Some("Retry the same submission"),
        (Locale::Fa, "student.assignments.composer_retry") => Some("تلاش دوباره برای همان ارسال"),
        (Locale::En, "submission.files.incomplete_saved") => Some("This unfinished file was saved before verification. Remove it before selecting the original again."),
        (Locale::Fa, "submission.files.incomplete_saved") => Some("این فایل پیش از اعتبارسنجی ناتمام مانده است. آن را حذف کنید و سپس فایل اصلی را دوباره انتخاب کنید."),
        (Locale::En, "student.assignments.composer_optional_answer") => Some("Write your answer or add at least one verified file. You can also do both."),
        (Locale::Fa, "student.assignments.composer_optional_answer") => Some("پاسخ خود را بنویسید یا دست‌کم یک فایل تأییدشده اضافه کنید. هر دو نیز امکان‌پذیر است."),
        (Locale::En, "submission.files.processing_file") => Some("Processing file"),
        (Locale::Fa, "submission.files.processing_file") => Some("در حال پردازش فایل"),
        (Locale::En, "student.assignments.composer_late") => Some("The due date has passed. This will be a late submission."),
        (Locale::Fa, "student.assignments.composer_late") => Some("مهلت تکلیف گذشته است. این ارسال با تأخیر ثبت می‌شود."),
        (Locale::En, "student.assignments.composer_last_attempt") => Some("This is your last available attempt. Review your work before sending."),
        (Locale::Fa, "student.assignments.composer_last_attempt") => Some("این آخرین فرصت ارسال شماست. پیش از ارسال، کار خود را بررسی کنید."),
        (Locale::En, "student.assignments.composer_invalid_work") => Some("Your answer was not accepted. Shorten or correct it and try again; your draft is preserved."),
        (Locale::Fa, "student.assignments.composer_invalid_work") => Some("پاسخ شما پذیرفته نشد. آن را کوتاه یا اصلاح کنید و دوباره تلاش کنید؛ پیش‌نویس شما حفظ شده است."),
        (Locale::En, "submission.files.add") => Some("Add files"),
        (Locale::Fa, "submission.files.add") => Some("افزودن فایل‌ها"),
        (Locale::En, "submission.files.upload_retry") => Some("Upload / retry files"),
        (Locale::Fa, "submission.files.upload_retry") => Some("بارگذاری / تلاش مجدد فایل‌ها"),
        (Locale::En, "submission.files.upload_before_submit") => Some("Upload or remove selected files before submitting your work."),
        (Locale::Fa, "submission.files.upload_before_submit") => Some("پیش از ارسال تکلیف، فایل‌های انتخاب‌شده را بارگذاری یا حذف کنید."),
        (Locale::En, "submission.files.working") => Some("Processing files…"),
        (Locale::Fa, "submission.files.working") => Some("در حال پردازش فایل‌ها…"),
        (Locale::En, "submission.files.download") => Some("Download original"),
        (Locale::Fa, "submission.files.download") => Some("دریافت اصل فایل"),
        (Locale::En, "submission.files.download_error") => Some("This file could not be downloaded. Please retry."),
        (Locale::Fa, "submission.files.download_error") => Some("دریافت این فایل ممکن نشد. دوباره تلاش کنید."),
        (Locale::En, "submission.files.discard") => Some("Discard your unsaved text and leave? Uploaded files remain available."),
        (Locale::Fa, "submission.files.discard") => Some("متن ذخیره‌نشده حذف شود و خارج شوید؟ فایل‌های بارگذاری‌شده باقی می‌مانند."),

        (Locale::En, "student.dashboard.intro") => {
            Some("Start with work that needs attention, then review your classes and grades.")
        }
        (Locale::Fa, "student.dashboard.intro") => {
            Some("ابتدا کارهایی را ببینید که نیاز به اقدام دارند، سپس کلاس‌ها و نمره‌های خود را مرور کنید.")
        }
        (Locale::En, "student.dashboard.view_all") => Some("View all"),
        (Locale::Fa, "student.dashboard.view_all") => Some("مشاهده همه"),
        (Locale::En, "student.dashboard.loading_assignments") => Some("Loading assignments…"),
        (Locale::Fa, "student.dashboard.loading_assignments") => {
            Some("در حال بارگذاری تکلیف‌ها…")
        }
        (Locale::En, "student.dashboard.assignments_load_error") => {
            Some("Unable to load assignments.")
        }
        (Locale::Fa, "student.dashboard.assignments_load_error") => {
            Some("بارگذاری تکلیف‌ها ناموفق بود.")
        }
        (Locale::En, "student.dashboard.loading_classes") => Some("Loading classes…"),
        (Locale::Fa, "student.dashboard.loading_classes") => Some("در حال بارگذاری کلاس‌ها…"),
        (Locale::En, "student.dashboard.classes_load_error") => Some("Unable to load classes."),
        (Locale::Fa, "student.dashboard.classes_load_error") => {
            Some("بارگذاری کلاس‌ها ناموفق بود.")
        }
        (Locale::En, "student.dashboard.no_upcoming_assignments") => {
            Some("No upcoming assignments.")
        }
        (Locale::Fa, "student.dashboard.no_upcoming_assignments") => {
            Some("تکلیف آینده‌ای وجود ندارد.")
        }

        (Locale::En, "student.today.workspace") => Some("Student workspace"),
        (Locale::Fa, "student.today.workspace") => Some("فضای دانش‌آموز"),
        (Locale::En, "student.today.title") => Some("Today"),
        (Locale::Fa, "student.today.title") => Some("امروز"),
        (Locale::En, "student.today.intro") => Some("See what to work on next and check what you’ve sent."),
        (Locale::Fa, "student.today.intro") => Some("کار بعدی‌ات را پیدا کن و تکلیف‌هایی را که فرستاده‌ای ببین."),
        (Locale::En, "student.today.up_next") => Some("Up next"),
        (Locale::Fa, "student.today.up_next") => Some("کار بعدی"),
        (Locale::En, "student.today.open_assignment") => Some("Open assignment"),
        (Locale::Fa, "student.today.open_assignment") => Some("باز کردن تکلیف"),
        (Locale::En, "student.today.caught_up") => Some("Nothing needs your attention"),
        (Locale::Fa, "student.today.caught_up") => Some("فعلاً کاری برای انجام نداری"),
        (Locale::En, "student.today.caught_up_detail") => Some("You’re all caught up on assigned work."),
        (Locale::Fa, "student.today.caught_up_detail") => Some("همهٔ تکلیف‌های فعلی را انجام داده‌ای."),
        (Locale::En, "student.today.more_work") => Some("More to do"),
        (Locale::Fa, "student.today.more_work") => Some("کارهای دیگر"),
        (Locale::En, "student.today.all_assignments") => Some("All assignments"),
        (Locale::Fa, "student.today.all_assignments") => Some("همهٔ تکلیف‌ها"),
        (Locale::En, "student.today.no_more_work") => Some("No other assignments to work on."),
        (Locale::Fa, "student.today.no_more_work") => Some("تکلیف دیگری برای انجام نیست."),
        (Locale::En, "student.today.waiting") => Some("Waiting for feedback"),
        (Locale::Fa, "student.today.waiting") => Some("در انتظار بازخورد"),
        (Locale::En, "student.today.no_waiting") => Some("No submissions waiting for feedback."),
        (Locale::Fa, "student.today.no_waiting") => Some("هیچ تکلیف ارسالی در انتظار بازخورد نیست."),
        (Locale::En, "student.today.feedback") => Some("Feedback and grades"),
        (Locale::Fa, "student.today.feedback") => Some("بازخورد و نمره‌ها"),
        (Locale::En, "student.today.no_feedback") => Some("No graded assignments yet."),
        (Locale::Fa, "student.today.no_feedback") => Some("هنوز تکلیفی نمره‌گذاری نشده است."),
        (Locale::En, "student.today.all_grades") => Some("All grades"),
        (Locale::Fa, "student.today.all_grades") => Some("همهٔ نمره‌ها"),
        (Locale::En, "student.today.all_classes") => Some("All classes"),
        (Locale::Fa, "student.today.all_classes") => Some("همهٔ کلاس‌ها"),
        (Locale::En, "student.today.open_receipt") => Some("View submission"),
        (Locale::Fa, "student.today.open_receipt") => Some("دیدن تکلیف ارسالی"),
        (Locale::En, "student.today.open_feedback") => Some("View feedback"),
        (Locale::Fa, "student.today.open_feedback") => Some("دیدن بازخورد"),

        (Locale::En, "student.assignments.filter_all") => Some("All"),
        (Locale::Fa, "student.assignments.filter_all") => Some("همه"),
        (Locale::En, "student.assignments.filter_pending") => Some("Pending"),
        (Locale::Fa, "student.assignments.filter_pending") => Some("در انتظار"),
        (Locale::En, "student.assignments.filter_overdue") => Some("Overdue"),
        (Locale::Fa, "student.assignments.filter_overdue") => Some("عقب‌افتاده"),
        (Locale::En, "student.assignments.filter_submitted") => Some("Submitted"),
        (Locale::Fa, "student.assignments.filter_submitted") => Some("ارسال‌شده"),
        (Locale::En, "student.assignments.filter_graded") => Some("Graded"),
        (Locale::Fa, "student.assignments.filter_graded") => Some("نمره‌گذاری‌شده"),
        (Locale::En, "student.assignments.load_error") => Some("Assignments could not be loaded."),
        (Locale::Fa, "student.assignments.load_error") => Some("بارگذاری تکلیف‌ها ممکن نشد."),
        (Locale::En, "student.assignments.try_again") => Some("Try again"),
        (Locale::Fa, "student.assignments.try_again") => Some("دوباره تلاش کنید"),
        (Locale::En, "student.assignments.empty_title") => Some("No assignments yet"),
        (Locale::Fa, "student.assignments.empty_title") => Some("هنوز تکلیفی وجود ندارد"),
        (Locale::En, "student.assignments.empty_description") => {
            Some("Published work from your enrolled classes will appear here.")
        }
        (Locale::Fa, "student.assignments.empty_description") => {
            Some("تکلیف‌های منتشرشده کلاس‌هایی که در آن‌ها ثبت‌نام کرده‌اید اینجا نمایش داده می‌شوند.")
        }
        (Locale::En, "student.assignments.no_filter_matches") => {
            Some("No assignments match this filter.")
        }
        (Locale::Fa, "student.assignments.no_filter_matches") => {
            Some("هیچ تکلیفی با این فیلتر مطابقت ندارد.")
        }
        (Locale::En, "student.assignments.clear_filter") => Some("Clear filter"),
        (Locale::Fa, "student.assignments.clear_filter") => Some("پاک کردن فیلتر"),
        (Locale::En, "student.assignments.points_label") => Some("points"),
        (Locale::Fa, "student.assignments.points_label") => Some("امتیاز"),
        (Locale::En, "student.assignments.points_unspecified") => Some("Points not specified"),
        (Locale::Fa, "student.assignments.points_unspecified") => Some("امتیاز مشخص نشده است"),
        (Locale::En, "student.assignments.due_label") => Some("Due"),
        (Locale::Fa, "student.assignments.due_label") => Some("مهلت"),
        (Locale::En, "student.assignments.grade_label") => Some("Grade"),
        (Locale::Fa, "student.assignments.grade_label") => Some("نمره"),
        (Locale::En, "student.assignments.action_start") => Some("Start assignment"),
        (Locale::Fa, "student.assignments.action_start") => Some("شروع تکلیف"),
        (Locale::En, "student.assignments.action_late") => Some("Submit late"),
        (Locale::Fa, "student.assignments.action_late") => Some("ارسال با تأخیر"),
        (Locale::En, "student.assignments.action_submission") => Some("View submitted work"),
        (Locale::Fa, "student.assignments.action_submission") => Some("مشاهده کار ارسال‌شده"),
        (Locale::En, "student.assignments.action_feedback") => Some("View feedback"),
        (Locale::Fa, "student.assignments.action_feedback") => Some("مشاهده بازخورد"),
        (Locale::En, "student.assignments.details_title") => Some("Assignment details"),
        (Locale::Fa, "student.assignments.details_title") => Some("جزئیات تکلیف"),
        (Locale::En, "student.assignments.last_checked") => Some("Last checked"),
        (Locale::Fa, "student.assignments.last_checked") => Some("آخرین بررسی"),
        (Locale::En, "student.assignments.details_loading") => Some("Loading assignment…"),
        (Locale::Fa, "student.assignments.details_loading") => Some("در حال بارگذاری تکلیف…"),
        (Locale::En, "student.assignments.details_load_error") => {
            Some("The assignment could not be loaded.")
        }
        (Locale::Fa, "student.assignments.details_load_error") => {
            Some("بارگذاری تکلیف ممکن نشد.")
        }
        (Locale::En, "student.assignments.details_unavailable") => {
            Some("This assignment is no longer available.")
        }
        (Locale::Fa, "student.assignments.details_unavailable") => {
            Some("این تکلیف دیگر در دسترس نیست.")
        }
        (Locale::En, "student.assignments.personalization_preparing_title") => Some("Your assignment is being prepared"),
        (Locale::Fa, "student.assignments.personalization_preparing_title") => Some("تکلیف شما در حال آماده‌سازی است"),
        (Locale::En, "student.assignments.personalization_preparing_body") => Some("Personalized instructions are still being generated. The original teacher text is not shown as personalized content."),
        (Locale::Fa, "student.assignments.personalization_preparing_body") => Some("دستورالعمل شخصی‌سازی‌شده هنوز در حال تولید است. متن اصلی معلم به‌عنوان محتوای شخصی‌سازی‌شده نمایش داده نمی‌شود."),
        (Locale::En, "student.assignments.personalization_unavailable_title") => Some("Personalized assignment is temporarily unavailable"),
        (Locale::Fa, "student.assignments.personalization_unavailable_title") => Some("تکلیف شخصی‌سازی‌شده فعلاً در دسترس نیست"),
        (Locale::En, "student.assignments.personalization_unavailable_body") => Some("The personalization job needs attention. Your platform administrator can retry it."),
        (Locale::Fa, "student.assignments.personalization_unavailable_body") => Some("کار شخصی‌سازی نیازمند بررسی است. مدیر سامانه می‌تواند آن را دوباره اجرا کند."),
        (Locale::En, "student.assignments.personalization_fallback_title") => Some("Original assignment shown by school policy"),
        (Locale::Fa, "student.assignments.personalization_fallback_title") => Some("نمایش نسخه اصلی طبق سیاست مدرسه"),
        (Locale::En, "student.assignments.personalization_fallback_body") => Some("Personalization is not ready, and your school's policy allows the original assignment to be used as a fallback."),
        (Locale::Fa, "student.assignments.personalization_fallback_body") => Some("شخصی‌سازی آماده نیست و سیاست مدرسه اجازه می‌دهد نسخه اصلی تکلیف به‌صورت جایگزین نمایش داده شود."),
        (Locale::En, "student.assignments.personalized_ready") => Some("Personalized for you"),
        (Locale::Fa, "student.assignments.personalized_ready") => Some("شخصی‌سازی‌شده برای شما"),
        (Locale::En, "student.assignments.status_label") => Some("Status"),
        (Locale::Fa, "student.assignments.status_label") => Some("وضعیت"),
        (Locale::En, "student.assignments.no_written_feedback") => {
            Some("Your teacher has not added written feedback.")
        }
        (Locale::Fa, "student.assignments.no_written_feedback") => {
            Some("معلم شما هنوز بازخورد نوشتاری اضافه نکرده است.")
        }
        (Locale::En, "student.assignments.feedback_unavailable") => {
            Some("Feedback is not available yet.")
        }
        (Locale::Fa, "student.assignments.feedback_unavailable") => {
            Some("بازخورد هنوز در دسترس نیست.")
        }
        (Locale::En, "student.assignments.feedback_loading") => Some("Loading feedback…"),
        (Locale::Fa, "student.assignments.feedback_loading") => Some("در حال بارگذاری بازخورد…"),
        (Locale::En, "student.assignments.open_submission") => Some("Open my submission"),
        (Locale::Fa, "student.assignments.open_submission") => Some("باز کردن ارسال من"),
        (Locale::En, "student.assignments.work_title") => Some("My submission"),
        (Locale::Fa, "student.assignments.work_title") => Some("ارسال من"),
        (Locale::En, "student.assignments.enter_work") => {
            Some("Enter your work before submitting.")
        }
        (Locale::Fa, "student.assignments.enter_work") => {
            Some("پیش از ارسال، پاسخ خود را وارد کنید.")
        }
        (Locale::En, "student.assignments.save_failed") => {
            Some("Your work was not saved. The text is still here; try again.")
        }
        (Locale::Fa, "student.assignments.save_failed") => {
            Some("کار شما ذخیره نشد. متن همچنان اینجاست؛ دوباره تلاش کنید.")
        }
        (Locale::En, "student.assignments.saved_work_loading") => Some("Loading saved work…"),
        (Locale::Fa, "student.assignments.saved_work_loading") => {
            Some("در حال بارگذاری کار ذخیره‌شده…")
        }
        (Locale::En, "student.assignments.saved_work_load_error") => Some(
            "Saved work could not be loaded. Refresh before overwriting if you previously submitted.",
        ),
        (Locale::Fa, "student.assignments.saved_work_load_error") => Some(
            "کار ذخیره‌شده بارگذاری نشد. اگر قبلاً ارسال کرده‌اید، پیش از جایگزینی صفحه را تازه‌سازی کنید.",
        ),
        (Locale::En, "student.assignments.submitting") => Some("Submitting…"),
        (Locale::Fa, "student.assignments.submitting") => Some("در حال ارسال…"),
        (Locale::En, "student.assignments.submit_work") => Some("Send assignment"),
        (Locale::Fa, "student.assignments.submit_work") => Some("ارسال تکلیف"),

        (Locale::En, "student.grades.recorded_title") => Some("Recorded grades"),
        (Locale::Fa, "student.grades.recorded_title") => Some("نمره‌های ثبت‌شده"),
        (Locale::En, "student.grades.recorded_description") => {
            Some("Grades recorded by your teachers appear here.")
        }
        (Locale::Fa, "student.grades.recorded_description") => {
            Some("نمره‌هایی که معلمان شما ثبت کرده‌اند اینجا نمایش داده می‌شوند.")
        }
        (Locale::En, "student.grades.load_error") => Some("Unable to load grades."),
        (Locale::Fa, "student.grades.load_error") => Some("بارگذاری نمره‌ها ممکن نشد."),
        (Locale::En, "student.grades.detail_load_error") => {
            Some("Unable to load recorded grades.")
        }
        (Locale::Fa, "student.grades.detail_load_error") => {
            Some("بارگذاری نمره‌های ثبت‌شده ممکن نشد.")
        }

        (Locale::En, "student.classes.load_error") => Some("Classes could not be loaded."),
        (Locale::Fa, "student.classes.load_error") => Some("بارگذاری کلاس‌ها ممکن نشد."),
        (Locale::En, "student.classes.tasks_load_error") => {
            Some("Class assignments could not be loaded.")
        }
        (Locale::Fa, "student.classes.tasks_load_error") => {
            Some("بارگذاری تکلیف‌های کلاس ممکن نشد.")
        }
        (Locale::En, "student.classes.grades_load_error") => {
            Some("Class grades could not be loaded.")
        }
        (Locale::Fa, "student.classes.grades_load_error") => {
            Some("بارگذاری نمره‌های کلاس ممکن نشد.")
        }
        (Locale::En, "student.classes.materials_load_error") => {
            Some("Class materials could not be loaded.")
        }
        (Locale::Fa, "student.classes.materials_load_error") => {
            Some("بارگذاری منابع کلاس ممکن نشد.")
        }
        (Locale::En, "student.assignments.submit_unconfirmed") => Some("We could not confirm the submission. Your text is still here. Retry the same submission or close and review your accepted work."),
        (Locale::Fa, "student.assignments.submit_unconfirmed") => Some("تأیید ارسال ممکن نشد. متن شما همچنان اینجاست. همان ارسال را دوباره امتحان کنید یا پنجره را ببندید و ارسال پذیرفته‌شده را بررسی کنید."),
        (Locale::En, "student.assignments.submit_conflict") => Some("The accepted submission has changed. Your text is still here. Close and review the latest accepted work before starting again."),
        (Locale::Fa, "student.assignments.submit_conflict") => Some("ارسال پذیرفته‌شده تغییر کرده است. متن شما همچنان اینجاست. پیش از شروع دوباره، پنجره را ببندید و آخرین ارسال را بررسی کنید."),
        (Locale::En, "student.assignments.accepted_at") => Some("Accepted at"),
        (Locale::Fa, "student.assignments.accepted_at") => Some("زمان پذیرش"),
        (Locale::En, "student.assignments.accepted_file_count") => Some("Accepted originals"),
        (Locale::Fa, "student.assignments.accepted_file_count") => Some("تعداد فایل‌های پذیرفته‌شده"),
        (Locale::En, "student.assignments.milestone_title") => Some("Assignment milestones"),
        (Locale::Fa, "student.assignments.milestone_title") => Some("مراحل تکلیف"),
        (Locale::En, "student.assignments.milestone_sent") => Some("Your work sent"),
        (Locale::Fa, "student.assignments.milestone_sent") => Some("ارسال کار شما"),
        (Locale::En, "student.assignments.milestone_review") => Some("Teacher review"),
        (Locale::Fa, "student.assignments.milestone_review") => Some("بررسی معلم"),
        (Locale::En, "student.assignments.milestone_feedback") => Some("Feedback ready"),
        (Locale::Fa, "student.assignments.milestone_feedback") => Some("آماده شدن بازخورد"),
        (Locale::En, "student.assignments.milestone_complete") => Some("Complete"),
        (Locale::Fa, "student.assignments.milestone_complete") => Some("انجام شد"),
        (Locale::En, "student.assignments.milestone_waiting") => Some("Awaiting teacher review"),
        (Locale::Fa, "student.assignments.milestone_waiting") => Some("در انتظار بررسی معلم"),
        (Locale::En, "student.assignments.milestone_not_sent") => Some("Not sent yet"),
        (Locale::Fa, "student.assignments.milestone_not_sent") => Some("هنوز ارسال نشده"),
        (Locale::En, "student.assignments.milestone_upcoming") => Some("Upcoming"),
        (Locale::Fa, "student.assignments.milestone_upcoming") => Some("مرحله بعد"),
        (Locale::En, "student.assignments.receipt_read_only") => Some("Accepted work is read-only. A new attempt does not replace it until accepted."),
        (Locale::Fa, "student.assignments.receipt_read_only") => Some("کار پذیرفته‌شده فقط خواندنی است. ارسال جدید تنها پس از پذیرش جایگزین آن می‌شود."),
        (Locale::En, "student.assignments.receipt_load_error") => Some("Could not load the accepted work. Refresh to check the latest status."),
        (Locale::Fa, "student.assignments.receipt_load_error") => Some("بارگیری کار پذیرفته‌شده ممکن نشد. برای بررسی آخرین وضعیت تازه‌سازی کنید."),
        (Locale::En, "student.assignments.due_passed") => Some("The due date has passed."),
        (Locale::Fa, "student.assignments.due_passed") => Some("مهلت تکلیف گذشته است."),
        (Locale::En, "student.assignments.receipt_check_required") => Some("Check the latest accepted work before starting another attempt."),
        (Locale::Fa, "student.assignments.receipt_check_required") => Some("پیش از ارسال دوباره، آخرین کار پذیرفته‌شده را بررسی کنید."),
        (Locale::En, "student.assignments.accepted_work") => Some("Latest accepted submission"),
        (Locale::Fa, "student.assignments.accepted_work") => Some("آخرین ارسال پذیرفته‌شده"),
        (Locale::En, "student.assignments.attempt_number") => Some("Attempt number"),
        (Locale::Fa, "student.assignments.attempt_number") => Some("شماره ارسال"),
        (Locale::En, "student.assignments.attempts_used") => Some("Attempts used / allowed"),
        (Locale::Fa, "student.assignments.attempts_used") => Some("دفعات استفاده‌شده / مجاز"),
        (Locale::En, "student.assignments.attempts_remaining") => Some("Attempts remaining"),
        (Locale::Fa, "student.assignments.attempts_remaining") => Some("دفعات باقی‌مانده"),
        (Locale::En, "student.assignments.start_next_attempt") => Some("Submit a new attempt"),
        (Locale::Fa, "student.assignments.start_next_attempt") => Some("ارسال دوباره"),
        (Locale::En, "student.assignments.graded_locked") => Some("This assignment is graded and cannot be submitted again."),
        (Locale::Fa, "student.assignments.graded_locked") => Some("این تکلیف نمره‌گذاری شده و امکان ارسال دوباره ندارد."),
        (Locale::En, "student.assignments.attempt_limit_reached") => Some("No submission attempts remain. Your accepted work is preserved."),
        (Locale::Fa, "student.assignments.attempt_limit_reached") => Some("فرصت ارسال دیگری باقی نمانده است. تکلیف پذیرفته‌شده شما حفظ می‌شود."),
        (Locale::En, "student.assignments.eligibility_error") => Some("Unable to check submission eligibility. Try again before submitting."),
        (Locale::Fa, "student.assignments.eligibility_error") => Some("بررسی امکان ارسال ممکن نشد. پیش از ارسال دوباره تلاش کنید."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANONICAL_KEYS: &[&str] = &[
        "submission.files.choose",
        "submission.files.upload_selected",
        "submission.files.selected",
        "submission.files.checking",
        "submission.files.transferring",
        "submission.files.failed",
        "submission.files.retry_one",
        "submission.files.verified_count",
        "submission.files.refreshing",
        "student.assignments.composer_busy",
        "student.assignments.composer_review_latest",
        "student.assignments.composer_ineligible",
        "student.assignments.composer_sent",
        "student.assignments.composer_received",
        "student.assignments.composer_answer",
        "student.assignments.composer_files",
        "student.assignments.composer_review",
        "student.assignments.composer_retry",
        "submission.files.incomplete_saved",
        "student.assignments.composer_optional_answer",
        "submission.files.processing_file",
        "student.assignments.composer_late",
        "student.assignments.composer_last_attempt",
        "student.assignments.composer_invalid_work",
        "submission.files.add",
        "submission.files.discard",
        "submission.files.download",
        "submission.files.download_error",
        "submission.files.error",
        "submission.files.limits",
        "submission.files.pending",
        "submission.files.ready",
        "submission.files.remove",
        "submission.files.submitted",
        "submission.files.title",
        "submission.files.upload_before_submit",
        "submission.files.upload_retry",
        "submission.files.working",
        "student.today.workspace",
        "student.today.title",
        "student.today.intro",
        "student.today.up_next",
        "student.today.open_assignment",
        "student.today.caught_up",
        "student.today.caught_up_detail",
        "student.today.more_work",
        "student.today.all_assignments",
        "student.today.no_more_work",
        "student.today.waiting",
        "student.today.no_waiting",
        "student.today.feedback",
        "student.today.no_feedback",
        "student.today.all_grades",
        "student.today.all_classes",
        "student.today.open_receipt",
        "student.today.open_feedback",
        "student.dashboard.intro",
        "student.dashboard.view_all",
        "student.dashboard.loading_assignments",
        "student.dashboard.assignments_load_error",
        "student.dashboard.loading_classes",
        "student.dashboard.classes_load_error",
        "student.dashboard.no_upcoming_assignments",
        "student.assignments.filter_all",
        "student.assignments.filter_pending",
        "student.assignments.filter_overdue",
        "student.assignments.filter_submitted",
        "student.assignments.filter_graded",
        "student.assignments.load_error",
        "student.assignments.try_again",
        "student.assignments.empty_title",
        "student.assignments.empty_description",
        "student.assignments.no_filter_matches",
        "student.assignments.clear_filter",
        "student.assignments.points_label",
        "student.assignments.points_unspecified",
        "student.assignments.due_label",
        "student.assignments.grade_label",
        "student.assignments.action_start",
        "student.assignments.action_late",
        "student.assignments.action_submission",
        "student.assignments.action_feedback",
        "student.assignments.details_title",
        "student.assignments.last_checked",
        "student.assignments.details_loading",
        "student.assignments.details_load_error",
        "student.assignments.details_unavailable",
        "student.assignments.personalization_preparing_title",
        "student.assignments.personalization_preparing_body",
        "student.assignments.personalization_unavailable_title",
        "student.assignments.personalization_unavailable_body",
        "student.assignments.personalization_fallback_title",
        "student.assignments.personalization_fallback_body",
        "student.assignments.personalized_ready",
        "student.assignments.status_label",
        "student.assignments.no_written_feedback",
        "student.assignments.feedback_unavailable",
        "student.assignments.feedback_loading",
        "student.assignments.open_submission",
        "student.assignments.work_title",
        "student.assignments.enter_work",
        "student.assignments.save_failed",
        "student.assignments.saved_work_loading",
        "student.assignments.saved_work_load_error",
        "student.assignments.submitting",
        "student.assignments.submit_work",
        "student.assignments.submit_unconfirmed",
        "student.assignments.submit_conflict",
        "student.assignments.accepted_at",
        "student.assignments.accepted_file_count",
        "student.assignments.milestone_title",
        "student.assignments.milestone_sent",
        "student.assignments.milestone_review",
        "student.assignments.milestone_feedback",
        "student.assignments.milestone_complete",
        "student.assignments.milestone_waiting",
        "student.assignments.milestone_not_sent",
        "student.assignments.milestone_upcoming",
        "student.assignments.receipt_read_only",
        "student.assignments.receipt_load_error",
        "student.assignments.due_passed",
        "student.assignments.receipt_check_required",
        "student.assignments.accepted_work",
        "student.assignments.attempt_number",
        "student.assignments.attempts_used",
        "student.assignments.attempts_remaining",
        "student.assignments.start_next_attempt",
        "student.assignments.graded_locked",
        "student.assignments.attempt_limit_reached",
        "student.assignments.eligibility_error",
        "student.grades.recorded_title",
        "student.grades.recorded_description",
        "student.grades.load_error",
        "student.grades.detail_load_error",
        "student.classes.load_error",
        "student.classes.tasks_load_error",
        "student.classes.grades_load_error",
        "student.classes.materials_load_error",
    ];

    #[test]
    fn canonical_student_copy_has_english_and_farsi_parity() {
        for key in CANONICAL_KEYS {
            for locale in [Locale::En, Locale::Fa] {
                let translated = student_translation(key, locale);
                assert!(
                    translated.is_some(),
                    "missing {locale:?} translation for {key}"
                );
                assert_ne!(translated, Some(*key), "raw key fallback for {key}");
            }
        }
    }
}
