import { test, expect, type Page } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

const schoolA = 'a0000000-0000-0000-0000-0000000000a1';

async function signIn(page: Page, email: string, locale: 'en' | 'fa' = 'en') {
  await page.addInitScript(value => localStorage.setItem('edutalent_locale', value), locale);
  const response = await page.context().request.post('/api/auth/login', {
    data: { email, password: 'e2e-password' },
  });
  expect(response.ok()).toBeTruthy();
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});
test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

test('Platform admin can save a school-specific cadence and prompt @smoke @platform-admin @workflow-truth', async ({ page }) => {
  await signIn(page, 'e2e-admin@example.test');
  await page.goto('/dashboard/parent-updates');
  await expect(page.locator('#parent-update-title')).toHaveText('Scheduled parent updates');

  await page.locator('#parent-update-school').selectOption(schoolA);
  const interval = page.locator('#parent-update-interval');
  const prompt = page.locator('#parent-update-prompt');
  const enabled = page.locator('#parent-update-enabled');
  const example = 'Summarize recent assignments for this student using the supplied records only.';
  await expect(enabled).toBeVisible();
  // Save a disabled configuration: CI must never send a real scheduled update.
  await enabled.uncheck();
  await interval.fill('3');
  await prompt.fill(example);
  await page.getByTestId('parent-update-save').click();
  await expect(page.getByTestId('parent-update-feedback')).toContainText('Schedule saved.');

  await page.reload();
  await page.locator('#parent-update-school').selectOption(schoolA);
  await expect(interval).toHaveValue('3');
  await expect(prompt).toHaveValue(example);
  await expect(enabled).not.toBeChecked();
});

test('Parent can find an automatic update in notifications and chat and revoke future updates @smoke @parent @workflow-truth', async ({ page }, testInfo) => {
  await signIn(page, 'e2e-parent-b@example.test');
  await page.goto('/dashboard');
  await page.getByRole('button', { name: 'Notifications', exact: true }).click();
  await page.getByRole('button', { name: /Scheduled student update/ }).click();
  await expect(page).toHaveURL(/\/dashboard\/ai-chat$/);

  await page.getByRole('combobox', { name: 'Student' }).selectOption({ label: 'E2E Student B' });
  await expect(page.getByRole('log')).toContainText('Synthetic parent update for School B.');
  const desktopViewport = page.viewportSize();
  await testInfo.attach('parent-chat-desktop', {
    body: await page.screenshot({ animations: 'disabled' }),
    contentType: 'image/png',
  });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  const mobileComposer = page.getByRole('textbox', { name: 'Your question' });
  await expect(mobileComposer).toBeInViewport({ ratio: 0.95 });
  const composerBox = await mobileComposer.boundingBox();
  const navigationBox = await page.locator('.et-mobile-bottom-nav').boundingBox();
  expect(composerBox).not.toBeNull();
  expect(navigationBox).not.toBeNull();
  expect(composerBox!.y + composerBox!.height).toBeLessThan(navigationBox!.y);
  await mobileComposer.click({ trial: true });
  await testInfo.attach('parent-chat-mobile', {
    body: await page.screenshot({ animations: 'disabled' }),
    contentType: 'image/png',
  });
  if (desktopViewport) await page.setViewportSize(desktopViewport);
  const automatic = page.getByRole('checkbox', { name: 'Automatic student updates' });
  await expect(automatic).not.toBeChecked();
  await automatic.check();
  await expect(automatic).toBeChecked();
  await expect(automatic).toBeEnabled();

  await page.reload();
  await page.getByRole('combobox', { name: 'Student' }).selectOption({ label: 'E2E Student B' });
  await expect(automatic).toBeChecked();
  await automatic.uncheck();
  await expect(automatic).not.toBeChecked();
  await expect(automatic).toBeEnabled();

  await signIn(page, 'e2e-parent-a@example.test');
  await page.goto('/dashboard/ai-chat');
  const unrelatedFeed = page.waitForResponse(response =>
    new URL(response.url()).pathname === '/api/parent/scoped/child/ai-update-feed');
  await page.getByRole('combobox', { name: 'Student' }).selectOption({ label: 'E2E Student A' });
  expect((await unrelatedFeed).ok()).toBeTruthy();
  await expect(page.getByRole('log')).not.toContainText('Synthetic parent update for School B.');
});

test('Parent activity filters stored updates without resetting the draft or fetching data @smoke @parent', async ({ page }, testInfo) => {
  await signIn(page, 'e2e-parent-b@example.test', 'fa');
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto('/dashboard/ai-chat');
  await page.getByRole('combobox', { name: 'دانش‌آموز' }).selectOption({ label: 'E2E Student B' });

  const activity = page.getByRole('group', { name: 'فعالیت‌های این دانش‌آموز' });
  const all = activity.getByRole('button', { name: 'همه', exact: true });
  const chat = activity.getByRole('button', { name: 'گفت‌وگوی هوش مصنوعی', exact: true });
  const updates = activity.getByRole('button', { name: /گزارش‌های مدرسه\s*1/ });
  const composer = page.getByRole('textbox', { name: 'پرسش شما' });
  const storedUpdate = page.getByText('Synthetic parent update for School B.', { exact: true });

  await expect(all).toHaveAttribute('aria-pressed', 'true');
  await expect(storedUpdate).toBeVisible();
  await expect(updates).toBeVisible();
  const scopedRequests: string[] = [];
  page.on('request', request => {
    const path = new URL(request.url()).pathname;
    if (path.startsWith('/api/parent/')) scopedRequests.push(path);
  });

  const draft = 'این پرسش هنوز ارسال نشده است';
  await composer.fill(draft);
  await updates.focus();
  await page.keyboard.press('Space');
  await expect(updates).toBeFocused();
  await expect(updates).toHaveAttribute('aria-pressed', 'true');
  await expect(all).toHaveAttribute('aria-pressed', 'false');
  await expect(storedUpdate).toBeVisible();
  await expect(composer).toBeHidden();
  const fit = await activity.evaluate(el => ({
    client: el.clientWidth,
    scroll: el.scrollWidth,
    left: el.getBoundingClientRect().left,
    right: el.getBoundingClientRect().right,
  }));
  expect(fit.scroll).toBeLessThanOrEqual(fit.client);
  expect(fit.left).toBeGreaterThanOrEqual(0);
  expect(fit.right).toBeLessThanOrEqual(320);
  // The unchanged shared RTL notification control rounds one pixel outside at 320px.
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(321);
  await testInfo.attach('parent-activity-school-updates-mobile-fa', {
    body: await page.screenshot({ animations: 'disabled' }),
    contentType: 'image/png',
  });

  await chat.click();
  await expect(chat).toHaveAttribute('aria-pressed', 'true');
  await expect(storedUpdate).toBeHidden();
  await expect(composer).toHaveValue(draft);
  await all.click();
  await expect(storedUpdate).toBeVisible();
  await expect(composer).toHaveValue(draft);
  expect(scopedRequests).toEqual([]);

  await signIn(page, 'e2e-parent-a@example.test', 'fa');
  await page.goto('/dashboard/ai-chat');
  await page.getByRole('combobox', { name: 'دانش‌آموز' }).selectOption({ label: 'E2E Student A' });
  await expect(all).toHaveAttribute('aria-pressed', 'true');
  await activity.getByRole('button', { name: /گزارش‌های مدرسه\s*0/ }).click();
  await expect(page.getByText('هنوز گزارشی از مدرسه برای این دانش‌آموز ذخیره نشده است.')).toBeVisible();
  await expect(storedUpdate).toHaveCount(0);
});
