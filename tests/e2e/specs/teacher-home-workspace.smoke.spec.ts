import { expect, test } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

test('teacher workspace prioritizes grading and opens assigned classes in mobile RTL @smoke @final @teacher @rtl', async ({ page }, testInfo) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
  await page.addInitScript(() => localStorage.setItem('edutalent_locale', 'en'));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ reducedMotion: 'reduce' });

  await page.goto('/');
  await page.getByLabel(/^(Phone number or email|شماره موبایل یا ایمیل)(\s*\*)?$/i).fill('e2e-teacher-a@example.test');
  await page.locator('input[type="password"]').fill('e2e-password');
  await page.getByRole('button', { name: /sign in|ورود/i }).click();
  await expect(page).toHaveURL(/\/dashboard$/);

  const home = page.locator('.et-role-home--teacher');
  await expect(home.getByRole('heading', { name: 'Your teaching dashboard' })).toBeVisible();
  await expect(home.getByRole('button', { name: 'Open grading queue' })).toBeVisible();
  const report = home.locator('.et-teacher-home__report');
  const tools = home.locator('.et-teacher-home__tools');
  await expect(report.getByRole('heading', { name: 'Assignment activity' })).toBeVisible();
  await expect(tools.getByRole('heading', { name: 'Teaching tools' })).toBeVisible();

  await page.getByRole('button', { name: 'Open navigation' }).click();
  const sidebar = page.locator('.et-sidebar');
  await sidebar.locator('.language-switcher-toggle').click();
  await expect.poll(() => page.evaluate(() => document.documentElement.dir)).toBe('rtl');
  await page.keyboard.press('Escape');
  await expect(sidebar).not.toHaveClass(/et-sidebar--mobile-open/);
  await expect(home.getByRole('heading', { name: 'داشبورد تدریس شما' })).toBeVisible();
  await expect(home.getByRole('button', { name: 'باز کردن صف ارزیابی' })).toBeVisible();
  await expect(report.getByRole('heading', { name: 'وضعیت تکلیف‌ها' })).toBeVisible();
  expect(await home.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
  await testInfo.attach('teacher-home-fa', { body: await page.screenshot(), contentType: 'image/png' });
  await tools.getByRole('button', { name: /کلاس‌های من/ }).click();
  await expect(page).toHaveURL(/\/dashboard\/classes$/);
  await expect(page.getByRole('heading', { name: 'کلاس‌های من', exact: true, level: 2 })).toBeVisible();

  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});
