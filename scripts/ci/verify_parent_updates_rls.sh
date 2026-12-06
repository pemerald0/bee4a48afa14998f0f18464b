#!/usr/bin/env bash
set -euo pipefail

: "${DATABASE_URL:?DATABASE_URL must be set}"
# Synthetic records and the restricted role are rolled back, even on failure.
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
CREATE ROLE edutalent_parent_updates_definer NOLOGIN NOSUPERUSER NOINHERIT BYPASSRLS;
GRANT USAGE, CREATE ON SCHEMA public, edutalent_internal TO edutalent_parent_updates_definer;
GRANT SELECT, UPDATE ON public.students, public.users TO edutalent_parent_updates_definer;
GRANT SELECT ON public.roles, public.custom_assignments, public.assignments, public.class_sections,
    public.enrollments, public.submissions, public.submission_attempts TO edutalent_parent_updates_definer;
GRANT SELECT, INSERT, UPDATE ON public.parent_update_subscriptions TO edutalent_parent_updates_definer;
GRANT SELECT, UPDATE ON public.parent_update_schedules TO edutalent_parent_updates_definer;
GRANT INSERT ON public.parent_update_messages, public.notifications TO edutalent_parent_updates_definer;
ALTER FUNCTION public.parent_update_linked(uuid,uuid,uuid) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.parent_update_schedule_active(uuid) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.set_parent_update_consent(uuid,boolean,text) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION edutalent_internal.require_parent_update_worker(uuid) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.claim_parent_update(uuid) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.parent_update_attempt_current(uuid,uuid,uuid) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.finish_parent_update(uuid,uuid,uuid,text,timestamptz,integer) OWNER TO edutalent_parent_updates_definer;
ALTER FUNCTION public.parent_update_academic_records(uuid) OWNER TO edutalent_parent_updates_definer;

CREATE ROLE edutalent_parent_updates_test NOLOGIN NOINHERIT NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO edutalent_parent_updates_test;
GRANT SELECT, INSERT, UPDATE, DELETE ON
    public.parent_update_schedules, public.parent_update_subscriptions,
    public.parent_update_messages, public.parent_chat_consents, public.notifications
    TO edutalent_parent_updates_test;
GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO edutalent_parent_updates_test;

INSERT INTO public.schools (id, name) VALUES
  ('44100000-0000-0000-0000-000000000001', 'Parent Updates School'),
  ('44100000-0000-0000-0000-000000000002', 'Other Parent Updates School');
INSERT INTO public.users (id, name, email, role_id, school_id, is_active)
SELECT v.id::uuid, v.name, v.email, r.id, v.school_id::uuid, true
FROM (VALUES
 ('44200000-0000-0000-0000-000000000001','Test Parent','parent-updates-p1@example.test','Parent','44100000-0000-0000-0000-000000000001'),
 ('44200000-0000-0000-0000-000000000002','Local Peer','parent-updates-p2@example.test','Parent','44100000-0000-0000-0000-000000000001'),
 ('44200000-0000-0000-0000-000000000003','Other Parent','parent-updates-p3@example.test','Parent','44100000-0000-0000-0000-000000000002'),
 ('44200000-0000-0000-0000-000000000004','Test Child','parent-updates-s1@example.test','Student','44100000-0000-0000-0000-000000000001'),
 ('44200000-0000-0000-0000-000000000005','Other Child','parent-updates-s2@example.test','Student','44100000-0000-0000-0000-000000000002')
) AS v(id, name, email, role_name, school_id)
JOIN public.roles r ON r.name::text = v.role_name;
INSERT INTO public.students(id,user_id,school_id,parent_id) VALUES
 ('44300000-0000-0000-0000-000000000001','44200000-0000-0000-0000-000000000004','44100000-0000-0000-0000-000000000001','44200000-0000-0000-0000-000000000001'),
 ('44300000-0000-0000-0000-000000000002','44200000-0000-0000-0000-000000000005','44100000-0000-0000-0000-000000000002','44200000-0000-0000-0000-000000000003');


INSERT INTO public.users (id,name,email,role_id,school_id,is_active)
VALUES ('44200000-0000-0000-0000-000000000006','Test Teacher','parent-updates-t1@example.test',
        (SELECT id FROM public.roles WHERE name::text='Teacher'),'44100000-0000-0000-0000-000000000001',true);
