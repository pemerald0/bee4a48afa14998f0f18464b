#!/usr/bin/env bash
set -euo pipefail
: "${DATABASE_URL:?DATABASE_URL must be set}"

psql "$DATABASE_URL" -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
CREATE ROLE edutalent_profile_proof NOLOGIN NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO edutalent_profile_proof;
GRANT SELECT, INSERT, UPDATE ON public.users,public.profile_change_requests TO edutalent_profile_proof;
GRANT SELECT ON public.roles TO edutalent_profile_proof;
GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO edutalent_profile_proof;
INSERT INTO public.schools(id,name) VALUES
 ('78200000-0000-0000-0000-000000000001','Profile scope A'),
 ('78200000-0000-0000-0000-000000000002','Profile scope B');
INSERT INTO public.users(id,name,email,school_id,role_id,is_active)
SELECT entries.id::uuid,entries.name,entries.email,entries.school::uuid,roles.id,true
FROM (VALUES
 ('78300000-0000-0000-0000-000000000001','Parent One','proof-parent@example.test','78200000-0000-0000-0000-000000000001','Parent'),
 ('78300000-0000-0000-0000-000000000002','Manager One','proof-manager@example.test','78200000-0000-0000-0000-000000000001','SchoolManager'),
 ('78300000-0000-0000-0000-000000000003','Admin One','proof-admin-a@example.test','78200000-0000-0000-0000-000000000001','PlatformAdmin'),
 ('78300000-0000-0000-0000-000000000004','Admin Other','proof-admin-b@example.test','78200000-0000-0000-0000-000000000002','PlatformAdmin'),
 ('78300000-0000-0000-0000-000000000005','Other Manager','proof-manager-b@example.test','78200000-0000-0000-0000-000000000002','SchoolManager'),
 ('78300000-0000-0000-0000-000000000006','Local Teacher','proof-teacher@example.test','78200000-0000-0000-0000-000000000001','Teacher'),
 ('78300000-0000-0000-0000-000000000007','Local Student','proof-student@example.test','78200000-0000-0000-0000-000000000001','Student')
) entries(id,name,email,school,role)
JOIN public.roles ON roles.name::text=entries.role;

SET LOCAL SESSION AUTHORIZATION edutalent_profile_proof;
SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000001',true),
       set_config('app.school_id','78200000-0000-0000-0000-000000000001',true),
       set_config('app.user_role','Parent',true);
DO $parent$
DECLARE req uuid;
BEGIN
    IF public.profile_request_approval_role() IS DISTINCT FROM 'SchoolManager' THEN
        RAISE EXCEPTION 'parent not routed to local manager';
    END IF;
    BEGIN
        UPDATE public.users SET name='Direct bypass' WHERE id=public.get_user_id();
        RAISE EXCEPTION 'direct self profile write bypassed approval';
    EXCEPTION WHEN insufficient_privilege THEN NULL; END;
    BEGIN
        INSERT INTO public.profile_change_requests(user_id,requested_by,payload_diff)
        VALUES(public.get_user_id(),public.get_user_id(),'{"name":"Race"}');
        RAISE EXCEPTION 'direct profile request bypassed immutable snapshots';
    EXCEPTION WHEN insufficient_privilege THEN NULL; END;
    req := public.submit_scoped_profile_change('{"name":"Approved Parent","email":"approved-parent@example.test","phone_number":"+989123456789"}');
    PERFORM set_config('tests.profile.parent_req',req::text,true);
    PERFORM set_config('tests.profile.conflicting_req',
        public.submit_scoped_profile_change('{"name":"Conflicting Parent"}')::text,true);
    IF (SELECT data->>'approval_role' FROM public.list_scoped_profile_changes(false,req) AS data)
          IS DISTINCT FROM 'SchoolManager'
       OR EXISTS (SELECT FROM public.list_scoped_profile_changes(true,NULL))
       OR public.decide_scoped_profile_change(req,'APPROVED',NULL) THEN
        RAISE EXCEPTION 'own history or self-approval permissions have changed';
    END IF;
END $parent$;

SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000002',true),
       set_config('app.user_role','SchoolManager',true);
