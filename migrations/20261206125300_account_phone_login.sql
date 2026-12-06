-- Contact phone is optional for legacy users; a login alias cannot be ambiguous.
ALTER TABLE public.users ADD COLUMN IF NOT EXISTS phone_number text;
ALTER TABLE public.users ADD CONSTRAINT users_phone_number_e164
    CHECK (phone_number IS NULL OR phone_number ~ '^\+[1-9][0-9]{7,14}$');
CREATE UNIQUE INDEX IF NOT EXISTS users_phone_number_unique
    ON public.users (phone_number) WHERE phone_number IS NOT NULL;

-- Only the pre-authentication server path has a use for this function.
-- Use the immutable provider UUID binding even if an approved local email changes.
-- No account details beyond the UUID and provider grant identity are returned.
CREATE FUNCTION public.edutalent_resolve_login_alias(p_alias text, p_phone boolean)
RETURNS TABLE(user_id uuid, provider_email text)
LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog
AS $$
    SELECT u.id, coalesce(a.email, u.email)
      FROM public.users u
      LEFT JOIN auth.users a ON a.id = u.id
     WHERE u.is_active
       AND length(p_alias) <= 320
       AND CASE WHEN p_phone THEN u.phone_number = p_alias
                ELSE lower(btrim(u.email)) = p_alias END
     ORDER BY u.id
     LIMIT 2;
$$;
REVOKE ALL ON FUNCTION public.edutalent_resolve_login_alias(text,boolean) FROM PUBLIC;
DO $restrict$
DECLARE principal text;
BEGIN
    FOREACH principal IN ARRAY ARRAY['anon','authenticated','service_role'] LOOP
        IF EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = principal) THEN
            EXECUTE format(
                'REVOKE ALL ON FUNCTION public.edutalent_resolve_login_alias(text,boolean) FROM %I', principal
            );
        END IF;
    END LOOP;
    IF EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = 'edutalent_app') THEN
        GRANT EXECUTE ON FUNCTION public.edutalent_resolve_login_alias(text,boolean) TO edutalent_app;
    END IF;
END
$restrict$;