INSERT INTO public.teachers (id,user_id,school_id)
VALUES ('44500000-0000-0000-0000-000000000001','44200000-0000-0000-0000-000000000006','44100000-0000-0000-0000-000000000001');
INSERT INTO public.subjects (id,code,name)
VALUES ('44600000-0000-0000-0000-000000000001','PSCHED','Scheduled status test');
INSERT INTO public.class_sections (id,school_id,subject_id,name,term)
VALUES ('44700000-0000-0000-0000-000000000001','44100000-0000-0000-0000-000000000001',
        '44600000-0000-0000-0000-000000000001','Synthetic class','Test Term');
INSERT INTO public.enrollments (class_section_id,student_id)
VALUES ('44700000-0000-0000-0000-000000000001','44300000-0000-0000-0000-000000000001');
INSERT INTO public.assignments (id,teacher_id,class_section_id,subject_id,title,body,due_at,status,published_at)
SELECT v.id::uuid, '44500000-0000-0000-0000-000000000001','44700000-0000-0000-0000-000000000001',
      '44600000-0000-0000-0000-000000000001','Synthetic assignment','Test data',NOW(),v.status::assignment_status,
      CASE WHEN v.status='Published' THEN NOW() END
FROM (VALUES ('44800000-0000-0000-0000-000000000001','Published'),
             ('44800000-0000-0000-0000-000000000002','Published'),
             ('44800000-0000-0000-0000-000000000003','Draft')) v(id,status);
INSERT INTO public.custom_assignments (id,assignment_id,student_id,due_at,status,submitted_at,graded_at)
VALUES
 ('44900000-0000-0000-0000-000000000001','44800000-0000-0000-0000-000000000001','44300000-0000-0000-0000-000000000001',NOW(),'Submitted',NOW(),NULL),
 ('44900000-0000-0000-0000-000000000002','44800000-0000-0000-0000-000000000002','44300000-0000-0000-0000-000000000001',NOW(),'Submitted',NOW(),NULL),
 ('44900000-0000-0000-0000-000000000003','44800000-0000-0000-0000-000000000003','44300000-0000-0000-0000-000000000001',NOW(),'Assigned',NULL,NULL);
INSERT INTO public.submissions (id,custom_assignment_id,student_id,content,submitted_at,revision,grade,grade_scale,graded_by)
VALUES
 ('45000000-0000-0000-0000-000000000001','44900000-0000-0000-0000-000000000001','44300000-0000-0000-0000-000000000001',
  '{"text":"Private synthetic work"}',NOW(),'45100000-0000-0000-0000-000000000001',17.5,20,'44500000-0000-0000-0000-000000000001'),
 ('45000000-0000-0000-0000-000000000002','44900000-0000-0000-0000-000000000002','44300000-0000-0000-0000-000000000001',
  '{"text":"Private synthetic work"}',NOW(),'45100000-0000-0000-0000-000000000002',62,100,'44500000-0000-0000-0000-000000000001');
UPDATE public.assignments SET max_submission_attempts=2
WHERE id = '44800000-0000-0000-0000-000000000002';
SELECT set_config('app.user_role','Student',true),
       set_config('app.user_id','44200000-0000-0000-0000-000000000004',true),
       set_config('app.school_id','44100000-0000-0000-0000-000000000001',true);
INSERT INTO public.submission_attempts (custom_assignment_id,student_id,school_id,submission_id,attempt_number,submission_revision,accepted_content,accepted_at)
VALUES
 ('44900000-0000-0000-0000-000000000001','44300000-0000-0000-0000-000000000001','44100000-0000-0000-0000-000000000001',
  '45000000-0000-0000-0000-000000000001',1,'45100000-0000-0000-0000-000000000001','{}',NOW()),
 ('44900000-0000-0000-0000-000000000002','44300000-0000-0000-0000-000000000001','44100000-0000-0000-0000-000000000001',
  '45000000-0000-0000-0000-000000000002',1,'45100000-0000-0000-0000-000000000002','{}',NOW()),
 ('44900000-0000-0000-0000-000000000002','44300000-0000-0000-0000-000000000001','44100000-0000-0000-0000-000000000001',
  '45000000-0000-0000-0000-000000000002',2,'45100000-0000-0000-0000-000000000003','{}',NOW());
SELECT set_config('app.user_role','',true);
UPDATE public.custom_assignments SET status='Graded', graded_at=NOW()
WHERE id IN ('44900000-0000-0000-0000-000000000001','44900000-0000-0000-0000-000000000002');

