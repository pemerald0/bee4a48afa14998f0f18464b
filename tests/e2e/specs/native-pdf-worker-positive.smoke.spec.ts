import { test, expect, type APIRequestContext, type Page } from '@playwright/test';
import { createHash, randomUUID } from 'node:crypto';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

// Explicitly isolated synthetic-positive CI mode. The release Dioxus app,
// PostgreSQL queue/worker/Teacher RLS, real private Storage, and budget are
// exercised together. In the explicit REAL_GATEWAY CI tier, the real gateway
// transmits the original to a TLS-verified local first-party provider fixture.
// Never treat synthetic provider success as production pedagogical quality.
const origin = new URL(process.env.E2E_BASE_URL ?? 'http://127.0.0.1:8080');

function api(page: Page) {
  const request = page.context().request;
  async function call(method: 'get' | 'post', path: string, options: any = {}) {
    const url = new URL(path, origin);
    const headers = { ...options.headers };
    if (url.origin === origin.origin && origin.protocol === 'http:'
        && ['localhost', '127.0.0.1'].includes(origin.hostname)) {
      headers.cookie = (await page.context().cookies())
        .filter(c => c.domain === origin.hostname && url.pathname.startsWith(c.path))
        .map(c => `${c.name}=${c.value}`).join('; ');
    }
    return request[method](path, { ...options, headers, maxRedirects: 0 });
  }
  return { get: (path: string, options?: any) => call('get', path, options),
           post: (path: string, options?: any) => call('post', path, options) };
}

async function login(page: Page, email: string) {
  const neutral = await page.goto('/healthz');
  expect(neutral?.ok()).toBeTruthy();
  const result = await api(page).post('/api/auth/login', {
    data: { email, password: 'e2e-password' },
  });
  expect(result.ok(), `login failed for ${email}: ${result.status()}`).toBeTruthy();
}