DO $manager$
DECLARE req uuid := current_setting('tests.profile.parent_req')::uuid; own_req uuid;
BEGIN
    IF public.profile_request_approval_role() IS DISTINCT FROM 'PlatformAdmin' THEN
        RAISE EXCEPTION 'manager not routed to assigned in-school platform admin';
    END IF;
    own_req := public.submit_scoped_profile_change('{"name":"Approved Manager"}');
    PERFORM set_config('tests.profile.manager_req',own_req::text,true);
    IF NOT EXISTS (SELECT FROM public.list_scoped_profile_changes(true,req))
       OR EXISTS (SELECT FROM public.list_scoped_profile_changes(true,own_req))
       OR public.decide_scoped_profile_change(own_req,'APPROVED',NULL)
       OR NOT public.decide_scoped_profile_change(req,'APPROVED',NULL)
       OR public.decide_scoped_profile_change(req,'APPROVED',NULL) THEN
        RAISE EXCEPTION 'manager inbox, role, or one-shot approval failed';
    END IF;
    BEGIN
        PERFORM public.decide_scoped_profile_change(current_setting('tests.profile.conflicting_req')::uuid,'APPROVED',NULL);
        RAISE EXCEPTION 'comparison against the submitted profile snapshot did not detect a stale edit';
    EXCEPTION WHEN serialization_failure THEN NULL; END;
END $manager$;

SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000004',true),
       set_config('app.school_id','78200000-0000-0000-0000-000000000002',true),
       set_config('app.user_role','PlatformAdmin',true);
DO $outside$
DECLARE req uuid := current_setting('tests.profile.manager_req')::uuid;
BEGIN
    IF EXISTS (SELECT FROM public.list_scoped_profile_changes(true,req))
       OR public.decide_scoped_profile_change(req,'APPROVED',NULL) THEN
        RAISE EXCEPTION 'other school admin can read or approve manager profile';
    END IF;
END $outside$;
SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000003',true),
       set_config('app.school_id','78200000-0000-0000-0000-000000000001',true);
DO $admin$
DECLARE req uuid := current_setting('tests.profile.manager_req')::uuid;
BEGIN
    IF NOT EXISTS (SELECT FROM public.list_scoped_profile_changes(true,req))
       OR NOT public.decide_scoped_profile_change(req,'APPROVED',NULL) THEN
        RAISE EXCEPTION 'assigned platform admin did not approve manager';
    END IF;
END $admin$;

SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000006',true),
       set_config('app.user_role','Teacher',true);
SELECT set_config('tests.profile.teacher_req',public.submit_scoped_profile_change('{"name":"Stale teacher"}')::text,true);
SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000007',true),
       set_config('app.user_role','Student',true);
SELECT set_config('tests.profile.student_req',public.submit_scoped_profile_change('{"email":"approved-parent@example.test"}')::text,true);
RESET SESSION AUTHORIZATION;
UPDATE public.users SET role_id=(SELECT id FROM public.roles WHERE name='Parent')
WHERE id='78300000-0000-0000-0000-000000000006';
SET LOCAL SESSION AUTHORIZATION edutalent_profile_proof;
SELECT set_config('app.user_id','78300000-0000-0000-0000-000000000002',true),
       set_config('app.user_role','SchoolManager',true);
DO $stale$
DECLARE stale uuid := current_setting('tests.profile.teacher_req')::uuid;
        duplicate uuid := current_setting('tests.profile.student_req')::uuid;
BEGIN
    IF EXISTS (SELECT FROM public.list_scoped_profile_changes(true,stale))
       OR public.decide_scoped_profile_change(stale,'APPROVED',NULL) THEN
        RAISE EXCEPTION 'role-shifted request remained approvable';
    END IF;
    BEGIN
        PERFORM public.decide_scoped_profile_change(duplicate,'APPROVED',NULL);
        RAISE EXCEPTION 'duplicate login email unexpectedly applied';
    EXCEPTION WHEN unique_violation THEN NULL; END;
    IF NOT EXISTS (SELECT FROM public.list_scoped_profile_changes(true,duplicate))
       OR NOT public.decide_scoped_profile_change(duplicate,'REJECTED','Use a different address') THEN
        RAISE EXCEPTION 'failed account write was not atomically rolled back';
    END IF;
END $stale$;
RESET SESSION AUTHORIZATION;
DO $persistent$
BEGIN
    IF NOT EXISTS (SELECT FROM public.users WHERE id='78300000-0000-0000-0000-000000000001'
        AND email='approved-parent@example.test' AND phone_number='+989123456789' AND name='Approved Parent')
       OR NOT EXISTS (SELECT FROM public.users WHERE id='78300000-0000-0000-0000-000000000002' AND name='Approved Manager')
       OR (SELECT count(*) FROM public.audit_logs WHERE action='decide_profile_change'
           AND entity_id IN (current_setting('tests.profile.parent_req')::uuid,
               current_setting('tests.profile.manager_req')::uuid,current_setting('tests.profile.student_req')::uuid))<>3 THEN
       RAISE EXCEPTION 'applied fields or atomic audit records missing';
    END IF;
END $persistent$;
ROLLBACK;
SQL