SET LOCAL SESSION AUTHORIZATION edutalent_parent_updates_test;
SELECT set_config('app.user_role','PlatformAdmin',true);
INSERT INTO public.parent_update_schedules (school_id, enabled, interval_days, prompt)
VALUES ('44100000-0000-0000-0000-000000000001', true, 3, 'Summarize coursework');
SELECT set_config('app.user_role','Parent',true),
       set_config('app.user_id','44200000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','44100000-0000-0000-0000-000000000001',true);
DO $permissions$
BEGIN
    IF EXISTS (SELECT FROM public.parent_update_schedules)
       OR EXISTS (SELECT FROM public.parent_update_subscriptions)
       OR NOT public.parent_update_schedule_active('44300000-0000-0000-0000-000000000001') THEN
        RAISE EXCEPTION 'a parent must not see the prompt or be enrolled automatically';
    END IF;
    IF (SELECT count(*) FROM public.parent_update_academic_records('44300000-0000-0000-0000-000000000001')) <> 2
       OR (SELECT count(*) FROM public.parent_update_academic_records('44300000-0000-0000-0000-000000000001')
           WHERE status = 'Graded' AND grade = 17.5 AND grade_scale = 20) <> 1
       OR (SELECT count(*) FROM public.parent_update_academic_records('44300000-0000-0000-0000-000000000001')
           WHERE status = 'Submitted' AND grade IS NULL) <> 1
       OR EXISTS (SELECT FROM public.parent_update_academic_records('44300000-0000-0000-0000-000000000002')) THEN
        RAISE EXCEPTION 'scheduled facts exposed an obsolete grade, draft, or unrelated child';
    END IF;
    IF EXISTS (SELECT FROM public.parent_chat_consents) THEN
        RAISE EXCEPTION 'interactive consent cannot default to enabled';
    END IF;
    BEGIN
        INSERT INTO public.parent_chat_consents (school_id, parent_id, child_id, enabled)
        VALUES ('44100000-0000-0000-0000-000000000002', public.get_user_id(),
                '44300000-0000-0000-0000-000000000002', true);
        RAISE EXCEPTION 'cross-school interactive consent was accepted';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
    INSERT INTO public.parent_chat_consents (school_id, parent_id, child_id, enabled)
    VALUES (public.get_school_id(), public.get_user_id(), '44300000-0000-0000-0000-000000000001', true);
    IF (SELECT count(*) FROM public.parent_chat_consents WHERE enabled) <> 1
       OR EXISTS (SELECT FROM public.parent_update_subscriptions) THEN
        RAISE EXCEPTION 'interactive consent is not persistent and separate';
    END IF;
    BEGIN
        PERFORM public.set_parent_update_consent('44300000-0000-0000-0000-000000000002',true,'en');
        RAISE EXCEPTION 'cross-school subscription was accepted';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
    BEGIN
        PERFORM public.claim_parent_update('44200000-0000-0000-0000-000000000001');
        RAISE EXCEPTION 'a parent leased a scheduled update';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
END $permissions$;
SELECT public.set_parent_update_consent('44300000-0000-0000-0000-000000000001', true, 'en');

SELECT set_config('app.user_role','system_job',true),
       set_config('app.user_id','44400000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','',true), set_config('app.elevated_operation','true',true);
DO $first_cadence$
BEGIN
    IF EXISTS (SELECT FROM public.claim_parent_update('44400000-0000-0000-0000-000000000001')) THEN
        RAISE EXCEPTION 'an update ran before the first full cadence';
    END IF;
END $first_cadence$;

RESET SESSION AUTHORIZATION;
UPDATE public.parent_update_schedules SET changed_at = clock_timestamp() - interval '4 days'
WHERE school_id = '44100000-0000-0000-0000-000000000001';
UPDATE public.parent_update_subscriptions SET changed_at = clock_timestamp() - interval '4 days'
WHERE school_id = '44100000-0000-0000-0000-000000000001';
SET LOCAL SESSION AUTHORIZATION edutalent_parent_updates_test;
DO $publish$
DECLARE
    worker constant uuid := '44400000-0000-0000-0000-000000000001';
    lease record;
