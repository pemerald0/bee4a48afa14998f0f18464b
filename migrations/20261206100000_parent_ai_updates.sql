-- Match the existing controlled, RLS-bypassing migration identity used
-- for exact relationship helpers. Runtime app roles remain NOBYPASSRLS.
DO $controlled_owner$
BEGIN
    IF NOT EXISTS (
        SELECT FROM pg_catalog.pg_roles
        WHERE rolname = current_user AND (rolbypassrls OR rolsuper)
    ) THEN
        RAISE EXCEPTION 'parent update migration requires the controlled RLS-bypassing migration identity';
    END IF;
END $controlled_owner$;

-- Parent AI updates are off by default. School configuration and a separate,
-- revocable authorization for each current parent/child relationship are required.
CREATE TABLE IF NOT EXISTS public.parent_update_schedules (
    school_id uuid PRIMARY KEY REFERENCES public.schools(id) ON DELETE CASCADE,
    enabled boolean NOT NULL DEFAULT false,
    interval_days integer NOT NULL CHECK (interval_days BETWEEN 1 AND 30),
    prompt text NOT NULL CHECK (char_length(prompt) <= 800 AND (NOT enabled OR btrim(prompt) <> '')),
    revision uuid NOT NULL DEFAULT gen_random_uuid(),
    changed_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS public.parent_update_subscriptions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    school_id uuid NOT NULL REFERENCES public.schools(id) ON DELETE CASCADE,
    parent_id uuid NOT NULL REFERENCES public.users(id) ON DELETE CASCADE,
    child_id uuid NOT NULL REFERENCES public.students(id) ON DELETE CASCADE,
    enabled boolean NOT NULL DEFAULT false,
    locale text NOT NULL CHECK (locale IN ('en', 'fa')),
    changed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    last_completed_at timestamptz,
    available_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    attempt integer NOT NULL DEFAULT 0 CHECK (attempt BETWEEN 0 AND 3),
    lease_token uuid,
    lease_owner uuid,
    lease_until timestamptz,
    schedule_revision uuid,
    UNIQUE (school_id, parent_id, child_id),
    CHECK ((lease_token IS NULL) = (lease_owner IS NULL) AND (lease_token IS NULL) = (lease_until IS NULL))
);
CREATE INDEX IF NOT EXISTS parent_update_queue_idx
    ON public.parent_update_subscriptions (available_at, id) WHERE enabled;

CREATE TABLE IF NOT EXISTS public.parent_update_messages (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES public.schools(id) ON DELETE CASCADE,
    parent_id uuid NOT NULL REFERENCES public.users(id) ON DELETE CASCADE,
    child_id uuid NOT NULL REFERENCES public.students(id) ON DELETE CASCADE,
    answer text NOT NULL CHECK (char_length(answer) BETWEEN 1 AND 2000),
    records_consulted integer NOT NULL CHECK (records_consulted BETWEEN 0 AND 20),
    as_of timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX IF NOT EXISTS parent_update_messages_feed_idx
    ON public.parent_update_messages (school_id, parent_id, child_id, created_at DESC, id DESC);

ALTER TABLE public.parent_update_schedules ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.parent_update_schedules FORCE ROW LEVEL SECURITY;
ALTER TABLE public.parent_update_subscriptions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.parent_update_subscriptions FORCE ROW LEVEL SECURITY;
ALTER TABLE public.parent_update_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.parent_update_messages FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.parent_update_schedules, public.parent_update_subscriptions, public.parent_update_messages FROM PUBLIC;

-- Boolean-only, exact actor/relationship check; a parent cannot use it to inspect
-- another family, even if they can execute repository-owned public functions.
CREATE OR REPLACE FUNCTION public.parent_update_linked(p_school uuid, p_parent uuid, p_child uuid)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
    SELECT coalesce(
        (
            (public.get_role() = 'Parent' AND public.get_user_id() = p_parent
             AND public.get_school_id() = p_school)
            OR
            (public.get_role() = 'system_job' AND public.get_elevated_operation()
             AND public.get_user_id() IS NOT NULL AND public.get_school_id() IS NULL)
        )
        AND EXISTS (
            SELECT 1 FROM public.students child
            JOIN public.users parent_user ON parent_user.id = child.parent_id
            JOIN public.roles parent_role ON parent_role.id = parent_user.role_id
            JOIN public.users student_user ON student_user.id = child.user_id
            JOIN public.roles student_role ON student_role.id = student_user.role_id
            WHERE child.id = p_child AND child.parent_id = p_parent
              AND child.school_id = p_school AND parent_user.school_id = p_school
              AND student_user.school_id = p_school
              AND parent_user.is_active AND student_user.is_active
              AND parent_role.name::text = 'Parent' AND student_role.name::text = 'Student'
        ), false);
$$;

DROP POLICY IF EXISTS parent_update_admin_schedule ON public.parent_update_schedules;
CREATE POLICY parent_update_admin_schedule ON public.parent_update_schedules FOR ALL
USING (public.get_role() = 'PlatformAdmin') WITH CHECK (public.get_role() = 'PlatformAdmin');

DROP POLICY IF EXISTS parent_update_parent_subscription_read ON public.parent_update_subscriptions;
CREATE POLICY parent_update_parent_subscription_read ON public.parent_update_subscriptions FOR SELECT
USING (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id));

