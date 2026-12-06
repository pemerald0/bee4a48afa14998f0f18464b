import { test, expect, type Page } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { allowHttpResponse, watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

const PASSWORD = 'e2e-password';

async function signIn(page: Page, email: string, locale: 'en' | 'fa') {
  await page.addInitScript(value => localStorage.setItem('edutalent_locale', value), locale);
  const response = await page.context().request.post('/api/auth/login', {
    data: { email, password: PASSWORD },
  });
  expect(response.ok()).toBeTruthy();
}

async function setChatPermission(page: Page, locale: 'en' | 'fa', enabled: boolean) {
  const composer = page.getByTestId('parent-chat-composer');
  await expect(composer).toHaveAttribute('data-chat-consent', /^(enabled|disabled)$/);
  const target = enabled ? 'enabled' : 'disabled';
  if (await composer.getAttribute('data-chat-consent') === target) return;

  if (enabled) {
    await page.getByRole('button', {
      name: locale === 'fa' ? 'فعال‌کردن گفت‌وگوی هوش مصنوعی' : 'Enable AI chat',
      exact: true,
    }).click();
  } else {
    await page.locator('.et-parent-chat__privacy summary').click();
    await page.getByRole('button', {
      name: locale === 'fa' ? 'غیرفعال‌کردن گفت‌وگوی هوش مصنوعی' : 'Turn off AI chat',
      exact: true,
    }).click();
  }
  await expect(composer).toHaveAttribute('data-chat-consent', target);
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});
test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

for (const locale of ['en', 'fa'] as const) {
  test(`Parent academic AI chat preserves selected-child scope and truthful unavailable state in ${locale} @smoke @parent @workflow-truth @i18n`, async ({ page }) => {
    await signIn(page, 'e2e-parent-a@example.test', locale);
    await page.goto('/dashboard');

    const open = locale === 'fa' ? 'باز کردن گفت‌وگوی تحصیلی' : 'Open academic AI chat';
    await page.getByRole('button', { name: open }).click();
    await expect(page).toHaveURL(/\/dashboard\/ai-chat$/);
    // The same title occurs in the navigation, topbar, and chat heading.
    // Prove the actual chat panel is visible rather than weakening to .first().
    await expect(page.getByRole('heading', {
      level: 2,
      name: locale === 'fa'
        ? 'گفت‌وگو با هوش مصنوعی درباره وضعیت تحصیلی فرزندم'
        : "AI chat about your child's learning",
    })).toBeVisible();

    const childSelector = page.getByRole('combobox', {
      name: locale === 'fa' ? 'دانش‌آموز' : 'Student',
    });
    await expect(childSelector.locator('option')).toHaveCount(2);
    await childSelector.selectOption({ label: 'E2E Student A' });
    await setChatPermission(page, locale, false);

    await page.getByRole('textbox', {
      name: locale === 'fa' ? 'پرسش شما' : 'Your question',
    }).fill(locale === 'fa'
      ? 'کدام تکلیف‌ها هنوز انجام نشده‌اند؟'
      : 'Which assignments are pending?');
    const ask = page.getByRole('button', {
      name: locale === 'fa' ? 'پرسش از هوش مصنوعی' : 'Ask AI',
    });
    await expect(ask).toBeDisabled();
    await setChatPermission(page, locale, true);
    await expect(page.getByTestId('parent-chat-opt-in')).toHaveCount(0);
    await expect(ask).toBeEnabled();
    // Gateway is intentionally absent in this offline browser proof. Only
    // this exact endpoint/status is expected; all other HTTP failures still
    // fail the browser console guard.
    allowHttpResponse('/api/parent/scoped/child/academic-chat', 500);
    await ask.click();

    // The browser runner deliberately has no AI gateway. Never forge academic
    // facts, turn old assignments into generated advice or silently retry
    // another provider. Existing Parent Grades/Assignments remain available.
    await expect(page.getByRole('alert')).toContainText(locale === 'fa'
      ? 'راهنمایی هوش مصنوعی در دسترس نیست'
      : 'AI guidance is unavailable');
    await expect(page.getByRole('log').locator('article')).toHaveCount(0);
    await expect(page.locator('body')).not.toContainText('AI gateway internal token');
  });
}