BEGIN
    IF EXISTS (SELECT FROM public.parent_update_subscriptions) THEN
        RAISE EXCEPTION 'global worker can query subscription table directly';
    END IF;
    SELECT * INTO STRICT lease FROM public.claim_parent_update(worker);
    IF lease.child_id <> '44300000-0000-0000-0000-000000000001'::uuid
       OR NOT public.parent_update_attempt_current(worker,lease.id,lease.token)
       OR EXISTS (SELECT FROM public.claim_parent_update(worker)) THEN
        RAISE EXCEPTION 'invalid or duplicate schedule lease';
    END IF;
    IF NOT public.finish_parent_update(worker,lease.id,lease.token,'Synthetic summary',clock_timestamp(),0) THEN
        RAISE EXCEPTION 'scoped publish failed';
    END IF;
    IF public.finish_parent_update(worker,lease.id,lease.token,'Duplicate',clock_timestamp(),0) THEN
        RAISE EXCEPTION 'already-published lease allowed a duplicate update';
    END IF;
END $publish$;

SELECT set_config('app.user_role','Parent',true),
       set_config('app.user_id','44200000-0000-0000-0000-000000000002',true),
       set_config('app.school_id','44100000-0000-0000-0000-000000000001',true),
       set_config('app.elevated_operation','false',true);
DO $unrelated$
BEGIN
    IF EXISTS (SELECT FROM public.parent_update_messages)
       OR EXISTS (SELECT FROM public.parent_chat_consents)
       OR EXISTS (SELECT FROM public.notifications WHERE notification_type = 'parent_ai_update')
       OR public.parent_update_schedule_active('44300000-0000-0000-0000-000000000001') THEN
        RAISE EXCEPTION 'unrelated family received a scheduled message or notification';
    END IF;
END $unrelated$;

SELECT set_config('app.user_id','44200000-0000-0000-0000-000000000001',true);
DO $recipient$
BEGIN
    IF (SELECT count(*) FROM public.parent_update_messages WHERE answer = 'Synthetic summary') <> 1
       OR (SELECT count(*) FROM public.notifications
           WHERE notification_type = 'parent_ai_update'
             AND resource_id = '44300000-0000-0000-0000-000000000001'
             AND message NOT ILIKE '%Synthetic summary%') <> 1 THEN
        RAISE EXCEPTION 'expected one targeted chat message and one generic notification';
    END IF;
    PERFORM public.set_parent_update_consent('44300000-0000-0000-0000-000000000001',false,'en');
    IF (SELECT count(*) FROM public.parent_chat_consents WHERE enabled) <> 1 THEN
        RAISE EXCEPTION 'schedule opt-out incorrectly revoked the separate interactive consent';
    END IF;
    UPDATE public.parent_chat_consents SET enabled = false WHERE parent_id = public.get_user_id();
    IF EXISTS (SELECT FROM public.parent_chat_consents WHERE enabled) THEN
        RAISE EXCEPTION 'interactive consent was not revoked';
    END IF;
END $recipient$;

RESET SESSION AUTHORIZATION;
UPDATE public.parent_update_subscriptions
SET changed_at = clock_timestamp() - interval '4 days', last_completed_at = clock_timestamp() - interval '4 days'
WHERE school_id = '44100000-0000-0000-0000-000000000001';
SET LOCAL SESSION AUTHORIZATION edutalent_parent_updates_test;
SELECT set_config('app.user_role','system_job',true),
       set_config('app.user_id','44400000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','',true), set_config('app.elevated_operation','true',true);
DO $optout$
BEGIN
    IF EXISTS (SELECT FROM public.claim_parent_update('44400000-0000-0000-0000-000000000001')) THEN
        RAISE EXCEPTION 'opted-out parent still receives scheduled updates';
    END IF;
END $optout$;
-- Re-enroll and backdate only the synthetic records to test faults without sleeping.
SELECT set_config('app.user_role','Parent',true),
       set_config('app.user_id','44200000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','44100000-0000-0000-0000-000000000001',true),
       set_config('app.elevated_operation','false',true);
SELECT public.set_parent_update_consent('44300000-0000-0000-0000-000000000001',true,'fa');
RESET SESSION AUTHORIZATION;
UPDATE public.parent_update_subscriptions
SET changed_at = clock_timestamp() - interval '4 days'
WHERE school_id = '44100000-0000-0000-0000-000000000001';

SET LOCAL SESSION AUTHORIZATION edutalent_parent_updates_test;
SELECT set_config('app.user_role','system_job',true),
       set_config('app.user_id','44400000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','',true), set_config('app.elevated_operation','true',true);
DO $retry$
DECLARE
    worker constant uuid := '44400000-0000-0000-0000-000000000001';
    lease record;