DROP POLICY IF EXISTS parent_update_parent_message_read ON public.parent_update_messages;
CREATE POLICY parent_update_parent_message_read ON public.parent_update_messages FOR SELECT
USING (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id));

-- Writes and queue metadata are only accessed through bounded routines. Do
-- not allow ordinary actors or the global worker to directly query the tables.
DROP POLICY IF EXISTS parent_update_schedule_routines ON public.parent_update_schedules;
CREATE POLICY parent_update_schedule_routines ON public.parent_update_schedules FOR SELECT

USING (current_user <> session_user AND public.get_role() IN ('Parent', 'system_job'));


DROP POLICY IF EXISTS parent_update_subscription_routines ON public.parent_update_subscriptions;
CREATE POLICY parent_update_subscription_routines ON public.parent_update_subscriptions FOR ALL
USING (current_user <> session_user AND (
    (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id))
    OR (public.get_role() = 'system_job' AND public.get_elevated_operation() AND public.get_school_id() IS NULL)
))
WITH CHECK (current_user <> session_user AND (
    (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id))
    OR (public.get_role() = 'system_job' AND public.get_elevated_operation() AND public.get_school_id() IS NULL)
));

DROP POLICY IF EXISTS parent_update_message_routine ON public.parent_update_messages;
CREATE POLICY parent_update_message_routine ON public.parent_update_messages FOR INSERT
WITH CHECK (current_user <> session_user AND public.get_role() = 'system_job'
    AND public.get_elevated_operation() AND public.get_school_id() IS NULL
    AND public.parent_update_linked(school_id, parent_id, child_id));

ALTER TABLE public.notifications DROP CONSTRAINT IF EXISTS valid_notification_type;
ALTER TABLE public.notifications ADD CONSTRAINT valid_notification_type CHECK (notification_type IN (
    'user_registered', 'class_created', 'class_updated', 'assignment_created', 'assignment_submitted',
    'report_generated', 'profile_change_requested', 'profile_change_approved',
    'profile_change_rejected', 'system_announcement', 'parent_ai_update'
));

DROP POLICY IF EXISTS parent_update_notification ON public.notifications;
CREATE POLICY parent_update_notification ON public.notifications FOR INSERT
WITH CHECK (current_user <> session_user AND public.get_role() = 'system_job'
    AND public.get_elevated_operation() AND public.get_school_id() IS NULL
    AND notification_type = 'parent_ai_update' AND resource_type = 'student'
    AND public.parent_update_linked(school_id, user_id, resource_id));

CREATE OR REPLACE FUNCTION public.parent_update_schedule_active(p_child uuid)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
    SELECT public.get_role() = 'Parent'
       AND public.parent_update_linked(public.get_school_id(), public.get_user_id(), p_child)
       AND EXISTS (
           SELECT 1 FROM public.parent_update_schedules sc
           WHERE sc.school_id = public.get_school_id() AND sc.enabled
       );
$$;