test('Unlinked Parent sees no selectable student and cannot trigger AI chat @smoke @parent @workflow-truth', async ({ page }) => {
  await signIn(page, 'e2e-parent-empty@example.test', 'en');
  await page.goto('/dashboard/ai-chat');
  await expect(page.getByText('School administration must link a student before academic information appears.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
});

test('Parent AI endpoint rejects cross-school child IDs and Teacher roles @smoke @parent @authorization @workflow-truth', async ({ page }) => {
  await signIn(page, 'e2e-parent-a@example.test', 'en');
  await page.goto('/dashboard/ai-chat');
  await page.getByRole('combobox', { name: 'Student' }).selectOption({ label: 'E2E Student A' });
  await page.getByRole('textbox', { name: 'Your question' }).fill('Which assignments are late?');
  await setChatPermission(page, 'en', true);

  const captured = page.waitForRequest(req =>
    new URL(req.url()).pathname === '/api/parent/scoped/child/academic-chat');
  allowHttpResponse('/api/parent/scoped/child/academic-chat', 500);
  await page.getByRole('button', { name: 'Ask AI' }).click();
  const original = await captured;
  await expect(page.getByRole('alert')).toContainText('AI guidance is unavailable');

  const body = original.postData();
  expect(body).toContain('c0000000-0000-0000-0000-0000000000a3');
  const headers = { 'content-type': original.headers()['content-type'] };
  const crossSchool = await page.context().request.post(original.url(), {
    headers,
    data: body!.replace(
      'c0000000-0000-0000-0000-0000000000a3',
      'c0000000-0000-0000-0000-0000000000b3',
    ),
  });
  expect(crossSchool.status()).toBeGreaterThanOrEqual(400);
  // Server-function errors may be deliberately bodyless at the HTTP boundary.
  // The security invariant is denial before an AI answer or child records
  // become visible, not leaking the internal child-ownership error code.
  const crossSchoolBody = await crossSchool.text();
  expect(crossSchoolBody).not.toContain('academic_records');
  expect(crossSchoolBody).not.toContain('E2E Student B');

  await signIn(page, 'e2e-teacher-a@example.test', 'en');
  const wrongRole = await page.context().request.post(original.url(), { headers, data: body! });
  expect(wrongRole.status()).toBeGreaterThanOrEqual(400);
  const wrongRoleBody = await wrongRole.text();
  expect(wrongRoleBody).not.toContain('academic_records');
  expect(wrongRoleBody).not.toContain('E2E Student A');
});

test('Parent chat composer is responsive, IME-safe, and renders a scoped reply @smoke @mobile @parent @i18n @workflow-truth', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await signIn(page, 'e2e-parent-a@example.test', 'fa');
  await page.goto('/dashboard/ai-chat');
  const picker = page.getByRole('combobox', { name: 'دانش‌آموز' });
  await picker.selectOption({ label: 'E2E Student A' });

  const message = page.getByRole('textbox', { name: 'پرسش شما' });
  const send = page.getByRole('button', { name: 'پرسش از هوش مصنوعی' });
  await setChatPermission(page, 'fa', false);
  await page.getByRole('button', { name: 'کدام تکلیف‌ها هنوز انجام نشده‌اند؟' }).click();
  await expect(message).toBeFocused();
  await expect(message).toHaveValue('کدام تکلیف‌ها هنوز انجام نشده‌اند؟');
  await expect(send).toBeDisabled();
  await setChatPermission(page, 'fa', true);
  await expect(message).toHaveValue('کدام تکلیف‌ها هنوز انجام نشده‌اند؟');

  const api = '**/api/parent/scoped/child/academic-chat';
  let requestCount = 0;
  let releaseReply!: () => void;
  const heldReply = new Promise<void>(resolve => { releaseReply = resolve; });
  await page.route(api, async route => {
    requestCount++;
    await heldReply;
    await route.fulfill({
      json: {
        answer: 'برای کمک به یادگیری، تکلیف ثبت‌شده را با فرزندتان مرور کنید.',
        as_of: '2026-12-01T10:00:00Z',
        records_consulted: 1,
      },
    });
  });
  try {
    await message.press('End');
    await message.press('Shift+Enter');
    await expect(message).toHaveValue(/\n$/);
    await message.evaluate(node => node.dispatchEvent(new KeyboardEvent('keydown', {
      key: 'Enter',
      code: 'Enter',
      isComposing: true,
      bubbles: true,
      cancelable: true,
    })));
    await expect(message).toHaveValue(/\n$/);
    expect(requestCount).toBe(0);
    await message.press('Enter');
    await expect(page.getByText('در حال آماده‌سازی پاسخ مستند…')).toBeVisible();
    await expect(send).toBeDisabled();
    await expect.poll(() => requestCount).toBe(1);
    releaseReply();
    const history = page.getByRole('log');
    await expect(history.locator('article')).toContainText('تکلیف ثبت‌شده');
    await expect(history.locator('article')).toContainText('کدام تکلیف‌ها هنوز انجام نشده‌اند؟');
    await expect(message).toHaveValue('');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
    await testInfo.attach('parent-ai-mobile-fa', {
      body: await page.screenshot({ fullPage: true }),
      contentType: 'image/png',
    });

    await picker.selectOption('');
    await expect(history).toHaveCount(0);
    await picker.selectOption({ label: 'E2E Student A' });
    await expect(history.locator('article')).toHaveCount(0);
    await expect(page.getByTestId('parent-chat-composer')).toHaveAttribute('data-chat-consent', 'enabled');
    await expect(page.getByTestId('parent-chat-opt-in')).toHaveCount(0);
    await page.reload();
    await picker.selectOption({ label: 'E2E Student A' });
    await expect(page.getByTestId('parent-chat-composer')).toHaveAttribute('data-chat-consent', 'enabled');
    await setChatPermission(page, 'fa', false);
    await expect(page.getByTestId('parent-chat-opt-in')).toBeVisible();
  } finally {
    releaseReply();
    await page.unroute(api);
  }
});
