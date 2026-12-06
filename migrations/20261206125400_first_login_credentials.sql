-- New account activation secrets are run-time capabilities, not provider passwords.
-- Install with the controlled migration identity; the application remains NOBYPASSRLS.
DO $owner$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles
                   WHERE rolname = current_user AND (rolbypassrls OR rolsuper)) THEN
        RAISE EXCEPTION 'first login credential migration requires the controlled RLS-bypassing identity';
    END IF;
END
$owner$;

CREATE SCHEMA IF NOT EXISTS edutalent_internal;
REVOKE ALL ON SCHEMA edutalent_internal FROM PUBLIC;

CREATE TABLE IF NOT EXISTS edutalent_internal.first_login_credentials (
    user_id uuid PRIMARY KEY REFERENCES public.users(id) ON DELETE CASCADE,
    temporary_digest bytea CHECK (octet_length(temporary_digest) = 32),
    expires_at timestamptz NOT NULL,
    setup_digest bytea UNIQUE CHECK (octet_length(setup_digest) = 32),
    setup_expires_at timestamptz,
    claimed_at timestamptz,
    CHECK ((setup_digest IS NULL) = (setup_expires_at IS NULL)),
    CHECK ((claimed_at IS NULL AND temporary_digest IS NOT NULL) OR
           (claimed_at IS NOT NULL AND temporary_digest IS NULL AND setup_digest IS NULL))
);