CREATE OR REPLACE FUNCTION public.set_parent_update_consent(p_child uuid, p_enabled boolean, p_locale text)
RETURNS void LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
BEGIN
    IF public.get_role() IS DISTINCT FROM 'Parent' OR NOT public.parent_update_linked(
        public.get_school_id(), public.get_user_id(), p_child
    ) THEN
        RAISE EXCEPTION 'active linked parent required' USING ERRCODE = '42501';
    END IF;
    IF p_enabled IS NULL OR p_locale IS NULL OR p_locale NOT IN ('en', 'fa') THEN
        RAISE EXCEPTION 'invalid subscription' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.parent_update_subscriptions AS sub (school_id, parent_id, child_id, enabled, locale)
    VALUES (public.get_school_id(), public.get_user_id(), p_child, p_enabled, p_locale)
    ON CONFLICT (school_id, parent_id, child_id)
    DO UPDATE SET enabled = EXCLUDED.enabled, locale = EXCLUDED.locale,
        changed_at = clock_timestamp(), available_at = clock_timestamp(), attempt = 0,
        lease_token = NULL, lease_owner = NULL, lease_until = NULL, schedule_revision = NULL
    WHERE sub.enabled IS DISTINCT FROM EXCLUDED.enabled OR sub.locale IS DISTINCT FROM EXCLUDED.locale;
END;
$$;

CREATE OR REPLACE FUNCTION edutalent_internal.require_parent_update_worker(p_worker uuid)
RETURNS void LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
BEGIN
    IF p_worker IS NULL OR p_worker = '00000000-0000-0000-0000-000000000000'::uuid
       OR public.get_role() IS DISTINCT FROM 'system_job'
       OR public.get_user_id() IS DISTINCT FROM p_worker
       OR public.get_school_id() IS NOT NULL OR NOT public.get_elevated_operation() THEN
        RAISE EXCEPTION 'bounded parent update worker required' USING ERRCODE = '42501';
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION public.claim_parent_update(p_worker uuid)
RETURNS TABLE (id uuid, school_id uuid, parent_id uuid, child_id uuid, locale text, token uuid, prompt text)
LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
BEGIN
    PERFORM edutalent_internal.require_parent_update_worker(p_worker);
    RETURN QUERY
    WITH candidate AS (
        SELECT sub.id, sc.prompt, sc.revision,
            CASE WHEN sub.schedule_revision = sc.revision THEN sub.attempt ELSE 0 END AS attempts
        FROM public.parent_update_subscriptions sub
        JOIN public.parent_update_schedules sc ON sc.school_id = sub.school_id
        WHERE sub.enabled AND sc.enabled
          AND sub.available_at <= clock_timestamp()
          AND (sub.lease_until IS NULL OR sub.lease_until <= clock_timestamp())
          AND greatest(sub.changed_at, sub.last_completed_at, sc.changed_at)
                + make_interval(days => sc.interval_days) <= clock_timestamp()
          AND public.parent_update_linked(sub.school_id, sub.parent_id, sub.child_id)
        ORDER BY sub.available_at, sub.id
        FOR UPDATE OF sub SKIP LOCKED LIMIT 1
    ), claimed AS (
        UPDATE public.parent_update_subscriptions sub
        SET lease_owner = CASE WHEN c.attempts < 3 THEN p_worker ELSE NULL END,
            lease_token = CASE WHEN c.attempts < 3 THEN gen_random_uuid() ELSE NULL END,
            lease_until = CASE WHEN c.attempts < 3 THEN clock_timestamp() + interval '2 minutes' ELSE NULL END,
            last_completed_at = CASE WHEN c.attempts >= 3 THEN clock_timestamp() ELSE sub.last_completed_at END,
            attempt = CASE WHEN c.attempts < 3 THEN c.attempts + 1 ELSE 0 END,
            schedule_revision = c.revision
        FROM candidate c WHERE sub.id = c.id
        RETURNING sub.id, sub.school_id, sub.parent_id, sub.child_id, sub.locale, sub.lease_token, c.prompt
    )
    SELECT c.id, c.school_id, c.parent_id, c.child_id, c.locale, c.lease_token, c.prompt
    FROM claimed c WHERE c.lease_token IS NOT NULL;
END;
$$;

CREATE OR REPLACE FUNCTION public.parent_update_attempt_current(p_worker uuid, p_id uuid, p_token uuid)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
BEGIN
    PERFORM edutalent_internal.require_parent_update_worker(p_worker);
    RETURN EXISTS (
        SELECT 1 FROM public.parent_update_subscriptions sub
        JOIN public.parent_update_schedules sc ON sc.school_id = sub.school_id
        WHERE sub.id = p_id AND sub.lease_owner = p_worker AND sub.lease_token = p_token
          AND sub.lease_until > clock_timestamp() AND sub.enabled AND sc.enabled
          AND sub.schedule_revision = sc.revision
          AND public.parent_update_linked(sub.school_id, sub.parent_id, sub.child_id)
    );
