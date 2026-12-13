-- Only the application backend can call these narrowly scoped recovery functions.
DO $guard$
BEGIN
 IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname=current_user AND (rolbypassrls OR rolsuper)) THEN
   RAISE EXCEPTION 'password recovery requires the controlled migration identity';
 END IF;
END
$guard$;

CREATE TABLE edutalent_internal.password_recovery (
 user_id uuid PRIMARY KEY REFERENCES public.users(id) ON DELETE CASCADE,
 backup_digest bytea UNIQUE CHECK (octet_length(backup_digest)=32),
 ticket_digest bytea UNIQUE CHECK (octet_length(ticket_digest)=32),
 ticket_phone text,
 ticket_until timestamptz,
 reset_at timestamptz,
 CHECK ((ticket_digest IS NULL) = (ticket_until IS NULL))
);
CREATE TABLE edutalent_internal.recovery_sms (
 browser_digest bytea PRIMARY KEY CHECK (octet_length(browser_digest)=32),
 user_id uuid NOT NULL UNIQUE REFERENCES public.users(id) ON DELETE CASCADE,
 phone text NOT NULL,
 code_digest bytea NOT NULL CHECK (octet_length(code_digest)=32),
 sent boolean NOT NULL DEFAULT false,
 until_at timestamptz NOT NULL,
 attempts integer NOT NULL DEFAULT 0
);
CREATE TABLE edutalent_internal.recovery_budget (
 bucket text PRIMARY KEY, until_at timestamptz NOT NULL, hits integer NOT NULL
);
CREATE INDEX recovery_budget_expiry_idx ON edutalent_internal.recovery_budget (until_at);
ALTER TABLE edutalent_internal.password_recovery ENABLE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.password_recovery FORCE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.recovery_sms ENABLE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.recovery_sms FORCE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.recovery_budget ENABLE ROW LEVEL SECURITY;
ALTER TABLE edutalent_internal.recovery_budget FORCE ROW LEVEL SECURITY;

CREATE FUNCTION edutalent_internal.recovery_eligible(uid uuid)
RETURNS boolean LANGUAGE sql STABLE SET search_path=pg_catalog AS $$
 SELECT EXISTS (
   SELECT 1 FROM public.users u JOIN public.roles r ON r.id=u.role_id
   WHERE u.id=uid AND u.is_active AND r.name::text IN ('Student','Parent','Teacher','SchoolManager','PlatformAdmin')
   AND NOT EXISTS (SELECT 1 FROM edutalent_internal.first_login_credentials c WHERE c.user_id=uid AND c.claimed_at IS NULL)
 );
$$;

CREATE FUNCTION edutalent_internal.recovery_phone(candidate text)
RETURNS uuid LANGUAGE sql STABLE SET search_path=pg_catalog AS $$
 SELECT u.id FROM public.users u JOIN public.roles r ON r.id=u.role_id JOIN auth.users a ON a.id=u.id
 WHERE u.phone_number=candidate AND (to_jsonb(a)->>'phone_confirmed_at') IS NOT NULL
 AND '+' || ltrim(to_jsonb(a)->>'phone','+')=candidate
 AND r.name::text IN ('Student','Parent','Teacher')
 AND edutalent_internal.recovery_eligible(u.id);
$$;

CREATE FUNCTION public.edu_recovery_budget(bucket_key text, max_hits integer, seconds integer)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE count_hits integer;
BEGIN
 IF random()<0.02 THEN
   DELETE FROM edutalent_internal.recovery_budget b WHERE b.bucket IN (
     SELECT d.bucket FROM edutalent_internal.recovery_budget d
     WHERE d.until_at<clock_timestamp()-interval '10 minutes'
     ORDER BY d.until_at LIMIT 128 FOR UPDATE SKIP LOCKED
   );
 END IF;
 INSERT INTO edutalent_internal.recovery_budget AS b VALUES (bucket_key, clock_timestamp()+make_interval(secs=>seconds), 1)
   ON CONFLICT (bucket) DO UPDATE SET
     hits=CASE WHEN b.until_at<=clock_timestamp() THEN 1 ELSE least(b.hits+1, 1000000) END,
     until_at=CASE WHEN b.until_at<=clock_timestamp() THEN excluded.until_at ELSE b.until_at END
 RETURNING hits INTO count_hits;
 RETURN count_hits<=max_hits;
END
$$;

CREATE FUNCTION public.edu_recovery_enroll(uid uuid, backup bytea)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
BEGIN
 PERFORM 1 FROM public.users WHERE id=uid FOR UPDATE;
 IF NOT edutalent_internal.recovery_eligible(uid) THEN RETURN false; END IF;
 INSERT INTO edutalent_internal.password_recovery(user_id,backup_digest)
 VALUES(uid,backup) ON CONFLICT (user_id) DO UPDATE
 SET backup_digest=excluded.backup_digest,ticket_digest=NULL,ticket_phone=NULL,ticket_until=NULL;
 DELETE FROM edutalent_internal.recovery_sms WHERE user_id=uid;
 RETURN true;
END
$$;

CREATE FUNCTION public.edu_recovery_start_sms(candidate text, browser bytea, code bytea)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE uid uuid := edutalent_internal.recovery_phone(candidate);
BEGIN
 IF uid IS NULL OR candidate !~ '^\+989[0-9]{9}$' THEN RETURN false; END IF;
 PERFORM 1 FROM public.users WHERE id=uid FOR UPDATE;
 IF edutalent_internal.recovery_phone(candidate) IS DISTINCT FROM uid THEN RETURN false; END IF;
 INSERT INTO edutalent_internal.recovery_sms AS s(browser_digest,user_id,phone,until_at,code_digest)
 VALUES(browser,uid,candidate,clock_timestamp()+interval '5 minutes',code)
 ON CONFLICT (user_id) DO UPDATE SET browser_digest=excluded.browser_digest,
 phone=excluded.phone, until_at=excluded.until_at, code_digest=excluded.code_digest, sent=false, attempts=0
 WHERE s.until_at <= clock_timestamp()+interval '4 minutes';
 RETURN FOUND;