CREATE TABLE IF NOT EXISTS edutalent_internal.first_login_audit (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id uuid NOT NULL,
    target_user_id uuid NOT NULL,
    action text NOT NULL CHECK (action IN ('issued', 'reissued', 'claimed')),
    happened_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

ALTER TABLE edutalent_internal.first_login_credentials ENABLE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.first_login_credentials FORCE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.first_login_audit ENABLE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.first_login_audit FORCE ROW LEVEL SECURITY;
REVOKE ALL ON edutalent_internal.first_login_credentials, edutalent_internal.first_login_audit FROM PUBLIC;

CREATE OR REPLACE FUNCTION edutalent_internal.can_manage_first_login(p_target uuid)
RETURNS boolean LANGUAGE sql STABLE
SET search_path = pg_catalog, public
AS $f$
    SELECT public.get_role() = 'SchoolManager' AND EXISTS (
        SELECT 1 FROM public.users actor
        JOIN public.roles actor_role ON actor_role.id = actor.role_id
        JOIN public.users target ON target.id = p_target AND target.school_id = actor.school_id
        JOIN public.roles target_role ON target_role.id = target.role_id
        WHERE actor.id = public.get_user_id() AND actor.school_id = public.get_school_id()
          AND actor_role.name::text = 'SchoolManager' AND actor.is_active AND target.is_active
          AND target_role.name::text IN ('Student', 'Parent', 'Teacher')
    );
$f$;

-- Digest-only write scoped to a live manager and their own supported users.
CREATE OR REPLACE FUNCTION public.first_login_issue(p_target uuid, p_digest bytea)
RETURNS timestamptz LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
DECLARE deadline timestamptz := clock_timestamp() + interval '24 hours';
BEGIN
    IF NOT coalesce(edutalent_internal.can_manage_first_login(p_target), false)
       OR octet_length(p_digest) IS DISTINCT FROM 32 THEN
        RETURN NULL;
    END IF;
    INSERT INTO edutalent_internal.first_login_credentials (user_id, temporary_digest, expires_at)
    VALUES (p_target, p_digest, deadline) ON CONFLICT DO NOTHING;
    IF NOT FOUND THEN RETURN NULL; END IF;
    INSERT INTO edutalent_internal.first_login_audit(actor_id, target_user_id, action)
    VALUES (public.get_user_id(), p_target, 'issued');
    RETURN deadline;
END
$f$;

CREATE OR REPLACE FUNCTION public.first_login_reissue(p_target uuid, p_digest bytea)
RETURNS timestamptz LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
DECLARE deadline timestamptz := clock_timestamp() + interval '24 hours';
BEGIN
    IF NOT coalesce(edutalent_internal.can_manage_first_login(p_target), false)
       OR octet_length(p_digest) IS DISTINCT FROM 32 THEN
        RETURN NULL;
    END IF;
    UPDATE edutalent_internal.first_login_credentials
    SET temporary_digest = p_digest, expires_at = deadline, setup_digest = NULL, setup_expires_at = NULL
    WHERE user_id = p_target AND claimed_at IS NULL;
    IF NOT FOUND THEN RETURN NULL; END IF;
    INSERT INTO edutalent_internal.first_login_audit (actor_id, target_user_id, action)
    VALUES (public.get_user_id(), p_target, 'reissued');
    RETURN deadline;
END
$f$;

CREATE OR REPLACE FUNCTION public.first_login_unclaimed()
RETURNS TABLE (user_id uuid, name text, email text, expires_at timestamptz, setup_started boolean)
LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
    SELECT u.id, u.name::text, u.email::text, c.expires_at, c.setup_digest IS NOT NULL
    FROM edutalent_internal.first_login_credentials c
    JOIN public.users u ON u.id = c.user_id
    WHERE c.claimed_at IS NULL AND u.school_id = public.get_school_id()
      AND edutalent_internal.can_manage_first_login(u.id)
    ORDER BY c.expires_at DESC, u.id LIMIT 200;
$f$;

CREATE OR REPLACE FUNCTION public.first_login_pending(p_user uuid)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
    SELECT public.get_user_id() = p_user AND EXISTS (
        SELECT 1 FROM edutalent_internal.first_login_credentials
        WHERE user_id = p_user AND claimed_at IS NULL
    );
$f$;

-- 0: existing normal account, 1: pending but invalid/expired/already used,
-- 2: exchanged a one-time slip for a short-lived browser-bound capability.
CREATE OR REPLACE FUNCTION public.first_login_begin(p_user uuid, p_temporary bytea, p_setup bytea)
RETURNS integer LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
BEGIN
    IF octet_length(p_temporary) IS DISTINCT FROM 32 OR octet_length(p_setup) IS DISTINCT FROM 32 THEN
        RETURN 1;
    END IF;
    UPDATE edutalent_internal.first_login_credentials c
    SET setup_digest = p_setup,
        setup_expires_at = least(c.expires_at, clock_timestamp() + interval '15 minutes')
    FROM public.users u, public.roles r
    WHERE c.user_id = p_user AND u.id = c.user_id AND u.is_active
      AND r.id = u.role_id AND r.name::text IN ('Student', 'Teacher', 'Parent')
      AND c.claimed_at IS NULL AND c.setup_digest IS NULL AND c.expires_at > clock_timestamp()
      AND c.temporary_digest = p_temporary;
    IF FOUND THEN RETURN 2; END IF;
    IF EXISTS (SELECT 1 FROM edutalent_internal.first_login_credentials
               WHERE user_id = p_user AND claimed_at IS NULL) THEN
        RETURN 1;
    END IF;
    RETURN 0;
END
$f$;

CREATE OR REPLACE FUNCTION public.first_login_setup_exists(p_setup bytea)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
    SELECT EXISTS (
        SELECT 1 FROM edutalent_internal.first_login_credentials c
        JOIN public.users u ON u.id = c.user_id AND u.is_active
        JOIN public.roles r ON r.id = u.role_id AND r.name::text IN ('Student', 'Teacher', 'Parent')
        WHERE c.setup_digest = p_setup AND c.claimed_at IS NULL
          AND c.setup_expires_at > statement_timestamp()
    );
$f$;

-- A row lock serializes setup against repeat submissions and manager reissue.
-- Returns only the exact capability holder's user ID; no digest ever leaves SQL.
CREATE OR REPLACE FUNCTION public.first_login_lock_setup(p_setup bytea, p_new_password bytea)
RETURNS uuid LANGUAGE sql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
    SELECT c.user_id
    FROM edutalent_internal.first_login_credentials c
    JOIN public.users u ON u.id = c.user_id AND u.is_active
    JOIN public.roles r ON r.id = u.role_id AND r.name::text IN ('Student', 'Teacher', 'Parent')
    WHERE c.setup_digest = p_setup AND c.claimed_at IS NULL
      AND c.setup_expires_at > clock_timestamp()
      AND c.temporary_digest <> p_new_password
    FOR UPDATE OF c;
$f$;

CREATE OR REPLACE FUNCTION public.first_login_finish(p_target uuid, p_setup bytea)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public
AS $f$
BEGIN
    UPDATE edutalent_internal.first_login_credentials
    SET claimed_at = clock_timestamp(), temporary_digest = NULL,
        setup_digest = NULL, setup_expires_at = NULL
    WHERE user_id = p_target AND setup_digest = p_setup AND claimed_at IS NULL;
    IF NOT FOUND THEN RETURN FALSE; END IF;
    INSERT INTO edutalent_internal.first_login_audit (actor_id, target_user_id, action)
    VALUES (p_target, p_target, 'claimed');
    RETURN TRUE;
END
$f$;

REVOKE ALL ON FUNCTION edutalent_internal.can_manage_first_login(uuid) FROM PUBLIC;
REVOKE ALL ON FUNCTION
    public.first_login_issue(uuid,bytea), public.first_login_reissue(uuid,bytea),
    public.first_login_unclaimed(), public.first_login_pending(uuid),
    public.first_login_begin(uuid,bytea,bytea), public.first_login_setup_exists(bytea),
    public.first_login_lock_setup(bytea,bytea), public.first_login_finish(uuid,bytea)
FROM PUBLIC;

-- The appliance grants the NOBYPASSRLS application role exact runtime entry points
-- via its normal configuration. Supabase Data API identities cannot invoke them.
DO $grants$
DECLARE identity name;
BEGIN
    FOR identity IN SELECT rolname FROM pg_catalog.pg_roles
                    WHERE rolname IN ('anon', 'authenticated', 'service_role') LOOP
        EXECUTE format('REVOKE ALL ON edutalent_internal.first_login_credentials, edutalent_internal.first_login_audit FROM %I', identity);
        EXECUTE format('REVOKE ALL ON FUNCTION edutalent_internal.can_manage_first_login(uuid),
            public.first_login_issue(uuid,bytea), public.first_login_reissue(uuid,bytea),
            public.first_login_unclaimed(), public.first_login_pending(uuid),
            public.first_login_begin(uuid,bytea,bytea), public.first_login_setup_exists(bytea),
            public.first_login_lock_setup(bytea,bytea), public.first_login_finish(uuid,bytea) FROM %I', identity);
    END LOOP;
    IF EXISTS(SELECT FROM pg_catalog.pg_roles WHERE rolname='edutalent_app') THEN
        GRANT EXECUTE ON FUNCTION
            public.first_login_issue(uuid,bytea), public.first_login_reissue(uuid,bytea),
            public.first_login_unclaimed(), public.first_login_pending(uuid),
            public.first_login_begin(uuid,bytea,bytea), public.first_login_setup_exists(bytea),
            public.first_login_lock_setup(bytea,bytea), public.first_login_finish(uuid,bytea)
        TO edutalent_app;
    END IF;
END
$grants$;
