#!/usr/bin/env bash
set -euo pipefail
: "${DATABASE_URL:?DATABASE_URL required}"
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
CREATE ROLE edutalent_recovery_fixture NOLOGIN NOBYPASSRLS;
GRANT USAGE ON SCHEMA public TO edutalent_recovery_fixture;
GRANT EXECUTE ON FUNCTION public.edu_recovery_budget(text,integer,integer),
 public.edu_recovery_enroll(uuid,bytea), public.edu_recovery_start_sms(text,bytea,bytea),
 public.edu_recovery_bind_sms(bytea,bytea),
 public.edu_recovery_prove(bytea,bytea,bytea), public.edu_recovery_ticket(bytea),
 public.edu_recovery_consume(bytea), public.edu_recovery_session_current(uuid,bigint)
TO edutalent_recovery_fixture;
-- Only the isolated PostgreSQL test fixture, never a provider migration.
ALTER TABLE auth.users ADD COLUMN IF NOT EXISTS phone text;
ALTER TABLE auth.users ADD COLUMN IF NOT EXISTS phone_confirmed_at timestamptz;
INSERT INTO public.schools (id,name) VALUES ('b9000000-0000-0000-0000-000000000001','Recovery fixture');
INSERT INTO public.users (id,name,email,role_id,school_id,is_active,phone_number)
SELECT v.id::uuid,v.name,v.email,r.id,'b9000000-0000-0000-0000-000000000001',v.active,v.phone
FROM (VALUES
 ('b9000000-0000-0000-0000-000000000010','Student A','recovery-a@example.test','Student',true,'+989120000010'),
 ('b9000000-0000-0000-0000-000000000011','Student B','recovery-b@example.test','Student',true,'+989120000011'),
 ('b9000000-0000-0000-0000-000000000012','Pending','recovery-p@example.test','Student',true,'+989120000012'),
 ('b9000000-0000-0000-0000-000000000013','Inactive','recovery-i@example.test','Student',false,'+989120000013'),
 ('b9000000-0000-0000-0000-000000000014','Manager','recovery-m@example.test','SchoolManager',true,'+989120000014')
) v(id,name,email,role_name,active,phone) JOIN public.roles r ON r.name::text=v.role_name;
INSERT INTO auth.users (id,email,phone,phone_confirmed_at)
SELECT id,email,ltrim(phone_number,'+'),CASE WHEN email='recovery-b@example.test' THEN NULL ELSE now() END
FROM public.users WHERE school_id='b9000000-0000-0000-0000-000000000001';
INSERT INTO edutalent_internal.first_login_credentials(user_id,temporary_digest,expires_at)
VALUES ('b9000000-0000-0000-0000-000000000012',decode(repeat('00',32),'hex'),now()+interval '1 hour');
SET LOCAL ROLE edutalent_recovery_fixture;
DO $proof$
DECLARE
 a uuid:='b9000000-0000-0000-0000-000000000010';
 b uuid:='b9000000-0000-0000-0000-000000000011';
 p uuid:='b9000000-0000-0000-0000-000000000012';
 i uuid:='b9000000-0000-0000-0000-000000000013';
 old_backup bytea:=decode(repeat('11',32),'hex');
 backup bytea:=decode(repeat('22',32),'hex');
 secret bytea:=decode(repeat('33',32),'hex');
 sms bytea:=decode(repeat('44',32),'hex');
 ticket bytea:=decode(repeat('55',32),'hex');
 wrong bytea:=decode(repeat('66',32),'hex');
 code bytea:=decode(repeat('77',32),'hex');
