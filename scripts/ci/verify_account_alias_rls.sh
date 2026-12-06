#!/usr/bin/env bash
set -euo pipefail
: "${DATABASE_URL:?DATABASE_URL must be set}"

psql "$DATABASE_URL" -v ON_ERROR_STOP=1 <<'SQL'
BEGIN;
CREATE ROLE edutalent_alias_runtime_proof NOLOGIN NOBYPASSRLS;
CREATE ROLE edutalent_alias_definer_proof NOLOGIN NOSUPERUSER BYPASSRLS;
GRANT USAGE ON SCHEMA public TO edutalent_alias_runtime_proof;
GRANT USAGE, CREATE ON SCHEMA public TO edutalent_alias_definer_proof;
GRANT USAGE ON SCHEMA auth TO edutalent_alias_definer_proof;
GRANT SELECT ON public.users,auth.users TO edutalent_alias_definer_proof;
GRANT EXECUTE ON FUNCTION public.edutalent_resolve_login_alias(text,boolean) TO edutalent_alias_runtime_proof;
ALTER FUNCTION public.edutalent_resolve_login_alias(text,boolean) OWNER TO edutalent_alias_definer_proof;

INSERT INTO public.schools(id,name)
VALUES ('97200000-0000-0000-0000-000000000001','Synthetic phone alias proof');
INSERT INTO public.users(id,name,email,phone_number,school_id,role_id,is_active)
SELECT v.id::uuid,v.label,v.email,v.phone,'97200000-0000-0000-0000-000000000001',r.id,v.active
FROM (VALUES
 ('97300000-0000-0000-0000-000000000001','Active alias','approved-alias@example.test','+12025550132',true),
 ('97300000-0000-0000-0000-000000000002','Inactive alias','inactive-alias@example.test','+12025550133',false)
) v(id,label,email,phone,active)
JOIN public.roles r ON r.name::text='Parent';

-- Provider identifier may differ after a school-approved contact change.
INSERT INTO auth.users(id,email)
VALUES ('97300000-0000-0000-0000-000000000001','provider-identity@example.test')
ON CONFLICT (id) DO UPDATE SET email=excluded.email;

DO $schema_proof$
DECLARE subject_role text;
BEGIN
    FOREACH subject_role IN ARRAY ARRAY['anon','authenticated','service_role'] LOOP
        IF EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname=subject_role)
           AND has_function_privilege(subject_role,'public.edutalent_resolve_login_alias(text,boolean)','EXECUTE')
        THEN RAISE EXCEPTION 'login alias resolver is directly callable by Data API'; END IF;
    END LOOP;
    BEGIN
        UPDATE public.users SET phone_number='+12025550132'
        WHERE id='97300000-0000-0000-0000-000000000002';
        RAISE EXCEPTION 'duplicate phone allowed';
    EXCEPTION WHEN unique_violation THEN NULL; END;
    BEGIN
        UPDATE public.users SET phone_number='2025550132'
        WHERE id='97300000-0000-0000-0000-000000000002';
        RAISE EXCEPTION 'noncanonical phone allowed';
    EXCEPTION WHEN check_violation THEN NULL; END;
END $schema_proof$;

SET LOCAL SESSION AUTHORIZATION edutalent_alias_runtime_proof;
DO $resolver_proof$
BEGIN
    IF (SELECT provider_email FROM public.edutalent_resolve_login_alias('+12025550132',true))
        IS DISTINCT FROM 'provider-identity@example.test'
       OR (SELECT user_id FROM public.edutalent_resolve_login_alias('approved-alias@example.test',false))
        IS DISTINCT FROM '97300000-0000-0000-0000-000000000001'::uuid
       OR EXISTS (SELECT FROM public.edutalent_resolve_login_alias('+12025550133',true))
       OR EXISTS (SELECT FROM public.edutalent_resolve_login_alias('provider-identity@example.test',false))
       OR EXISTS (SELECT FROM public.edutalent_resolve_login_alias('inactive-alias@example.test',false)) THEN
        RAISE EXCEPTION 'phone resolution did not honor canonical aliases or active scope';
    END IF;
END $resolver_proof$;
RESET SESSION AUTHORIZATION;
ROLLBACK;
SQL
