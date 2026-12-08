import { expect, test, type Page } from '@playwright/test';
import { assertNoConsoleErrors, watchConsole } from '../fixtures/console-guard';
import { assertNoUnexpectedOrigins, enforceOfflineAllowlist } from '../fixtures/network-policy';

async function openPlatformHome(page: Page, locale: 'en' | 'fa') {
  await page.addInitScript(value => localStorage.setItem('edutalent_locale', value), locale);
  const response = await page.request.post('/api/auth/login', {
    data: { email: 'e2e-admin@example.test', password: 'e2e-password' },
  });
  expect(response.ok()).toBeTruthy();
  await page.goto('/dashboard');
  return page.getByTestId('platform-operations-home');
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});

test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

test('platform homepage links directly to each authorized operations tool @smoke @final @platform-home @workflow-truth', async ({ page }) => {
  const home = await openPlatformHome(page, 'en');
  await expect(home.getByRole('heading', { name: 'Platform operations', level: 1 })).toBeVisible();
  await expect(home.getByRole('heading', { name: 'School access', level: 2 })).toBeVisible();
  await expect(home.getByRole('link')).toHaveCount(6);
  await expect(home.getByRole('link', { name: /^Knowledge audit/ })).toHaveAttribute('href', '/dashboard/knowledge-audit');
  await expect(home.getByRole('link', { name: /^AI personalization/ })).toHaveAttribute('href', '/dashboard/personalization');
  await expect(home.getByRole('link', { name: /^Scheduled parent updates/ })).toHaveAttribute('href', '/dashboard/parent-updates');
  await expect(home.getByRole('link', { name: /^Manager profile approvals/ })).toHaveAttribute('href', '/dashboard/profile-approvals');
  await expect(home.getByRole('link', { name: 'Open the review queue' })).toHaveAttribute('href', '/dashboard/knowledge-assets');
  const knowledge = home.getByRole('link', { name: /^Knowledge review/ });
  await expect(knowledge).toHaveAttribute('href', '/dashboard/knowledge-assets');
  await knowledge.focus();
  await expect(knowledge).toBeFocused();
  await knowledge.press('Enter');
  await expect(page).toHaveURL(/\/dashboard\/knowledge-assets$/);
  await expect(page.locator('.et-admin-process-steps > li')).toHaveCount(3);
});

test('platform homepage presents operational tools on a Persian mobile layout @smoke @final @platform-home @responsive', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const home = await openPlatformHome(page, 'fa');
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await expect(home.getByRole('heading', { name: 'عملیات سامانه', level: 1 })).toBeVisible();
  await expect(home.getByRole('link', { name: /^به‌روزرسانی‌های زمان‌بندی‌شده والدین/ })).toBeVisible();
  await expect(home.getByRole('link')).toHaveCount(6);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  await testInfo.attach('platform-home-fa', { body: await page.screenshot(), contentType: 'image/png' });
});