END;
$$;

-- The lease update, chat delivery and generic notification always commit
-- together. The original lease token doubles as the immutable message ID.
CREATE OR REPLACE FUNCTION public.finish_parent_update(
    p_worker uuid, p_id uuid, p_token uuid, p_answer text, p_as_of timestamptz, p_records integer
)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
DECLARE
    sub public.parent_update_subscriptions%ROWTYPE;
    config public.parent_update_schedules%ROWTYPE;
BEGIN
    PERFORM edutalent_internal.require_parent_update_worker(p_worker);
    SELECT * INTO sub FROM public.parent_update_subscriptions s
      WHERE s.id = p_id AND s.lease_owner = p_worker AND s.lease_token = p_token
        AND s.lease_until > clock_timestamp() FOR UPDATE;
    IF NOT FOUND THEN RETURN false; END IF;
    SELECT * INTO config FROM public.parent_update_schedules sc
      WHERE sc.school_id = sub.school_id FOR SHARE;
    -- Serialize delivery against unlinking, transfer and account deactivation.
    -- The guards below check exact canonical roles and active relationships
    -- again after these short-lived locks, before either output is written.
    PERFORM 1 FROM public.students child
    JOIN public.users parent_user ON parent_user.id = child.parent_id
    JOIN public.users student_user ON student_user.id = child.user_id
    WHERE child.id = sub.child_id AND parent_user.id = sub.parent_id
      AND child.school_id = sub.school_id
    FOR SHARE OF child, parent_user, student_user;
    IF NOT FOUND OR NOT sub.enabled OR config.enabled IS DISTINCT FROM true
       OR sub.schedule_revision IS DISTINCT FROM config.revision
       OR NOT public.parent_update_linked(sub.school_id, sub.parent_id, sub.child_id) THEN
        UPDATE public.parent_update_subscriptions SET
            lease_owner = NULL, lease_token = NULL, lease_until = NULL, attempt = 0
        WHERE id = p_id;
        RETURN false;
    END IF;
    IF p_answer IS NULL THEN
        UPDATE public.parent_update_subscriptions SET
            lease_owner = NULL, lease_token = NULL, lease_until = NULL,
            available_at = clock_timestamp() + make_interval(mins => 5 * sub.attempt),
            last_completed_at = CASE WHEN sub.attempt >= 3 THEN clock_timestamp() ELSE sub.last_completed_at END,
            attempt = CASE WHEN sub.attempt >= 3 THEN 0 ELSE sub.attempt END
        WHERE id = p_id;
        RETURN false;
    END IF;
    INSERT INTO public.parent_update_messages (id, school_id, parent_id, child_id, answer, records_consulted, as_of)
    VALUES (p_token, sub.school_id, sub.parent_id, sub.child_id, p_answer, p_records, p_as_of);
    INSERT INTO public.notifications (user_id, school_id, title, message, icon, notification_type, resource_type, resource_id)
    VALUES (sub.parent_id, sub.school_id,
        CASE WHEN sub.locale = 'fa' THEN 'گزارش خودکار تحصیلی جدید' ELSE 'New scheduled academic update' END,
        CASE WHEN sub.locale = 'fa' THEN 'گزارش زمان‌بندی‌شده را در گفتگوی هوش مصنوعی ببینید.'
             ELSE 'Read your scheduled update in AI Chat.' END,
        NULL, 'parent_ai_update', 'student', sub.child_id);
    UPDATE public.parent_update_subscriptions SET
        lease_owner = NULL, lease_token = NULL, lease_until = NULL, attempt = 0,
        last_completed_at = clock_timestamp(), available_at = clock_timestamp()
    WHERE id = p_id;
    RETURN true;
END;
$$;

REVOKE ALL ON FUNCTION
    public.parent_update_linked(uuid,uuid,uuid),
    public.parent_update_schedule_active(uuid),
    public.set_parent_update_consent(uuid,boolean,text),
    edutalent_internal.require_parent_update_worker(uuid),
    public.claim_parent_update(uuid),
    public.parent_update_attempt_current(uuid,uuid,uuid),
    public.finish_parent_update(uuid,uuid,uuid,text,timestamptz,integer)
FROM PUBLIC;


