import { test, expect, type APIRequestContext, type Page } from '@playwright/test';
import { createHash, randomUUID } from 'node:crypto';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors, allowHttpResponse } from '../fixtures/console-guard';

// Real Dioxus application and real private Storage; no model provider calls.
// Dedicated fixture per desktop/mobile project, school opt-in starts OFF.
type Requests = Pick<APIRequestContext, 'get' | 'post'>;
const origin = new URL(process.env.E2E_BASE_URL ?? 'http://127.0.0.1:8080');
function api(page: Page): Requests {
  const request = page.context().request;
  const call = async (method: 'get' | 'post', path: string, options: any = {}) => {
    const target = new URL(path, origin);
    const headers = { ...options.headers };
    if (target.origin === origin.origin && origin.protocol === 'http:'
        && ['localhost', '127.0.0.1'].includes(origin.hostname)) {
      headers.cookie = (await page.context().cookies())
        .filter(cookie => cookie.domain === origin.hostname && target.pathname.startsWith(cookie.path))
        .map(cookie => `${cookie.name}=${cookie.value}`).join('; ');
    }
    return request[method](path, { ...options, headers, maxRedirects: 0 });
  };
  return { get: (path, options) => call('get', path, options),
           post: (path, options) => call('post', path, options) };
}
async function login(page: Page, email: string) {
  const neutral = await page.goto('/healthz');
  expect(neutral?.ok()).toBeTruthy();
  const response = await api(page).post('/api/auth/login', {
    data: { email, password: 'e2e-password' },
  });
  expect(response.ok(), `failed to log in ${email}: ${response.status()}`).toBeTruthy();
}

