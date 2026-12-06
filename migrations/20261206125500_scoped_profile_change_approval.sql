-- Exact-school approval. Decisions and application writes commit together.
-- The canonical app email is used by the login bridge; no provider schema
-- or credential is changed by an account profile request.
DO $owner$
BEGIN
    IF NOT EXISTS (SELECT FROM public.edutalent_migration_files
                   WHERE path = 'migrations/20260103000001_enable_rls_policies.sql') THEN
        RAISE EXCEPTION 'profile approval migration requires legacy RLS policies to be applied first';
    END IF;
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = current_user AND (rolsuper OR rolbypassrls)) THEN
        RAISE EXCEPTION 'profile approval migration requires the controlled migration owner';
    END IF;
END $owner$;

ALTER TABLE public.profile_change_requests
    ADD COLUMN IF NOT EXISTS request_school_id uuid,
    ADD COLUMN IF NOT EXISTS request_role text,
    ADD COLUMN IF NOT EXISTS approval_role text,
    ADD COLUMN IF NOT EXISTS prior_fields jsonb,
    ADD COLUMN IF NOT EXISTS rejection_reason text,
    ADD COLUMN IF NOT EXISTS updated_at timestamptz NOT NULL DEFAULT NOW();

CREATE UNIQUE INDEX IF NOT EXISTS users_profile_email_casefold_key
    ON public.users (lower(btrim(email)));

CREATE INDEX IF NOT EXISTS pcr_approval_inbox_idx
    ON public.profile_change_requests(request_school_id, approval_role, created_at DESC, id DESC)
    WHERE status = 'PENDING';

-- Legacy pending rows did not record an authoritative role/school/value
-- snapshot. Preserve history, but never turn them into approvable changes.
UPDATE public.profile_change_requests
SET status='REJECTED', decided_at=NOW(), rejection_reason='Please submit a new, scoped profile change request.'
WHERE status='PENDING' AND request_school_id IS NULL;

ALTER TABLE public.profile_change_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.profile_change_requests FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS pcr_select_policy ON public.profile_change_requests;
DROP POLICY IF EXISTS pcr_insert_policy ON public.profile_change_requests;
DROP POLICY IF EXISTS pcr_update_policy ON public.profile_change_requests;
DROP POLICY IF EXISTS pcr_self_read ON public.profile_change_requests;
CREATE POLICY pcr_self_read ON public.profile_change_requests FOR SELECT
    USING (user_id = public.get_user_id() AND requested_by = public.get_user_id());

CREATE OR REPLACE FUNCTION edutalent_internal.profile_target_approver(p_role text)
RETURNS text LANGUAGE sql IMMUTABLE SET search_path = pg_catalog, public AS $$
    SELECT CASE WHEN p_role IN ('Parent','Teacher','Student') THEN 'SchoolManager'
                WHEN p_role = 'SchoolManager' THEN 'PlatformAdmin' END;
$$;
REVOKE ALL ON FUNCTION edutalent_internal.profile_target_approver(text) FROM PUBLIC;

CREATE OR REPLACE FUNCTION public.profile_request_approval_role()
RETURNS text LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public AS $$
    SELECT edutalent_internal.profile_target_approver(actor_role.name::text)
    FROM public.users actor JOIN public.roles actor_role ON actor_role.id=actor.role_id
    WHERE actor.id=public.get_user_id() AND actor.is_active
      AND actor.school_id=public.get_school_id() AND actor_role.name::text=public.get_role()
      AND NOT public.get_elevated_operation()
      AND EXISTS (
        SELECT 1 FROM public.users approver JOIN public.roles approver_role ON approver_role.id=approver.role_id
        WHERE approver.is_active AND approver.id<>actor.id AND approver.school_id=actor.school_id
          AND approver_role.name::text=edutalent_internal.profile_target_approver(actor_role.name::text)
      );
$$;

CREATE OR REPLACE FUNCTION public.submit_scoped_profile_change(p_diff jsonb)
RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public AS $$
DECLARE
    actor public.users%ROWTYPE;
    chosen_role text;
    requester_role text := public.get_role();
    prior jsonb;
    new_id uuid;
