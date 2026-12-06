#!/usr/bin/env bash
set -euo pipefail

: "${DATABASE_URL:?DATABASE_URL must be set}"
# Synthetic accounts and a restricted runtime identity; no persisted fixture mutations.
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;

CREATE ROLE edutalent_first_login_test NOLOGIN NOINHERIT NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO edutalent_first_login_test;
GRANT EXECUTE ON FUNCTION
  public.first_login_issue(uuid,bytea), public.first_login_reissue(uuid,bytea),
  public.first_login_unclaimed(), public.first_login_pending(uuid),
  public.first_login_begin(uuid,bytea,bytea), public.first_login_setup_exists(bytea),
  public.first_login_lock_setup(bytea,bytea), public.first_login_finish(uuid,bytea)
TO edutalent_first_login_test;

INSERT INTO public.schools (id, name) VALUES
 ('b8200000-0000-0000-0000-000000000001','First login proof A'),
 ('b8200000-0000-0000-0000-000000000002','First login proof B');

INSERT INTO public.users (id,name,email,role_id,school_id,is_active)
SELECT v.id::uuid, v.name, v.email, r.id, v.school::uuid, true
FROM (VALUES
 ('b8210000-0000-0000-0000-000000000001','Manager A','fl-m1@example.test','SchoolManager','b8200000-0000-0000-0000-000000000001'),
 ('b8210000-0000-0000-0000-000000000002','Manager B','fl-m2@example.test','SchoolManager','b8200000-0000-0000-0000-000000000002'),
 ('b8210000-0000-0000-0000-000000000003','Student A','fl-s1@example.test','Student','b8200000-0000-0000-0000-000000000001'),
 ('b8210000-0000-0000-0000-000000000004','Student B','fl-s2@example.test','Student','b8200000-0000-0000-0000-000000000002'),
 ('b8210000-0000-0000-0000-000000000005','Expired student A','fl-s3@example.test','Student','b8200000-0000-0000-0000-000000000001')
) v(id,name,email,role_name,school)
JOIN public.roles r ON r.name::text = v.role_name;

SET LOCAL ROLE edutalent_first_login_test;

DO $proof$
DECLARE
    manager_a uuid := 'b8210000-0000-0000-0000-000000000001';
    manager_b uuid := 'b8210000-0000-0000-0000-000000000002';
    student_a uuid := 'b8210000-0000-0000-0000-000000000003';
    student_b uuid := 'b8210000-0000-0000-0000-000000000004';
    expiring_student uuid := 'b8210000-0000-0000-0000-000000000005';
    school_a uuid := 'b8200000-0000-0000-0000-000000000001';
    school_b uuid := 'b8200000-0000-0000-0000-000000000002';
    old_slip bytea := decode(repeat('11',32),'hex');
    fresh_slip bytea := decode(repeat('22',32),'hex');
    earlier_setup bytea := decode(repeat('33',32),'hex');
    valid_setup bytea := decode(repeat('44',32),'hex');
    next_password bytea := decode(repeat('55',32),'hex');
    expiry timestamptz;