END
$$;

CREATE FUNCTION public.edu_recovery_bind_sms(browser bytea, code bytea)
RETURNS boolean LANGUAGE sql SECURITY DEFINER SET search_path=pg_catalog AS $$
 WITH bound AS (
 UPDATE edutalent_internal.recovery_sms SET sent=true
 WHERE browser_digest=browser AND code_digest=code AND until_at>clock_timestamp() AND NOT sent RETURNING 1
 ) SELECT EXISTS (SELECT FROM bound);
$$;

CREATE FUNCTION public.edu_recovery_prove(proof bytea, sms_code bytea, ticket bytea)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE uid uuid; verified_phone text; expected bytea;
BEGIN
 IF sms_code IS NULL THEN
   SELECT user_id INTO uid FROM edutalent_internal.password_recovery WHERE backup_digest=proof;
 ELSE
   SELECT user_id INTO uid FROM edutalent_internal.recovery_sms WHERE browser_digest=proof;
 END IF;
 IF uid IS NULL THEN RETURN false; END IF;
 PERFORM 1 FROM public.users WHERE id=uid FOR UPDATE;
 IF NOT edutalent_internal.recovery_eligible(uid) THEN RETURN false; END IF;
 IF sms_code IS NULL THEN
   UPDATE edutalent_internal.password_recovery SET backup_digest=NULL WHERE user_id=uid AND backup_digest=proof;
 ELSE
   UPDATE edutalent_internal.recovery_sms s SET attempts=s.attempts+1
   WHERE s.user_id=uid AND s.browser_digest=proof AND s.sent AND s.until_at>clock_timestamp()
     AND s.attempts<5 AND edutalent_internal.recovery_phone(s.phone)=uid
   RETURNING s.phone,s.code_digest INTO verified_phone,expected;
   IF NOT FOUND OR expected IS DISTINCT FROM sms_code THEN RETURN false; END IF;
   DELETE FROM edutalent_internal.recovery_sms WHERE browser_digest=proof;
 END IF;
 IF NOT FOUND THEN RETURN false; END IF;
 INSERT INTO edutalent_internal.password_recovery(user_id,ticket_digest,ticket_phone,ticket_until)
 VALUES(uid,ticket,verified_phone,clock_timestamp()+interval '10 minutes')
 ON CONFLICT (user_id) DO UPDATE SET ticket_digest=excluded.ticket_digest,
 ticket_phone=excluded.ticket_phone,ticket_until=excluded.ticket_until;
 RETURN true;
END
$$;

CREATE FUNCTION public.edu_recovery_ticket(ticket bytea)
RETURNS uuid LANGUAGE sql SECURITY DEFINER STABLE SET search_path=pg_catalog AS $$
 SELECT r.user_id FROM edutalent_internal.password_recovery r
 WHERE r.ticket_digest=ticket AND r.ticket_until>statement_timestamp()
 AND edutalent_internal.recovery_eligible(r.user_id)
 AND (r.ticket_phone IS NULL OR edutalent_internal.recovery_phone(r.ticket_phone)=r.user_id);
$$;

CREATE FUNCTION public.edu_recovery_consume(ticket bytea)
RETURNS uuid LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE uid uuid := public.edu_recovery_ticket(ticket);
BEGIN
 IF uid IS NULL THEN RETURN NULL; END IF;
 PERFORM 1 FROM public.users WHERE id=uid FOR UPDATE;
 IF public.edu_recovery_ticket(ticket) IS DISTINCT FROM uid THEN RETURN NULL; END IF;
 UPDATE edutalent_internal.password_recovery SET ticket_digest=NULL,ticket_until=NULL,
 ticket_phone=NULL,backup_digest=NULL,reset_at=clock_timestamp()
 WHERE user_id=uid AND ticket_digest=ticket AND ticket_until>clock_timestamp();
 IF NOT FOUND THEN RETURN NULL; END IF;
 DELETE FROM edutalent_internal.recovery_sms WHERE user_id=uid;
 RETURN uid;
END
$$;

CREATE FUNCTION public.edu_recovery_session_current(uid uuid, issued bigint)
RETURNS boolean LANGUAGE sql SECURITY DEFINER STABLE SET search_path=pg_catalog AS $$
 SELECT NOT EXISTS (
   SELECT 1 FROM edutalent_internal.password_recovery WHERE user_id=uid AND reset_at IS NOT NULL
   AND (issued IS NULL OR issued<=floor(extract(epoch FROM reset_at))::bigint)
 );
$$;

DO $grant$
DECLARE f regprocedure; principal text;
BEGIN
 FOR f IN SELECT oid::regprocedure FROM pg_proc WHERE pronamespace='public'::regnamespace
   AND proname LIKE 'edu\_recovery\_%'
 LOOP
   EXECUTE format('REVOKE ALL ON FUNCTION %s FROM PUBLIC', f);
   FOREACH principal IN ARRAY ARRAY['anon','authenticated','service_role'] LOOP
     IF EXISTS (SELECT FROM pg_roles WHERE rolname=principal) THEN
       EXECUTE format('REVOKE ALL ON FUNCTION %s FROM %I',f,principal);
     END IF;
   END LOOP;
   IF EXISTS (SELECT FROM pg_roles WHERE rolname='edutalent_app') THEN
     EXECUTE format('GRANT EXECUTE ON FUNCTION %s TO edutalent_app',f);
   END IF;
 END LOOP;
END
$grant$;
