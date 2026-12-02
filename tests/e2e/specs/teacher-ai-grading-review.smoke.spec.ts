import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

// Read-only browser acceptance: exercise the actual bilingual Teacher grading
// modal with a seeded, ungraded text assignment. Never request model inference,
// approve a rubric, or publish a grade from the shared E2E fixture.
const teacher = 'e2e-teacher-a@example.test';
const targetAssignment = 'E2E Authorization Submission A';

async function establishSession(page: Page, locale: 'en' | 'fa') {
  await page.addInitScript((selectedLocale) => {
    localStorage.setItem('edutalent_locale', selectedLocale);
  }, locale);
  const auth = await page.request.post('/api/auth/login', {
    data: { email: teacher, password: 'e2e-password' },
  });
  expect(auth.ok(), `Teacher login failed: ${auth.status()}`).toBeTruthy();
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});

test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

for (const scenario of [
  {
    locale: 'en' as const,
    title: 'AI grading assistant',
    description: 'AI suggestions are private until you accept and publish a grade.',
    rubric: 'Teacher rubric',
    invalid: 'Use 1–20 distinct criteria.',
  },
  {
    locale: 'fa' as const,
    title: 'دستیار تصحیح هوشمند',
    description: 'نمره پیشنهادی هوش مصنوعی تا زمان تأیید شما خصوصی است.',
    rubric: 'معیارهای معلم',
    invalid: 'بین ۱ تا ۲۰ معیار متفاوت',
  },
]) {
  test(`teacher AI grading panel is localized, rubric validation is fail-closed in ${scenario.locale} @smoke @teacher @ai-grading @i18n @rtl`, async ({ page }, info) => {
    await establishSession(page, scenario.locale);
    await page.goto('/dashboard/submissions');
    await expect(page).toHaveURL(/\/dashboard\/submissions$/);
    await expect.poll(() => page.evaluate(() => document.documentElement.lang)).toMatch(
      new RegExp(`^${scenario.locale}`, 'i'),
    );
    await expect.poll(() => page.evaluate(() => document.documentElement.dir))
      .toBe(scenario.locale === 'fa' ? 'rtl' : 'ltr');

    const card = page.getByText(targetAssignment, { exact: true }).first()
      .locator('xpath=ancestor::div[contains(@class, "overflow-hidden")][1]');
    await expect(card).toBeVisible();
    await card.getByRole('button').last().click();

    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    // The Material icon contributes text to the heading element, so exact
    // heading text locators are invalid even though the panel is visible.
    const gradingDialog = page.getByRole('dialog');
    await expect(gradingDialog.getByTestId('publish-manual-grade')).toBeVisible();
    await gradingDialog.getByTestId('grading-mode-ai').click();
    await expect(gradingDialog.getByTestId('publish-manual-grade')).toHaveCount(0);
    await expect(gradingDialog.getByTestId('grading-evidence')).toBeVisible();
    const panel = dialog.locator('section').filter({ hasText: scenario.title }).last();
    await expect(panel).toBeVisible();
    await expect(panel).toContainText(scenario.title);
    await expect(panel).toContainText(scenario.description);
    await expect(panel).not.toContainText('ai_grading.');

    // The seeded assignment has no approved AI rubric. This path must
    // validate a Teacher-authored rubric locally before any server mutation.
    await expect(panel).toContainText(scenario.rubric);
    const names = panel.getByTestId('rubric-name');
    const points = panel.getByTestId('rubric-points');
    await expect(names.first()).toBeVisible();
    let approvalRequests = 0;
    page.on('request', request => {
      if (new URL(request.url()).pathname === '/api/ai-grading/rubrics/approve') approvalRequests++;
    });
    const approve = panel.getByRole('button', {
      name: scenario.locale === 'fa' ? 'تأیید معیارها' : 'Approve rubric',
    });
    await points.first().fill(scenario.locale === 'fa' ? '۹۹۹' : '999');
    await approve.click();
    await expect(names.first()).toHaveAttribute('aria-invalid', 'true');
    await expect(points.first()).toHaveAttribute('aria-invalid', 'true');
    await expect(panel.getByTestId('rubric-name-error')).toContainText(
      scenario.locale === 'fa' ? 'نام معیار را وارد کنید.' : 'Enter a criterion name.',
    );
    await expect(panel.getByTestId('rubric-points-error')).toContainText(
      scenario.locale === 'fa' ? 'امتیاز مثبت' : 'Enter positive points',
    );
    await expect(panel.getByTestId('rubric-total-error')).toBeVisible();
    await names.first().fill('duplicated');
    await points.first().fill('50');
    await panel.getByTestId('rubric-add').click();
    await names.nth(1).fill('duplicated');
    await points.nth(1).fill('50');
    await expect(panel.getByTestId('rubric-row')).toHaveCount(2);
    await panel.getByRole('button', {
      name: scenario.locale === 'fa' ? 'تأیید معیارها' : 'Approve rubric',
    }).click();
    await expect(panel).toContainText(scenario.invalid);
    await expect(panel.getByTestId('rubric-name-error')).toHaveCount(2);
    for (const name of await names.all()) {
      await expect(name).toHaveAttribute('aria-invalid', 'true');
    }
    await expect(panel.getByTestId('rubric-name-error').first()).toContainText(
      scenario.locale === 'fa' ? 'نام هر معیار باید یکتا باشد.' : 'Each criterion name must be unique.',
    );
    expect(approvalRequests).toBe(0);
    await expect(panel.getByRole('button', {
      name: scenario.locale === 'fa' ? 'تأیید و انتشار نمره' : 'Accept & publish grade',
    })).toHaveCount(0);
    await expect(panel).not.toContainText('grading.');
    await page.emulateMedia({ reducedMotion: 'reduce' });
    for (const width of [320, 375, 430, 1280]) {
      await page.setViewportSize({ width, height: 900 });
      await expect.poll(() => gradingDialog.evaluate(el => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
      await expect(gradingDialog.getByTestId('grading-mode-manual')).toBeVisible();
      await expect.poll(() => gradingDialog.locator('.et-ui-dialog__body').evaluate(el => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    }
    const axe = await new AxeBuilder({page}).include('[role="dialog"]').withTags(['wcag2a','wcag2aa','wcag21aa']).analyze();
    expect(axe.violations.filter(v => v.impact === 'serious' || v.impact === 'critical')).toEqual([]);
    await info.attach(`grading-rubric-${scenario.locale}-desktop`, {body: await gradingDialog.screenshot(), contentType: 'image/png'});
    await page.setViewportSize({ width: 320, height: 780 });
    await info.attach(`grading-rubric-${scenario.locale}-mobile`, {body: await gradingDialog.screenshot(), contentType: 'image/png'});
    await names.first().focus();
    await expect(names.first()).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(points.first()).toBeFocused();
    await gradingDialog.getByTestId('grading-mode-manual').click();
    await expect(gradingDialog.getByTestId('publish-manual-grade')).toBeVisible();
    await expect(panel).toHaveCount(0);
  });
}