function onePagePdf(): Buffer {
  let body = '%PDF-1.4\n';
  const offsets = [0];
  for (const [i, object] of [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ].entries()) {
    offsets.push(Buffer.byteLength(body));
    body += `${i + 1} 0 obj\n${object}\nendobj\n`;
  }
  const xref = Buffer.byteLength(body);
  body += 'xref\n0 4\n0000000000 65535 f \n';
  body += offsets.slice(1).map(n => `${String(n).padStart(10, '0')} 00000 n \n`).join('');
  return Buffer.from(body + `trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});
test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

test('synthetic original PDF flows through real queue/worker and Teacher decision @native-pdf-positive @security', async ({ page }, info) => {
  expect(process.env.E2E_NATIVE_PDF_POSITIVE).toBe('1');
  test.setTimeout(180_000);
  const mobile = info.project.name.includes('mobile');
  const locale = mobile ? 'fa' : 'en';
  const suffix = mobile ? '801' : '701';
  const action = mobile ? 'reject' : 'accept';
  const assignmentId = `f1600000-0000-0000-0000-000000000${suffix}`;
  const title = `E2E Native PDF Positive ${suffix}`;
  const original = onePagePdf();
  const sha256 = createHash('sha256').update(original).digest('hex');
  await page.addInitScript(value => localStorage.setItem('edutalent_locale', value), locale);

  // Actual Student authentication, private original and immutable submission.
  await login(page, 'e2e-attachment-student@example.test');
  const reserve = await api(page).post('/api/submissions/attachments/reserve', {
    data: { input: {
      assignment_id: assignmentId, request_id: randomUUID(),
      filename: 'synthetic-answer.pdf', media_type: 'application/pdf',
      byte_size: original.length, sha256,
    } },
  });
  expect(reserve.ok(), `reserve: ${reserve.status()}`).toBeTruthy();
  const { id: attachmentId } = await reserve.json();
  const upload = await api(page).post(`/api/submissions/attachments/upload?id=${attachmentId}`, {
    data: original, headers: { 'content-type': 'application/pdf' },
  });
  expect(upload.ok(), `private original: ${upload.status()}`).toBeTruthy();
  const finish = await api(page).post('/api/submissions/finalize', {
    data: {
      assignment_id: assignmentId,
      content: 'Synthetic calculation in the attached original PDF.',
      request_id: randomUUID(),
      expected_revision: null,
      attachment_ids: [attachmentId],
    },
  });
  expect(finish.ok(), `finalize: ${finish.status()}`).toBeTruthy();
  const submitted = await api(page).post('/api/submissions/get_for_assignment', {
    data: { assignment_id: assignmentId },
  });
  expect(submitted.ok()).toBeTruthy();
  const submission = await submitted.json();
  expect(submission.grade).toBeNull();
  expect(submission.id).toBeTruthy();
  expect(submission.revision).toBeTruthy();

  // Only the assigned Teacher approves the precise 20-point rubric.
  await login(page, 'e2e-attachment-teacher@example.test');
  async function openReview() {
    await page.goto('/dashboard/submissions');
    const card = page.getByText(title, { exact: true }).first()
      .locator('xpath=ancestor::div[contains(@class, "overflow-hidden")][1]');
    await expect(card).toBeVisible();
    await card.getByRole('button').last().click();
    await page.getByRole('dialog').getByTestId('grading-mode-ai').click();
    const panel = page.getByRole('dialog').locator('section').filter({
      hasText: mobile ? 'دستیار تصحیح هوشمند' : 'AI grading assistant',
    }).last();
    await expect(panel).toBeVisible();
    return panel;
  }
  let panel = await openReview();
  let currentReads = 0;
  let browserGenerationRequests = 0;
  let navigations = 0;
  page.on('request', request => {
    const path = new URL(request.url()).pathname;
    if (path === '/api/ai-grading/suggestions/current') currentReads++;
    if (path === '/api/ai-grading/suggestions/generate' ||
        path === '/api/ai-grading/suggestions/generate-for-review') browserGenerationRequests++;
  });
  page.on('framenavigated', frame => {
    if (frame === page.mainFrame()) navigations++;
  });
  await panel.getByTestId('rubric-name').fill(mobile ? 'دقت' : 'Accuracy');
  await panel.getByTestId('rubric-points').fill(mobile ? '۲۰' : '20');
  const approvalResponse = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/ai-grading/rubrics/approve'
  );
  await panel.getByRole('button', {
    name: mobile ? 'تأیید معیارها' : 'Approve rubric',
  }).click();
  const approval = await approvalResponse;
  expect(approval.ok()).toBeTruthy();
  const approved = await approval.json();

  // The actual background worker must claim this newly approved PDF job,
  // authorize Teacher/RLS, read the original, commit a bounded budget and
  // persist a private suggestion returned from the loopback gateway contract.
  // Keep the worker-only proof intact. A separate exact-key contention
  // check below uses the already persisted artifact, so cannot replace the
  // required real worker with a successful interactive request.
  await expect.poll(async () => {
    const current = await api(page).get(
      `/api/ai-grading/suggestions/current?submission_id=${submission.id}`,
    );
    if (!current.ok()) return 'not-ready';
    const suggestion = await current.json();
    return suggestion?.status === 'pending_review' ? 'ready' : 'not-ready';
  }, { timeout: 100_000, intervals: [500, 1000, 1500] }).toBe('ready');

  // The existing mounted workspace must observe canonical worker evidence
  // without a reload, click, or automatic generation request. Its 5-second
  // poll has at most 12 attempts; the controlled fixture is deliberately fast.
  await expect(panel).toContainText('18.00 / 20', { timeout: 20_000 });
  await expect(panel).toContainText('Synthetic PDF grading evidence: Teacher review required.');
  expect(navigations).toBe(0);
  expect(browserGenerationRequests).toBe(0);
  expect(currentReads).toBeGreaterThan(0);
  const terminalReads = currentReads;
  // Observe longer than one configured polling interval to prove terminal
  // evidence stops the automatic read loop (not a wait for element readiness).
  await page.waitForTimeout(6_000);
  expect(currentReads).toBe(terminalReads);
  expect(browserGenerationRequests).toBe(0);
  await info.attach(`grading-live-evidence-${locale}`, {
    body: await page.getByRole('dialog').screenshot(), contentType: 'image/png',
  });

  const realGateway = process.env.E2E_NATIVE_PDF_REAL_GATEWAY === '1';
  const evidenceUrl = realGateway
    ? 'http://127.0.0.1:9444/__e2e/pdf-calls'
    : 'http://127.0.0.1:8090/__e2e/pdf-calls';
  const proof = await page.context().request.get(evidenceUrl);
  expect(proof.ok()).toBeTruthy();
  const calls = (await proof.json()) as Array<{
    submission_id?: string; revision: string; attachment_id?: string;
    sha256: string; input_bytes: number; provider_model?: string;
  }>;
  const matching = calls.filter(call => realGateway
    ? call.revision === submission.revision
    : call.submission_id === submission.id);
  expect(matching, 'exactly one budget-approved native PDF provider attempt').toHaveLength(1);
  if (realGateway) {
    // The synthetic GapGPT HTTPS provider sees the real PDF file bytes and the
    // revision-bound rubric, but never the internal attachment/student IDs.
    expect(matching[0]).toEqual({
      revision: submission.revision,
      sha256,
      input_bytes: original.length,
      provider_model: 'gpt-6-luna',
    });
  } else {
    expect(matching[0]).toEqual({
      submission_id: submission.id,
      revision: submission.revision,
      attachment_id: attachmentId,
      sha256,
      input_bytes: original.length,
    });
  }

  // Refresh or repeated requests for the exact approved artifact must reuse
  // persisted evidence, never initiate an additional paid PDF request.
  const storedResponse = await api(page).get(
    `/api/ai-grading/suggestions/current?submission_id=${submission.id}`,
  );
  expect(storedResponse.ok()).toBeTruthy();
  const stored = await storedResponse.json();
  const exactRequest = {
    submission_id: submission.id,
    expected_revision: submission.revision,
    expected_approval_id: stored.rubric_approval_id,
  };
  expect(stored.rubric_approval_id).toBe(approved.id);
  const replays = await Promise.all(Array.from({ length: 3 }, () =>
    api(page).post('/api/ai-grading/suggestions/generate-for-review', { data: exactRequest }),
  ));
  for (const replay of replays) {
    if (replay.ok()) {
      expect((await replay.json()).id).toBe(stored.id);
    } else {
      expect(await replay.text()).toContain('grading.generation_in_progress');
    }
  }
  const replay = await api(page).post('/api/ai-grading/suggestions/generate-for-review', {
    data: exactRequest,
  });
  expect(replay.ok()).toBeTruthy();
  expect((await replay.json()).id).toBe(stored.id);
  const afterReplay = await page.context().request.get(evidenceUrl);
  expect(afterReplay.ok()).toBeTruthy();
  expect((await afterReplay.json()).filter((call: { revision: string; submission_id?: string }) =>
    realGateway ? call.revision === submission.revision : call.submission_id === submission.id,
  )).toHaveLength(1);

  // A subsequent reload independently proves persisted review evidence.
  panel = await openReview();
  await expect(panel).toContainText('18.00 / 20');
  await expect(panel).toContainText('Synthetic PDF grading evidence: Teacher review required.');
  const review = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/ai-grading/suggestions/review'
  );
  await panel.getByRole('button', {
    name: action === 'accept' ? 'Accept & publish grade' : 'رد پیشنهاد',
  }).click();
  if (action === 'accept') {
    await expect(panel.getByTestId('confirm-ai-publication')).toBeVisible();
    await panel.getByTestId('confirm-ai-publish').click();
  }
  const decision = await review;
  expect(decision.ok(), `Teacher ${action}: ${decision.status()}`).toBeTruthy();
  expect(await decision.json()).toBe(true);
  if (action === 'reject') {
    const reviewed = await api(page).post('/api/ai-grading/suggestions/generate-for-review', {
      data: exactRequest,
    });
    expect(reviewed.ok()).toBeFalsy();
    expect(await reviewed.text()).toContain('grading.suggestion_reviewed');
    const afterReject = await page.context().request.get(evidenceUrl);
    expect(afterReject.ok()).toBeTruthy();
    expect((await afterReject.json()).filter((call: { revision: string; submission_id?: string }) =>
      realGateway ? call.revision === submission.revision : call.submission_id === submission.id,
    )).toHaveLength(1);
  }

  await login(page, 'e2e-attachment-student@example.test');
  const after = await api(page).post('/api/submissions/get_for_assignment', {
    data: { assignment_id: assignmentId },
  });
  expect(after.ok()).toBeTruthy();
  expect((await after.json()).grade).toBe(action === 'accept' ? '18/20' : null);

  await login(page, 'e2e-attachment-parent@example.test');
  await page.goto('/dashboard/children');
  const child = page.getByText('E2E Attachment Student', { exact: true })
    .locator('xpath=ancestor::div[contains(@class, "et-ui-card")][1]');
  await expect(child).toBeVisible();
  const grades = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/parent/scoped/child/grades'
  );
  await child.getByRole('button', {
    name: mobile ? 'مشاهده نمرات' : 'View Grades', exact: true,
  }).click();
  const parent = await grades;
  expect(parent.ok()).toBeTruthy();
  const visible = (await parent.json()).filter((row: { assignment_title: string }) =>
    row.assignment_title === title
  );
  expect(visible).toHaveLength(action === 'accept' ? 1 : 0);
  if (action === 'accept') expect(visible[0].points).toBe('18/20');
});