BEGIN
    SELECT * INTO actor FROM public.users
    WHERE id=public.get_user_id() AND is_active AND school_id=public.get_school_id() FOR SHARE;
    chosen_role := public.profile_request_approval_role();
    IF NOT FOUND OR chosen_role IS NULL THEN
        RAISE EXCEPTION 'no active in-school profile approver is available' USING ERRCODE='42501';
    END IF;
    IF jsonb_typeof(p_diff) IS DISTINCT FROM 'object' OR p_diff='{}'::jsonb
       OR octet_length(p_diff::text)>16384
       OR (p_diff - ARRAY['name','email','phone_number']) <> '{}'::jsonb
       OR (p_diff ? 'name' AND (jsonb_typeof(p_diff->'name')<>'string'
            OR btrim(p_diff->>'name')<>p_diff->>'name' OR length(p_diff->>'name')=0
            OR octet_length(p_diff->>'name')>200 OR p_diff->>'name' ~ '[[:cntrl:]]'))
       OR (p_diff ? 'email' AND (jsonb_typeof(p_diff->'email')<>'string'
            OR lower(btrim(p_diff->>'email'))<>p_diff->>'email'
            OR octet_length(p_diff->>'email')>320 OR p_diff->>'email' !~ '^[^@[:space:]]+@[^@[:space:]]+\.[^@[:space:]]+$'))
       OR (p_diff ? 'phone_number' AND p_diff->'phone_number'<>'null'::jsonb
            AND (jsonb_typeof(p_diff->'phone_number')<>'string'
                 OR p_diff->>'phone_number' !~ '^\+[1-9][0-9]{7,14}$')) THEN
        RAISE EXCEPTION 'invalid profile change fields' USING ERRCODE='22023';
    END IF;
    SELECT jsonb_object_agg(field.key, full_profile.data->field.key) INTO prior
    FROM jsonb_object_keys(p_diff) AS field(key)
    CROSS JOIN (SELECT jsonb_build_object('name',actor.name,'email',actor.email,'phone_number',actor.phone_number) AS data) full_profile;
    IF prior = p_diff THEN
        RAISE EXCEPTION 'profile changes must differ from the current profile' USING ERRCODE='22023';
    END IF;
    INSERT INTO public.profile_change_requests
        (user_id, requested_by, payload_diff, request_school_id, request_role, approval_role, prior_fields)
    VALUES(actor.id,actor.id,p_diff,actor.school_id,requester_role,chosen_role,prior)
    RETURNING id INTO new_id;
    INSERT INTO public.audit_logs(actor_id,action,entity,entity_id,"after")
    VALUES(actor.id,'request_profile_change','profile_change_request',new_id,jsonb_build_object('approval_role',chosen_role));
    RETURN new_id;
END;
$$;

CREATE OR REPLACE FUNCTION public.list_scoped_profile_changes(p_inbox boolean, p_id uuid)
RETURNS SETOF jsonb LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, public AS $$
    SELECT jsonb_build_object(
        'id',request.id,'user',jsonb_build_object('id',target.id,'name',target.name,'email',target.email),
        'requested_by',jsonb_build_object('id',target.id,'name',target.name,'email',target.email),
        'payload_diff',request.payload_diff,'status',initcap(request.status::text),
        'decided_by',CASE WHEN decider.id IS NOT NULL THEN jsonb_build_object('id',decider.id,'name',decider.name,'email','') END,
        'decided_at',request.decided_at,'created_at',request.created_at,
        'approval_role',request.approval_role,'rejection_reason',request.rejection_reason
    )
    FROM public.users actor JOIN public.roles actor_role ON actor_role.id=actor.role_id
    JOIN public.profile_change_requests request ON request.user_id=request.requested_by
    JOIN public.users target ON target.id=request.user_id
    JOIN public.roles target_role ON target_role.id=target.role_id
    LEFT JOIN public.users decider ON decider.id=request.decided_by
    WHERE actor.id=public.get_user_id() AND actor.is_active
      AND actor.school_id=public.get_school_id() AND actor_role.name::text=public.get_role()
      AND NOT public.get_elevated_operation()
      AND (p_id IS NULL OR request.id=p_id)
      AND (CASE WHEN p_inbox THEN
          request.status='PENDING' AND request.approval_role=actor_role.name::text
          AND request.approval_role=edutalent_internal.profile_target_approver(request.request_role)
          AND target.id<>actor.id AND target.is_active AND request.request_school_id=actor.school_id
          AND target.school_id=actor.school_id AND target_role.name::text=request.request_role
        ELSE target.id=actor.id END)
    ORDER BY request.created_at DESC, request.id DESC
    LIMIT 100;
$$;

CREATE OR REPLACE FUNCTION public.decide_scoped_profile_change(
    p_id uuid, p_status public.pcr_status, p_reason text
)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public AS $$
DECLARE
    request public.profile_change_requests%ROWTYPE;
    acting public.users%ROWTYPE;
    target public.users%ROWTYPE;
    acting_role text;
    target_role text;
    current_fields jsonb;
