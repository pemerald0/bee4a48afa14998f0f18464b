import { execFileSync } from 'node:child_process';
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

test('teacher activity combines class and submission filters @smoke @final @teacher @mobile @rtl', async ({ page }, info) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
  const mobile = info.project.name === 'mobile-chromium';
  await page.addInitScript((locale) => localStorage.setItem('edutalent_locale', locale), mobile ? 'fa' : 'en');
  await page.setViewportSize(mobile ? { width: 390, height: 844 } : { width: 1440, height: 960 });
  await page.emulateMedia({ reducedMotion: 'reduce' });

  const login = await page.context().request.post('/api/auth/login', {
    data: { email: 'e2e-teacher-a@example.test', password: 'e2e-password' },
  });
  expect(login.ok()).toBeTruthy();
  await page.goto('/dashboard');
  const report = page.locator('.et-teacher-home__report');
  const dropdown = report.getByLabel(mobile ? 'فیلتر بر اساس نام کلاس' : 'Filter by class name');
  const incomplete = report.getByRole('button', { name: mobile ? 'تحویل کامل نشده' : 'Not fully submitted' });
  const all = report.getByRole('button', { name: mobile ? 'همهٔ تکلیف‌های بارگذاری‌شده' : 'All loaded assignments', exact: true });
  const aggregate = report.locator('.et-play-report__bar:not(.et-play-report__bar--small)');
  const rows = report.locator('.et-list-row');

  await expect(page.locator('html')).toHaveAttribute('dir', mobile ? 'rtl' : 'ltr');
  await expect(dropdown.locator('option')).toHaveCount(3);
  await expect(aggregate).toBeVisible();
  await dropdown.selectOption('E2E Empty Class A');
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText('E2E Guided Publish Draft');
  const databaseUrl = process.env.DATABASE_URL;
  if (!databaseUrl) throw new Error('DATABASE_URL is required for the teacher activity fixture');
  // The workflow-truth journey legitimately publishes this shared fixture between browser projects.
  const lifecycle = execFileSync('psql', [databaseUrl, '-v', 'ON_ERROR_STOP=1', '-Atqc', `
    SELECT status::text FROM assignments
    WHERE id = 'f0000000-0000-0000-0000-0000000000a5' AND title = 'E2E Guided Publish Draft'
  `], { encoding: 'utf8' }).trim();
  expect(['Draft', 'Published']).toContain(lifecycle);
  if (lifecycle === 'Published') {
    await expect(aggregate).toHaveAttribute('aria-valuenow', '0');
    await expect(report.locator('.et-play-report__total')).toHaveText('0 / 1');
  } else {
    await expect(aggregate).toHaveCount(0);
  }
  await incomplete.click();
  await expect(incomplete).toHaveAttribute('aria-pressed', 'true');
  if (lifecycle === 'Published') {
    await expect(report.getByRole('status')).toContainText(': 1.');
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toContainText('E2E Guided Publish Draft');
  } else {
    await expect(report.getByRole('status')).toContainText(': 0.');
    await expect(rows).toHaveCount(0);
  }

  await dropdown.selectOption('E2E Class A1');
  await expect(aggregate).toBeVisible();
  await expect(report.locator('.et-play-report__total')).toHaveAttribute('dir', 'ltr');
  await expect(rows.first()).toBeVisible();
  await expect(rows.first()).toContainText('E2E Class A1');
  await expect(report).not.toContainText('E2E Guided Publish Draft');
  await expect(incomplete).toHaveAttribute('aria-pressed', 'true');
  expect(await report.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);

  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await report.locator('.et-teacher-home__controls').evaluate((element) => element.scrollIntoView({ block: 'center' }));
  await info.attach(`teacher-activity-${info.project.name}`, {
    body: await page.screenshot({ fullPage: true }), contentType: 'image/png',
  });

  await all.click();
  await dropdown.selectOption('');
  await expect(all).toHaveAttribute('aria-pressed', 'true');
  await expect(dropdown).toHaveValue('');
  await expect(report).toContainText('E2E Guided Publish Draft');
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});