-- Separate from scheduled updates: interactive messages may use the current
-- linked child's detailed parent-visible facts under explicit durable consent.
CREATE TABLE IF NOT EXISTS public.parent_chat_consents (
    school_id uuid NOT NULL REFERENCES public.schools(id) ON DELETE CASCADE,
    parent_id uuid NOT NULL REFERENCES public.users(id) ON DELETE CASCADE,
    child_id uuid NOT NULL REFERENCES public.students(id) ON DELETE CASCADE,
    enabled boolean NOT NULL DEFAULT false,
    changed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (school_id, parent_id, child_id)
);
ALTER TABLE public.parent_chat_consents ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.parent_chat_consents FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.parent_chat_consents FROM PUBLIC;
DROP POLICY IF EXISTS parent_chat_own_consent ON public.parent_chat_consents;
CREATE POLICY parent_chat_own_consent ON public.parent_chat_consents FOR ALL
USING (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id))
WITH CHECK (public.get_role() = 'Parent' AND public.parent_update_linked(school_id, parent_id, child_id));


-- Minimal parent projection; immutable raw attempt history remains inaccessible.
CREATE OR REPLACE FUNCTION public.parent_update_academic_records(p_child uuid)
RETURNS TABLE (status text, grade double precision, grade_scale smallint)
LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $$
    SELECT CASE WHEN published.grade IS NOT NULL THEN 'Graded'
                WHEN ca.submitted_at IS NOT NULL THEN 'Submitted'
                WHEN ca.due_at < NOW() THEN 'Overdue' ELSE 'Pending' END,
           published.grade, coalesce(published.grade_scale, 100::SMALLINT)
    FROM public.custom_assignments ca
    JOIN public.assignments assignment ON assignment.id = ca.assignment_id
    JOIN public.class_sections class ON class.id = assignment.class_section_id
    JOIN public.enrollments enrollment
      ON enrollment.student_id = ca.student_id AND enrollment.class_section_id = class.id
    LEFT JOIN LATERAL (
        SELECT attempt.submission_id, attempt.submission_revision
        FROM public.submission_attempts attempt
        WHERE attempt.school_id = class.school_id
          AND attempt.student_id = ca.student_id
          AND attempt.custom_assignment_id = ca.id
        ORDER BY attempt.attempt_number DESC
        LIMIT 1
    ) latest ON true
    LEFT JOIN LATERAL (
        SELECT CAST(s.grade AS DOUBLE PRECISION) AS grade, s.grade_scale
        FROM public.submissions s
        WHERE s.id = latest.submission_id AND s.revision = latest.submission_revision
          AND s.custom_assignment_id = ca.id AND s.student_id = ca.student_id
          AND s.graded_by IS NOT NULL AND ca.graded_at IS NOT NULL
          AND ca.status = 'Graded'::public.custom_status
    ) published ON true
    WHERE public.get_role() = 'Parent' AND NOT public.get_elevated_operation()
      AND ca.student_id = p_child AND class.school_id = public.get_school_id()
      AND public.parent_update_linked(class.school_id, public.get_user_id(), p_child)
      AND assignment.status = 'Published'::public.assignment_status
    ORDER BY ca.due_at DESC, ca.id
    LIMIT 20;
$$;
REVOKE ALL ON FUNCTION public.parent_update_academic_records(uuid) FROM PUBLIC;

-- Supabase may grant its Data API roles privileges by default when an object
-- is created. Explicitly revoke them rather than relying on PUBLIC alone.
DO $data_api_acl$
DECLARE principal text;
BEGIN
    FOREACH principal IN ARRAY ARRAY['anon', 'authenticated'] LOOP
        IF EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = principal) THEN
            EXECUTE format(
                'REVOKE ALL ON TABLE public.parent_update_schedules, public.parent_update_subscriptions, public.parent_update_messages, public.parent_chat_consents FROM %I',
                principal
            );
            EXECUTE format(
                'REVOKE ALL ON FUNCTION public.parent_update_linked(uuid,uuid,uuid), public.parent_update_schedule_active(uuid), public.set_parent_update_consent(uuid,boolean,text), edutalent_internal.require_parent_update_worker(uuid), public.claim_parent_update(uuid), public.parent_update_attempt_current(uuid,uuid,uuid), public.finish_parent_update(uuid,uuid,uuid,text,timestamptz,integer), public.parent_update_academic_records(uuid) FROM %I',
                principal
            );
        END IF;
    END LOOP;
END $data_api_acl$;
