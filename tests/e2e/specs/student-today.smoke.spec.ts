import AxeBuilder from '@axe-core/playwright';
import { test, expect } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

const cases = {
  en: {
    direction: 'ltr',
    today: 'Today',
    open: 'Open assignment',
    openComposer: 'Open my submission',
    feedback: 'Feedback and grades',
    feedbackAction: 'View feedback: E2E Assignment A1',
    receipt: 'View submission: E2E Authorization Submission A',
    waiting: 'Waiting for feedback',
  },
  fa: {
    direction: 'rtl',
    today: 'امروز',
    open: 'باز کردن تکلیف',
    openComposer: 'باز کردن ارسال من',
    feedback: 'بازخورد و نمره‌ها',
    feedbackAction: 'دیدن بازخورد: E2E Assignment A1',
    receipt: 'دیدن تکلیف ارسالی: E2E Authorization Submission A',
    waiting: 'در انتظار بازخورد',
  },
};

for (const language of ['en', 'fa'] as const) {
  test(`student Today opens the existing composer and stored receipts in ${language} @smoke @final @student @accessibility @rtl`, async ({ page }, info) => {
    await enforceOfflineAllowlist(page);
    watchConsole(page);
    await page.addInitScript((locale) => localStorage.setItem('edutalent_locale', locale), language);
    const login = await page.context().request.post('/api/auth/login', {
      data: { email: 'e2e-student-a@example.test', password: 'e2e-password' },
    });
    expect(login.ok()).toBeTruthy();
    await page.goto('/dashboard');
    await expect(page.locator('html')).toHaveAttribute('dir', cases[language].direction);
    const today = page.getByTestId('student-today');
    const priority = today.getByTestId('student-today-priority');
    await expect(today.getByRole('heading', { name: cases[language].today, exact: true })).toBeVisible();
    await expect(priority).toContainText('E2E Accessibility Pending');
    const queue = today.getByTestId('student-today-queue');
    await expect(queue).toBeVisible();
    await expect(queue).not.toContainText('E2E Assignment A1');
    await expect(today.getByRole('region', { name: cases[language].feedback })).toContainText('E2E Assignment A1');
    await expect(today.getByRole('region', { name: cases[language].waiting })).toContainText('E2E Authorization Submission A');

    const desktop = info.project.name !== 'mobile-chromium';
    await page.setViewportSize({ width: desktop ? 1440 : 390, height: desktop ? 960 : 844 });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const violations = await new AxeBuilder({ page })
      .include('[data-testid="student-today"]')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical')).toEqual([]);
    await info.attach(`student-today-${language}-${info.project.name}`, {
      body: await page.screenshot({ fullPage: true }), contentType: 'image/png',
    });

    await page.setViewportSize({ width: 320, height: 800 });
    expect(await today.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBeTruthy();
    const open = priority.getByRole('button', { name: cases[language].open, exact: true });
    const box = await open.boundingBox();
    expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
    await open.click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText('E2E Accessibility Pending');
    await dialog.getByRole('button', { name: cases[language].openComposer, exact: true }).click();
    await expect(dialog.locator('textarea')).toBeEditable();
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await expect(open).toBeFocused();

    await today.getByRole('button', { name: cases[language].receipt, exact: true }).click();
    await expect(dialog.getByTestId('accepted-submission-receipt')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(dialog).toHaveCount(0);
    await today.getByRole('button', { name: cases[language].feedbackAction, exact: true }).click();
    await expect(dialog.getByTestId('accepted-submission-receipt')).toBeVisible();
    await expect(dialog).toContainText('18/20');

    assertNoUnexpectedOrigins();
    assertNoConsoleErrors();
  });
}