BEGIN
    SELECT * INTO STRICT lease FROM public.claim_parent_update(worker);
    IF public.finish_parent_update(worker,lease.id,lease.token,NULL,NULL,NULL)
       OR EXISTS (SELECT FROM public.claim_parent_update(worker)) THEN
        RAISE EXCEPTION 'failure published or immediately bypassed retry backoff';
    END IF;
END $retry$;
RESET SESSION AUTHORIZATION;
UPDATE public.parent_update_subscriptions SET available_at = clock_timestamp()
WHERE school_id = '44100000-0000-0000-0000-000000000001';
SET LOCAL SESSION AUTHORIZATION edutalent_parent_updates_test;
DO $revocation$
DECLARE
    worker constant uuid := '44400000-0000-0000-0000-000000000001';
    lease record;
BEGIN
    SELECT * INTO STRICT lease FROM public.claim_parent_update(worker);
    IF lease.locale <> 'fa' THEN RAISE EXCEPTION 'subscription locale was not applied'; END IF;
    PERFORM set_config('app.user_role','Parent',true);
    PERFORM set_config('app.user_id','44200000-0000-0000-0000-000000000001',true);
    PERFORM set_config('app.school_id','44100000-0000-0000-0000-000000000001',true);
    PERFORM set_config('app.elevated_operation','false',true);
    PERFORM public.set_parent_update_consent('44300000-0000-0000-0000-000000000001',false,'fa');

    PERFORM set_config('app.user_role','system_job',true);
    PERFORM set_config('app.user_id',worker::text,true);
    PERFORM set_config('app.school_id','',true);
    PERFORM set_config('app.elevated_operation','true',true);
    IF public.parent_update_attempt_current(worker,lease.id,lease.token)
       OR public.finish_parent_update(worker,lease.id,lease.token,'Stale summary',clock_timestamp(),0) THEN
        RAISE EXCEPTION 'in-flight result published after consent revocation';
    END IF;
END $revocation$;

RESET SESSION AUTHORIZATION;
DO $invariants$
DECLARE principal text; routine regprocedure; relation regclass;
BEGIN
    FOREACH principal IN ARRAY ARRAY['anon', 'authenticated'] LOOP
        IF EXISTS (SELECT FROM pg_roles WHERE rolname = principal) THEN
            FOREACH routine IN ARRAY ARRAY[
                'public.parent_update_linked(uuid,uuid,uuid)'::regprocedure,
                'public.parent_update_schedule_active(uuid)'::regprocedure,
                'public.set_parent_update_consent(uuid,boolean,text)'::regprocedure,
                'public.claim_parent_update(uuid)'::regprocedure,
                'public.parent_update_attempt_current(uuid,uuid,uuid)'::regprocedure,
                'public.finish_parent_update(uuid,uuid,uuid,text,timestamptz,integer)'::regprocedure,
                'public.parent_update_academic_records(uuid)'::regprocedure
            ] LOOP
                IF has_function_privilege(principal,routine,'EXECUTE') THEN
                    RAISE EXCEPTION 'Data API role % can execute sensitive routine %', principal, routine;
                END IF;
            END LOOP;
            FOREACH relation IN ARRAY ARRAY[
                'public.parent_update_schedules'::regclass, 'public.parent_update_subscriptions'::regclass,
                'public.parent_update_messages'::regclass, 'public.parent_chat_consents'::regclass
            ] LOOP
                IF has_table_privilege(principal,relation,'SELECT,INSERT,UPDATE,DELETE') THEN
                    RAISE EXCEPTION 'Data API role % can access protected relation %', principal, relation;
                END IF;
            END LOOP;
        END IF;
    END LOOP;
    IF EXISTS (
        SELECT FROM pg_class WHERE oid IN (
            'public.parent_update_schedules'::regclass,
            'public.parent_update_subscriptions'::regclass,
            'public.parent_update_messages'::regclass, 'public.parent_chat_consents'::regclass
        ) AND (NOT relrowsecurity OR NOT relforcerowsecurity)
    ) THEN RAISE EXCEPTION 'a parent update table does not FORCE RLS'; END IF;
    IF (SELECT count(*) FROM public.parent_update_messages
        WHERE school_id = '44100000-0000-0000-0000-000000000001') <> 1
       OR (SELECT count(*) FROM public.notifications
           WHERE school_id = '44100000-0000-0000-0000-000000000001' AND notification_type = 'parent_ai_update') <> 1 THEN
        RAISE EXCEPTION 'revocation or retry leaked a notification or chat update';
    END IF;
END $invariants$;
ROLLBACK;
SQL