function onePagePdf(): Buffer {
  let content = '%PDF-1.4\n';
  const offsets = [0];
  for (const [i, object] of [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ].entries()) {
    offsets.push(Buffer.byteLength(content));
    content += `${i + 1} 0 obj\n${object}\nendobj\n`;
  }
  const xref = Buffer.byteLength(content);
  content += 'xref\n0 4\n0000000000 65535 f \n';
  content += offsets.slice(1).map(n => `${String(n).padStart(10, '0')} 00000 n \n`).join('');
  content += `trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(content);
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});
test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

test('student PDF and teacher-approved rubric cannot bypass disabled school inference @smoke @final @teacher @student @ai-grading @security', async ({ page, browser }, info) => {
  test.setTimeout(120_000);
  const mobile = info.project.name.includes('mobile');
  const suffix = mobile ? '401' : '301';
  const locale = mobile ? 'fa' : 'en';
  const assignmentId = `f1600000-0000-0000-0000-000000000${suffix}`;
  const assignmentTitle = `E2E Native PDF Gate ${suffix}`;
  const buffer = onePagePdf();

  await page.addInitScript(selected => {
    localStorage.setItem('edutalent_locale', selected);
  }, locale);
  await login(page, 'e2e-attachment-student@example.test');
  const request = api(page);
  const reserve = await request.post('/api/submissions/attachments/reserve', {
    data: {
      input: {
        assignment_id: assignmentId,
        request_id: randomUUID(),
        filename: 'math-answer.pdf',
        media_type: 'application/pdf',
        byte_size: buffer.length,
        sha256: createHash('sha256').update(buffer).digest('hex'),
      },
    },
  });
  expect(reserve.ok(), `reserve failed: ${reserve.status()}`).toBeTruthy();
  const { id: attachmentId } = await reserve.json();

  const upload = await request.post(
    `/api/submissions/attachments/upload?id=${attachmentId}`, {
      data: buffer,
      headers: { 'content-type': 'application/pdf' },
    },
  );
  expect(upload.ok(), `private PDF upload failed: ${upload.status()}`).toBeTruthy();
  const finalize = await request.post('/api/submissions/finalize', {
    data: {
      assignment_id: assignmentId,
      content: 'My typed mathematical reasoning is included with the PDF.',
      request_id: randomUUID(),
      expected_revision: null,
      attachment_ids: [attachmentId],
    },
  });
  expect(finalize.ok(), `submission finalization failed: ${finalize.status()}`).toBeTruthy();
  const submitted = await request.post('/api/submissions/get_for_assignment', {
    data: { assignment_id: assignmentId },
  });
  expect(submitted.ok()).toBeTruthy();
  const submittedWork = await submitted.json();
  expect(submittedWork.grade).toBeNull();
  expect(submittedWork.revision).toBeTruthy();

  await login(page, 'e2e-attachment-teacher@example.test');
  await page.goto('/dashboard/submissions');
  const card = page.getByText(assignmentTitle, { exact: true }).first()
    .locator('xpath=ancestor::div[contains(@class, "overflow-hidden")][1]');
  await expect(card).toBeVisible();
  await card.getByRole('button').last().click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByTestId('grading-attempt')).toContainText(locale === 'fa' ? 'تلاش ثبت‌شده: 1' : 'Accepted attempt: 1');
  await page.getByRole('dialog').getByTestId('grading-mode-ai').click();
  const panel = dialog.locator('section').filter({
    hasText: locale === 'fa' ? 'دستیار تصحیح هوشمند' : 'AI grading assistant',
  }).last();
  await expect(panel).toBeVisible();
  await expect.poll(() => page.evaluate(() => document.documentElement.dir))
    .toBe(locale === 'fa' ? 'rtl' : 'ltr');
  await expect(panel).toContainText(locale === 'fa' ? 'مجوز مدرسه' : 'school approval');

  const name = panel.getByTestId('rubric-name');
  const points = panel.getByTestId('rubric-points');
  await expect(name.first()).toBeEditable();
  await name.first().fill(locale === 'fa' ? 'استدلال' : 'Reasoning');
  await points.first().fill(locale === 'fa' ? '۱۲' : '12');
  await panel.getByTestId('rubric-add').click();
  await name.nth(1).fill(locale === 'fa' ? 'دقت' : 'Accuracy');
  await points.nth(1).fill(locale === 'fa' ? '۸' : '8');
  await expect(points.first()).toHaveValue(locale === 'fa' ? '۱۲' : '12');
  await expect(points.nth(1)).toHaveValue(locale === 'fa' ? '۸' : '8');
  const approve = panel.getByRole('button', {
    name: locale === 'fa' ? 'تأیید معیارها' : 'Approve rubric',
  });
  await expect(approve).toBeEnabled();
  // Observe the real mutation and its subsequent persisted evidence read.
  // A missing click, rejected approval or stale refresh must fail distinctly.
  const approvalResponse = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/ai-grading/rubrics/approve'
      && response.request().method() === 'POST'
  );
  const [approval] = await Promise.all([approvalResponse, approve.click()]);
  expect(approval.ok(), 'teacher rubric approval: ' + await approval.text()).toBeTruthy();
  const approved = await approval.json();
  expect(approved.custom_assignment_id).toBe(assignmentId);
  expect(approved.grade_scale).toBe(20);
  const criteria = [
    { criterion_id: locale === 'fa' ? 'استدلال' : 'Reasoning', possible_points: 12 },
    { criterion_id: locale === 'fa' ? 'دقت' : 'Accuracy', possible_points: 8 },
  ];
  expect(approved.criteria).toEqual(criteria);
  const persisted = () => request.get('/api/ai-grading/rubrics/current', {
    params: { custom_assignment_id: assignmentId },
  });
  let current = await persisted();
  expect(current.ok()).toBeTruthy();
  expect(await current.json()).toMatchObject({ id: approved.id, criteria });
  await expect(panel.getByTestId('approved-rubric')).toBeVisible();

  // Another school cannot invoke the exact-revision endpoint, even knowing
  // the immutable IDs. A wrong revision must fail before provider access.
  const exactRequest = {
    submission_id: submittedWork.id,
    expected_revision: submittedWork.revision,
    expected_approval_id: approved.id,
  };
  const path = '/api/ai-grading/suggestions/generate-for-review';
  const stale = await request.post(path, {
    data: { ...exactRequest, expected_revision: randomUUID() },
  });
  expect(stale.ok()).toBeFalsy();
  expect(await stale.text()).toContain('grading.stale_submission');
  const outsider = await browser.newContext({ baseURL: origin.origin });
  try {
    const other = await outsider.newPage();
    await login(other, 'e2e-teacher-b@example.test');
    expect((await api(other).post(path, { data: exactRequest })).ok()).toBeFalsy();
    await login(other, 'e2e-student-b@example.test');
    expect((await api(other).post(path, { data: exactRequest })).status()).toBe(403);
  } finally {
    await outsider.close();
  }

  // Revoke through the visible action; history remains immutable and the
  // teacher must explicitly reapprove the edited rubric.
  const revokeResponse = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/ai-grading/rubrics/revoke'
  );
  await panel.getByRole('button', {
    name: locale === 'fa' ? 'لغو تأیید و ویرایش معیارها' : 'Revoke approval and edit rubric',
  }).click();
  const revoked = await revokeResponse;
  expect(revoked.ok()).toBeTruthy();
  expect(await revoked.json()).toBe(true);
  await expect(points.first()).toHaveValue('12');
  await expect(points.nth(1)).toHaveValue('8');
  current = await persisted();
  expect(current.ok()).toBeTruthy();
  expect(await current.json()).toBeNull();
  const again = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/ai-grading/rubrics/approve'
  );
  await approve.click();
  const replacement = await again;
  expect(replacement.ok()).toBeTruthy();
  const reapproved = await replacement.json();
  expect(reapproved.id).not.toBe(approved.id);
  expect(reapproved.criteria).toEqual(criteria);
  const old = await request.post(path, { data: exactRequest });
  expect(old.ok()).toBeFalsy();
  expect(await old.text()).toContain('grading.stale_submission');
  await expect(panel.getByTestId('approved-rubric')).toBeVisible();

  const generate = panel.getByRole('button', {
    name: locale === 'fa' ? 'تولید پیشنهاد نمره' : 'Generate AI suggestion',
  });
  await expect(generate).toBeVisible();
  // The disabled-school decision is a deliberately rejected server function
  // request. Allow only this exact route/status, not arbitrary HTTP errors.
  const denialPath = '/api/ai-grading/suggestions/generate-for-review';
  allowHttpResponse(denialPath, 500);
  const denied = page.waitForResponse(response =>
    new URL(response.url()).pathname === denialPath && response.status() === 500
  );
  await generate.click();
  const denial = await denied;
  expect(denial.request().postDataJSON()).toMatchObject({
    expected_revision: submittedWork.revision,
    expected_approval_id: reapproved.id,
  });
  expect(await denial.text()).toContain('grading.pdf_school_disabled');
  await expect(panel.getByRole('status')).toContainText(
    locale === 'fa' ? 'مدرسه مجوز تصحیح PDF را ندارد' : 'PDF grading is not approved for this school',
  );
  await expect(panel.getByRole('button', {
    name: locale === 'fa' ? 'تأیید و انتشار نمره' : 'Accept & publish grade',
  })).toHaveCount(0);

  // An unreviewed and unauthorized suggestion cannot become an official
  // student-visible grade, even after a full browser round trip.
  await login(page, 'e2e-attachment-student@example.test');
  const after = await api(page).post('/api/submissions/get_for_assignment', {
    data: { assignment_id: assignmentId },
  });
  expect(after.ok()).toBeTruthy();
  expect((await after.json()).grade).toBeNull();

  // A linked Parent must not see an unpublished AI suggestion as a grade.
  // This dedicated Parent belongs only to the attachment fixture school,
  // keeping the existing school-A Parent grade expectations untouched.
  await login(page, 'e2e-attachment-parent@example.test');
  await page.goto('/dashboard/children');
  const childCard = page.getByText('E2E Attachment Student', { exact: true })
    .locator('xpath=ancestor::div[contains(@class, "et-ui-card")][1]');
  await expect(childCard).toBeVisible();
  const gradesResponse = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/parent/scoped/child/grades'
  );
  await childCard.getByRole('button', {
    name: locale === 'fa' ? 'مشاهده نمرات' : 'View Grades',
    exact: true,
  }).click();
  const parentGrades = await gradesResponse;
  expect(parentGrades.ok()).toBeTruthy();
  const rows = await parentGrades.json();
  expect(Array.isArray(rows)).toBeTruthy();
  const publishedPdfGrades = rows.filter((row: { assignment_title?: string; grade?: unknown }) =>
    row.assignment_title === assignmentTitle && row.grade != null
  );
  expect(publishedPdfGrades, 'denied PDF inference must not publish a Parent-visible grade')
    .toHaveLength(0);
  await expect(page.getByRole('dialog')).not.toContainText(assignmentTitle);
});
