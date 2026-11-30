-- ET-UX-03: bounded read-only recovery eligibility projection.
-- PlatformAdmin cannot read assignments/custom assignments through ordinary RLS.
-- Reuse the established active, non-elevated actor boundary without granting
-- catalog visibility, returning only grouped policy snapshots and counts.
CREATE FUNCTION public.preview_assignment_personalization_recovery_admin(
    p_job_id UUID,
    p_school_id UUID,
    p_teacher_user_id UUID,
    p_assignment_id UUID,
    p_regenerate BOOLEAN
)
RETURNS TABLE (
    original_profile TEXT,
    original_model TEXT,
    original_scope TEXT,
    original_version INTEGER,
    original_delivery TEXT,
    current_profile TEXT,
    current_scope TEXT,
    current_version INTEGER,
    current_delivery TEXT,
    count BIGINT
)
LANGUAGE plpgsql
STABLE
SECURITY DEFINER
SET search_path = pg_catalog, public
AS $preview$
BEGIN
    PERFORM public.assignment_personalization_assert_platform_admin();

    IF p_regenerate IS NULL
       OR (p_regenerate AND p_job_id IS NULL AND p_school_id IS NULL)
       OR (p_job_id IS NOT NULL AND (
           p_school_id IS NOT NULL OR p_teacher_user_id IS NOT NULL
           OR p_assignment_id IS NOT NULL
       )) THEN
        RAISE EXCEPTION 'Explicit recovery context required' USING ERRCODE = '42501';
    END IF;

    RETURN QUERY
        WITH candidates AS (
            SELECT job.llm_profile_id AS original_profile,
                   job.model_name AS original_model,
                   job.policy_scope AS original_scope,
                   job.policy_version AS original_version,
                   job.delivery_policy AS original_delivery,
                   effective.llm_profile_id AS current_profile,
                   effective.policy_scope AS current_scope,
                   effective.policy_version AS current_version,
                   effective.delivery_policy AS current_delivery
            FROM public.assignment_personalization_jobs job
            JOIN public.assignments assignment ON assignment.id = job.assignment_id
            JOIN public.custom_assignments custom_assignment
              ON custom_assignment.assignment_id = job.assignment_id
             AND custom_assignment.student_id = job.student_id
            CROSS JOIN LATERAL public.resolve_assignment_personalization_policy_v2(
                job.school_id, job.requested_by
            ) effective
            WHERE job.status IN ('failed', 'cancelled')
              AND assignment.status = 'Published'::assignment_status
              AND custom_assignment.prompt_ctx IS NULL
              AND effective.enabled AND NOT effective.paused
              AND (p_job_id IS NULL OR job.id = p_job_id)
              AND (p_school_id IS NULL OR job.school_id = p_school_id)
              AND (p_teacher_user_id IS NULL OR job.requested_by = p_teacher_user_id)
              AND (p_assignment_id IS NULL OR job.assignment_id = p_assignment_id)
              AND NOT EXISTS (
                  SELECT 1 FROM public.assignment_personalization_jobs newer
                  WHERE newer.assignment_id = job.assignment_id
                    AND newer.student_id = job.student_id
                    AND newer.profile_name = job.profile_name
                    AND newer.profile_version = job.profile_version
                    AND newer.execution_generation > job.execution_generation
              )
              -- Regeneration additionally revalidates active teaching and
              -- enrollment relationships, exactly as the existing mutation.
              AND (NOT p_regenerate OR EXISTS (
                  SELECT 1
                  FROM public.teachers teacher
                  JOIN public.users teacher_user ON teacher_user.id = teacher.user_id
                  JOIN public.roles teacher_role ON teacher_role.id = teacher_user.role_id
                  JOIN public.class_sections class_section ON class_section.id = job.class_section_id
                      AND class_section.id = assignment.class_section_id
                      AND class_section.school_id = job.school_id
                  JOIN public.teaching_assignments teaching_assignment
                    ON teaching_assignment.teacher_id = teacher.id
                   AND teaching_assignment.class_section_id = assignment.class_section_id
                  JOIN public.students student ON student.id = job.student_id
                      AND student.school_id = job.school_id
                  JOIN public.users student_user ON student_user.id = student.user_id
                      AND student_user.school_id = job.school_id
                  JOIN public.enrollments enrollment
                    ON enrollment.student_id = student.id
                   AND enrollment.class_section_id = assignment.class_section_id
                  WHERE teacher.user_id = job.requested_by
                    AND teacher.id = assignment.teacher_id
                    AND teacher.school_id = job.school_id
                    AND teacher_user.is_active AND student_user.is_active
                    AND teacher_role.name::text = 'Teacher'
              ))
            ORDER BY job.created_at, job.id
            LIMIT CASE WHEN p_job_id IS NULL THEN 100 ELSE 1 END
        )
        SELECT candidates.original_profile,
               candidates.original_model,
               candidates.original_scope,
               candidates.original_version,
               candidates.original_delivery,
               candidates.current_profile,
               candidates.current_scope,
               candidates.current_version,
               candidates.current_delivery, COUNT(*) AS count
        FROM candidates
        GROUP BY candidates.original_profile,
                 candidates.original_model,
                 candidates.original_scope,
                 candidates.original_version,
                 candidates.original_delivery,
                 candidates.current_profile,
                 candidates.current_scope,
                 candidates.current_version,
                 candidates.current_delivery
        ORDER BY candidates.original_profile,
                 candidates.original_model,
                 candidates.original_scope,
                 candidates.original_version,
                 candidates.original_delivery,
                 candidates.current_profile,
                 candidates.current_scope,
                 candidates.current_version,
                 candidates.current_delivery;
END
$preview$;

REVOKE ALL ON FUNCTION public.preview_assignment_personalization_recovery_admin(
    UUID, UUID, UUID, UUID, BOOLEAN
) FROM PUBLIC;

COMMENT ON FUNCTION public.preview_assignment_personalization_recovery_admin(
    UUID, UUID, UUID, UUID, BOOLEAN
) IS 'Read-only, bounded PlatformAdmin recovery eligibility and policy snapshot projection; does not lock or mutate jobs, expose prompts, or grant catalog access.';
