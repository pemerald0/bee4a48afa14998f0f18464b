import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

const copy = {
  en: { dir: 'ltr', title: 'School operations', approvals: 'Open approval queue' },
  fa: { dir: 'rtl', title: 'امور مدرسه', approvals: 'باز کردن صف تأیید' },
};

for (const language of ['en', 'fa'] as const) {
  test(`school manager opens the scoped workspace in ${language} @smoke @final @manager @rtl @accessibility`, async ({ page }, testInfo) => {
    await enforceOfflineAllowlist(page);
    watchConsole(page);
    await page.addInitScript((locale) => localStorage.setItem('edutalent_locale', locale), language);
    const session = await page.context().request.post('/api/auth/login', {
      data: { email: 'e2e-manager-a@example.test', password: 'e2e-password' },
    });
    expect(session.ok()).toBeTruthy();

    await page.goto('/dashboard');
    await expect(page.locator('html')).toHaveAttribute('dir', copy[language].dir);
    const home = page.getByTestId('school-manager-home');
    await expect(home.getByRole('heading', { name: copy[language].title, exact: true })).toBeVisible();
    await expect(home.getByTestId('manager-approval-status')).toHaveText(
      language === 'en' ? /^(No requests are waiting for review\.|Requests are waiting for review\.)$/ :
        /^(درخواستی در انتظار بررسی نیست\.|درخواست‌هایی در انتظار بررسی هستند\.)$/,
    );
    for (const section of ['users', 'classes', 'knowledge-submissions']) {
      await expect(home.locator(`a[href="/dashboard/${section}"]`)).toBeVisible();
    }
    await page.setViewportSize({ width: 320, height: 800 });
    expect(await home.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBeTruthy();
    const action = home.getByRole('link', { name: copy[language].approvals, exact: true });
    expect((await action.boundingBox())?.height ?? 0).toBeGreaterThanOrEqual(44);
    const violations = await new AxeBuilder({ page })
      .include('[data-testid="school-manager-home"]')
      .withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa'])
      .analyze();
    expect(violations.violations.filter((violation) => violation.impact === 'critical' || violation.impact === 'serious')).toEqual([]);

    await testInfo.attach(`manager-home-${language}`, { body: await page.screenshot(), contentType: 'image/png' });
    await action.focus();
    await expect(action).toBeFocused();
    await action.press('Enter');
    await expect(page).toHaveURL(/\/dashboard\/profile-approvals$/);
    await expect(page.getByTestId('profile-approvals')).toBeVisible();
    assertNoUnexpectedOrigins();
    assertNoConsoleErrors();
  });
}