BEGIN
    IF p_status IS NULL OR p_status='PENDING'
       OR (p_reason IS NOT NULL AND (octet_length(p_reason)>1000 OR p_reason ~ '[[:cntrl:]]')) THEN
        RAISE EXCEPTION 'invalid profile decision' USING ERRCODE='22023';
    END IF;
    SELECT * INTO request FROM public.profile_change_requests WHERE id=p_id AND status='PENDING' FOR UPDATE;
    IF NOT FOUND OR request.approval_role IS NULL OR request.prior_fields IS NULL
       OR request.requested_by<>request.user_id OR request.user_id=public.get_user_id()
       OR request.approval_role IS DISTINCT FROM public.get_role()
       OR request.request_school_id IS DISTINCT FROM public.get_school_id()
       OR public.get_elevated_operation() THEN RETURN false; END IF;

    -- All approval paths lock accounts in the same order.
    PERFORM id FROM public.users WHERE id IN (request.user_id,public.get_user_id()) ORDER BY id FOR UPDATE;
    SELECT * INTO acting FROM public.users WHERE id=public.get_user_id();
    SELECT * INTO target FROM public.users WHERE id=request.user_id;
    SELECT name::text INTO acting_role FROM public.roles WHERE id=acting.role_id;
    SELECT name::text INTO target_role FROM public.roles WHERE id=target.role_id;
    IF acting.is_active IS DISTINCT FROM true OR target.is_active IS DISTINCT FROM true
       OR acting.school_id IS DISTINCT FROM request.request_school_id
       OR target.school_id IS DISTINCT FROM request.request_school_id
       OR target_role IS DISTINCT FROM request.request_role
       OR acting_role IS DISTINCT FROM edutalent_internal.profile_target_approver(target_role)
       OR acting_role IS DISTINCT FROM public.get_role() THEN RETURN false; END IF;

    IF p_status='APPROVED' THEN
        SELECT jsonb_object_agg(field.key, full_profile.data->field.key) INTO current_fields
        FROM jsonb_object_keys(request.payload_diff) AS field(key)
        CROSS JOIN (SELECT jsonb_build_object('name',target.name,'email',target.email,'phone_number',target.phone_number) AS data) full_profile;
        IF current_fields IS DISTINCT FROM request.prior_fields THEN
            RAISE EXCEPTION 'profile changed after the request' USING ERRCODE='40001';
        END IF;
        UPDATE public.users
        SET name=CASE WHEN request.payload_diff?'name' THEN request.payload_diff->>'name' ELSE name END,
            email=CASE WHEN request.payload_diff?'email' THEN request.payload_diff->>'email' ELSE email END,
            phone_number=CASE WHEN request.payload_diff?'phone_number' THEN request.payload_diff->>'phone_number' ELSE phone_number END,
            updated_at=NOW()
        WHERE id=target.id;
    END IF;
    UPDATE public.profile_change_requests SET status=p_status,decided_by=acting.id,decided_at=NOW(),
        rejection_reason=CASE WHEN p_status='REJECTED' THEN nullif(btrim(p_reason),'') END
    WHERE id=p_id;
    INSERT INTO public.audit_logs(actor_id,action,entity,entity_id,"after")
    VALUES(acting.id,'decide_profile_change','profile_change_request',p_id,jsonb_build_object('status',p_status,'target_user_id',target.id));
    RETURN true;
END;
$$;

REVOKE ALL ON FUNCTION public.profile_request_approval_role(), public.submit_scoped_profile_change(jsonb),
    public.list_scoped_profile_changes(boolean,uuid), public.decide_scoped_profile_change(uuid,public.pcr_status,text) FROM PUBLIC;
DO $access$
DECLARE principal text;
BEGIN
    FOREACH principal IN ARRAY ARRAY['anon','authenticated'] LOOP
        IF EXISTS (SELECT FROM pg_roles WHERE rolname=principal) THEN
            EXECUTE format('REVOKE ALL ON TABLE public.profile_change_requests FROM %I',principal);
            EXECUTE format('REVOKE ALL ON FUNCTION public.profile_request_approval_role(), public.submit_scoped_profile_change(jsonb), public.list_scoped_profile_changes(boolean,uuid), public.decide_scoped_profile_change(uuid,public.pcr_status,text), edutalent_internal.profile_target_approver(text) FROM %I',principal);
        END IF;
    END LOOP;
END $access$;

-- The app role may update account records for legitimate management work, but
-- cannot write its own governed profile fields or bypass manager approvers.
CREATE OR REPLACE FUNCTION public.guard_governed_self_profile_edits()
RETURNS trigger LANGUAGE plpgsql SET search_path = pg_catalog, public AS $$
BEGIN
    IF (NEW.name,NEW.email,NEW.phone_number) IS NOT DISTINCT FROM (OLD.name,OLD.email,OLD.phone_number)
       OR (current_user<>session_user AND EXISTS (
            SELECT 1 FROM pg_roles WHERE rolname=current_user AND (rolsuper OR rolbypassrls)
       )) THEN
        RETURN NEW;
    END IF;
    IF (OLD.id=public.get_user_id() AND public.get_role() IN ('Parent','Student','Teacher','SchoolManager'))
       OR (public.get_role()='SchoolManager' AND EXISTS (
            SELECT FROM public.roles role_row WHERE role_row.id=OLD.role_id
              AND role_row.name::text IN ('SchoolManager','PlatformAdmin')
       )) THEN
        RAISE EXCEPTION 'profile fields require the scoped approval workflow' USING ERRCODE='42501';
    END IF;
    RETURN NEW;
END;
$$;
REVOKE ALL ON FUNCTION public.guard_governed_self_profile_edits() FROM PUBLIC;
DROP TRIGGER IF EXISTS governed_self_profile_edits ON public.users;
CREATE TRIGGER governed_self_profile_edits BEFORE UPDATE OF name,email,phone_number ON public.users
FOR EACH ROW EXECUTE FUNCTION public.guard_governed_self_profile_edits();