BEGIN
    IF has_table_privilege(current_user, (SELECT cls.oid FROM pg_class cls JOIN pg_namespace ns ON ns.oid=cls.relnamespace WHERE ns.nspname='edutalent_internal' AND cls.relname='first_login_credentials'), 'SELECT')
       OR has_table_privilege(current_user, (SELECT cls.oid FROM pg_class cls JOIN pg_namespace ns ON ns.oid=cls.relnamespace WHERE ns.nspname='edutalent_internal' AND cls.relname='first_login_audit'), 'SELECT') THEN
        RAISE EXCEPTION 'runtime role must not read activation secrets or audit storage';
    END IF;
    PERFORM set_config('app.user_id',manager_a::text,true), set_config('app.user_role','SchoolManager',true),
      set_config('app.school_id',school_a::text,true);
    IF public.first_login_issue(student_b, old_slip) IS NOT NULL
       OR public.first_login_issue(manager_a, old_slip) IS NOT NULL THEN
        RAISE EXCEPTION 'cross-school or privileged account was issued a slip';
    END IF;
    expiry := public.first_login_issue(student_a, old_slip);
    IF expiry IS NULL OR expiry <= clock_timestamp() OR expiry > clock_timestamp() + interval '24 hours' THEN
        RAISE EXCEPTION 'new credential did not have a bounded lifetime';
    END IF;
    IF public.first_login_issue(student_a, fresh_slip) IS NOT NULL THEN
        RAISE EXCEPTION 'unauthorized second issue succeeded';
    END IF;
    IF public.first_login_issue(expiring_student, old_slip) IS NULL THEN
        RAISE EXCEPTION 'issuance for the expiry fixture failed';
    END IF;
    IF (SELECT count(*) FROM public.first_login_unclaimed()) <> 2 THEN
        RAISE EXCEPTION 'loading unclaimed rows violated the contract';
    END IF;

    PERFORM set_config('app.user_id',manager_b::text,true), set_config('app.school_id',school_b::text,true);
    IF public.first_login_reissue(student_a, fresh_slip) IS NOT NULL
       OR EXISTS (SELECT FROM public.first_login_unclaimed()) THEN
        RAISE EXCEPTION 'cross-school manager reached lifecycle state';
    END IF;

    PERFORM set_config('app.user_id',student_a::text,true),
      set_config('app.user_role','Student',true), set_config('app.school_id',school_a::text,true);
    IF NOT public.first_login_pending(student_a) OR public.first_login_pending(expiring_student)
       OR public.first_login_reissue(student_a, fresh_slip) IS NOT NULL
       OR EXISTS (SELECT FROM public.first_login_unclaimed()) THEN
        RAISE EXCEPTION 'pending or manager access check failed';
    END IF;
    IF public.first_login_begin(student_a, old_slip, earlier_setup) <> 2 THEN
        RAISE EXCEPTION 'setup did not accept valid issued slip';
    END IF;
    IF public.first_login_begin(student_a, old_slip, valid_setup) <> 1
       OR NOT public.first_login_setup_exists(earlier_setup) THEN
        RAISE EXCEPTION 'setup slip was not one-use';
    END IF;

    PERFORM set_config('app.user_id',manager_a::text,true), set_config('app.user_role','SchoolManager',true);
    IF public.first_login_reissue(student_a,fresh_slip) IS NULL THEN
        RAISE EXCEPTION 'authorized reissue failed';
    END IF;
    IF public.first_login_setup_exists(earlier_setup)
       OR public.first_login_begin(student_a,old_slip,earlier_setup) <> 1 THEN
        RAISE EXCEPTION 'reissue left the old slip or capability usable';
    END IF;
    IF public.first_login_begin(student_a,fresh_slip,valid_setup) <> 2 THEN
        RAISE EXCEPTION 'replacement slip did not start setup';
    END IF;
    IF public.first_login_lock_setup(valid_setup,fresh_slip) IS NOT NULL
       OR public.first_login_lock_setup(valid_setup,next_password) IS DISTINCT FROM student_a
       OR public.first_login_finish(student_b,valid_setup) THEN
        RAISE EXCEPTION 'setup accepted a reused password or wrong account';
    END IF;
    IF NOT public.first_login_finish(student_a,valid_setup) THEN
        RAISE EXCEPTION 'authorized claim failed';
    END IF;
    IF public.first_login_finish(student_a,valid_setup)
       OR public.first_login_reissue(student_a,old_slip) IS NOT NULL THEN
        RAISE EXCEPTION 'setup did not enforce a one-time claim';
    END IF;

    PERFORM set_config('app.user_id',student_a::text,true), set_config('app.user_role','Student',true);
    IF public.first_login_pending(student_a) OR public.first_login_setup_exists(valid_setup)
       OR public.first_login_begin(student_a,fresh_slip,earlier_setup) <> 0 THEN
        RAISE EXCEPTION 'claimed account did not return to ordinary sign-in';
    END IF;
END
$proof$;

RESET ROLE;
UPDATE edutalent_internal.first_login_credentials
SET expires_at = clock_timestamp() - interval '1 second'
WHERE user_id = 'b8210000-0000-0000-0000-000000000005';
SET LOCAL ROLE edutalent_first_login_test;
DO $expiry$
BEGIN
    IF public.first_login_begin(
       'b8210000-0000-0000-0000-000000000005',
       decode(repeat('11',32),'hex'), decode(repeat('33',32),'hex')
    ) <> 1 THEN
        RAISE EXCEPTION 'expired slip accepted setup';
    END IF;
END
$expiry$;
RESET ROLE;

DO $audit$
BEGIN
    IF (SELECT array_agg(action ORDER BY id) FROM edutalent_internal.first_login_audit
        WHERE target_user_id='b8210000-0000-0000-0000-000000000003')
        IS DISTINCT FROM ARRAY['issued','reissued','claimed']::text[] THEN
        RAISE EXCEPTION 'credential lifecycle audit events missing';
    END IF;
    IF EXISTS (SELECT 1 FROM edutalent_internal.first_login_credentials
        WHERE user_id='b8210000-0000-0000-0000-000000000003'
        AND (temporary_digest IS NOT NULL OR setup_digest IS NOT NULL)) THEN
        RAISE EXCEPTION 'claimed credential retains secret digests';
    END IF;
END
$audit$;

ROLLBACK;
SQL