BEGIN
 IF has_schema_privilege(current_user,'edutalent_internal','USAGE')
    OR EXISTS (SELECT FROM pg_roles WHERE rolname='anon' AND has_function_privilege(oid,'public.edu_recovery_consume(bytea)','EXECUTE')) THEN
    RAISE EXCEPTION 'Recovery storage or functions exposed';
 END IF;
 IF NOT public.edu_recovery_enroll(a,old_backup) THEN RAISE EXCEPTION 'Initial enrollment failed'; END IF;
 IF NOT public.edu_recovery_enroll(a,backup) THEN RAISE EXCEPTION 'Rotation failed'; END IF;
 IF public.edu_recovery_enroll(p,old_backup) OR public.edu_recovery_enroll(i,old_backup)
   OR public.edu_recovery_prove(old_backup,NULL,wrong) OR public.edu_recovery_prove(wrong,NULL,wrong) THEN
   RAISE EXCEPTION 'Backup eligibility or rotation failed';
 END IF;
 IF NOT public.edu_recovery_prove(backup,NULL,secret) THEN RAISE EXCEPTION 'Valid backup proof failed'; END IF;
 IF public.edu_recovery_prove(backup,NULL,wrong) THEN RAISE EXCEPTION 'Backup was not one-use'; END IF;
 IF public.edu_recovery_consume(wrong) IS NOT NULL THEN RAISE EXCEPTION 'An unrelated ticket was accepted'; END IF;
 IF public.edu_recovery_ticket(secret) IS DISTINCT FROM a THEN RAISE EXCEPTION 'Ticket not bound to exact user'; END IF;
 IF public.edu_recovery_consume(secret) IS DISTINCT FROM a THEN RAISE EXCEPTION 'Valid ticket rejected'; END IF;
 IF public.edu_recovery_consume(secret) IS NOT NULL THEN RAISE EXCEPTION 'Ticket was accepted twice'; END IF;
 IF public.edu_recovery_session_current(a,1) OR NOT public.edu_recovery_session_current(a,extract(epoch FROM clock_timestamp()+interval '2 seconds')::bigint)
   OR NOT public.edu_recovery_session_current(b,1) THEN RAISE EXCEPTION 'Session cutoff failed'; END IF;
 IF public.edu_recovery_start_sms('+989120000011',sms,code)
   OR public.edu_recovery_start_sms('+989120000012',sms,code)
   OR public.edu_recovery_start_sms('+989120000013',sms,code)
   OR public.edu_recovery_start_sms('+989120000014',sms,code) THEN RAISE EXCEPTION 'Ineligible SMS destination accepted'; END IF;
 IF NOT public.edu_recovery_start_sms('+989120000010',sms,code) THEN RAISE EXCEPTION 'Verified phone rejected'; END IF;
 IF public.edu_recovery_start_sms('+989120000010',wrong,code) THEN RAISE EXCEPTION 'SMS cooldown failed'; END IF;
 IF public.edu_recovery_prove(sms,code,ticket) THEN RAISE EXCEPTION 'Undelivered code accepted'; END IF;
 IF public.edu_recovery_bind_sms(sms,wrong) THEN RAISE EXCEPTION 'Mismatched delivery receipt accepted'; END IF;
 IF NOT public.edu_recovery_bind_sms(sms,code) THEN RAISE EXCEPTION 'Failed to bind SMS receipt'; END IF;
 FOR n IN 1..5 LOOP
   IF public.edu_recovery_prove(sms,wrong,ticket) THEN RAISE EXCEPTION 'Incorrect SMS code accepted'; END IF;
 END LOOP;
 IF public.edu_recovery_prove(sms,code,ticket) THEN RAISE EXCEPTION 'SMS cap failed'; END IF;
END
$proof$;
RESET ROLE;
UPDATE edutalent_internal.recovery_sms SET until_at=clock_timestamp()+interval '3 minutes';
SET LOCAL ROLE edutalent_recovery_fixture;
DO $retry$
DECLARE
 sms bytea:=decode(repeat('44',32),'hex');
 ticket bytea:=decode(repeat('55',32),'hex');
 wrong bytea:=decode(repeat('66',32),'hex');
 code bytea:=decode(repeat('77',32),'hex');
BEGIN
 IF NOT public.edu_recovery_start_sms('+989120000010',sms,code) THEN RAISE EXCEPTION 'Eligible resend rejected'; END IF;
 IF NOT public.edu_recovery_bind_sms(sms,code) THEN RAISE EXCEPTION 'Resend could not bind'; END IF;
 IF public.edu_recovery_prove(wrong,code,ticket) THEN RAISE EXCEPTION 'Unbound SMS proof succeeded'; END IF;
 IF NOT public.edu_recovery_prove(sms,code,ticket) THEN RAISE EXCEPTION 'Valid SMS proof denied'; END IF;
 IF public.edu_recovery_prove(sms,code,wrong) THEN RAISE EXCEPTION 'SMS proof was accepted twice'; END IF;
 IF NOT public.edu_recovery_budget('fixture',2,300) THEN RAISE EXCEPTION 'First budget request rejected'; END IF;
 IF NOT public.edu_recovery_budget('fixture',2,300) THEN RAISE EXCEPTION 'Second budget request rejected'; END IF;
 IF public.edu_recovery_budget('fixture',2,300) THEN RAISE EXCEPTION 'Budget failed'; END IF;
 IF NOT public.edu_recovery_budget('different-network',2,300) THEN RAISE EXCEPTION 'Separate client budget was blocked'; END IF;

END
$retry$;
RESET ROLE;
UPDATE edutalent_internal.password_recovery SET ticket_until=clock_timestamp()-interval '1 second'
 WHERE user_id='b9000000-0000-0000-0000-000000000010';
DO $expiry$
BEGIN
 IF public.edu_recovery_consume(decode(repeat('55',32),'hex')) IS NOT NULL THEN
   RAISE EXCEPTION 'Expired ticket accepted';
 END IF;
END
$expiry$;
ROLLBACK;
SQL
