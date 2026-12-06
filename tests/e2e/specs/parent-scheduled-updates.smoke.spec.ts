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
