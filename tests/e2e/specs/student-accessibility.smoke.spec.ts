import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Page } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

const PASSWORD = 'e2e-password';
const STUDENT = 'e2e-student-a@example.test';
// Reserved for read-only accessibility probes; lifecycle journeys never submit it.
const PENDING_ASSIGNMENT = 'E2E Accessibility Pending';

async function openAssignments(page: Page, locale: 'en' | 'fa'): Promise<void> {
  await page.addInitScript((selectedLocale) => {
    localStorage.setItem('edutalent_locale', selectedLocale);
  }, locale);
  const login = await page.context().request.post('/api/auth/login', {
    data: { email: STUDENT, password: PASSWORD },
  });
  expect(login.ok(), 'student session setup failed').toBeTruthy();
  const response = await page.goto('/dashboard/assignments');
  expect(response === null || response.status() < 400).toBeTruthy();
  await expect.poll(() => page.evaluate(() => document.documentElement.lang)).toMatch(
    new RegExp(`^${locale}`, 'i'),
  );
  await expect.poll(() => page.evaluate(() => document.documentElement.dir)).toBe(
    locale === 'fa' ? 'rtl' : 'ltr',
  );
}

async function expectNoSeriousAxeViolations(page: Page, include?: string): Promise<void> {
  let builder = new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']);
  if (include) builder = builder.include(include);
  const result = await builder.analyze();
  const serious = result.violations.filter(
    (violation) => violation.impact === 'serious' || violation.impact === 'critical',
  );
  expect(
    serious,
    serious.map((violation) => `${violation.id}: ${violation.help}`).join('\n'),
  ).toEqual([]);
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
    all: 'All',
    pending: 'Pending',
    start: 'Start assignment',
    openSubmission: 'Open my submission',
    work: 'My submission',
  },
  {
    locale: 'fa' as const,
    all: 'همه',
    pending: 'در انتظار',
    start: 'شروع تکلیف',
    openSubmission: 'باز کردن ارسال من',
    work: 'ارسال من',
  },
]) {
  test(`student assignment filters and submission editor are accessible in ${scenario.locale} @smoke @final @student @accessibility @rtl @workflow-truth`, async ({ page }, info) => {
    await openAssignments(page, scenario.locale);

    const allFilter = page.getByRole('button', { name: scenario.all, exact: true });
    const pendingFilter = page.getByRole('button', { name: scenario.pending, exact: true });
    await expect(allFilter).toHaveAttribute('aria-pressed', 'true');
    await expect(pendingFilter).toHaveAttribute('aria-pressed', 'false');
    await pendingFilter.click();
    await expect(pendingFilter).toHaveAttribute('aria-pressed', 'true');
    await expect(allFilter).toHaveAttribute('aria-pressed', 'false');

    await expectNoSeriousAxeViolations(page);

    const card = page
      .getByText(PENDING_ASSIGNMENT, { exact: true })
      .locator('xpath=ancestor::article[1]');
    await expect(card).toBeVisible();
    await card.getByRole('button', { name: scenario.start, exact: true }).click();

    let dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: scenario.openSubmission, exact: true }).click();

    dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveAccessibleName(scenario.work);
    const editor = dialog.getByLabel(scenario.work, { exact: true });
    await expect(editor).toBeVisible();
    await expect(editor).toBeEditable();
    await expect(dialog).toBeFocused();
    await expectNoSeriousAxeViolations(page, '[role="dialog"]');

    await page.keyboard.press('Tab');
    await expect(dialog.getByRole('button').first()).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(editor).toBeFocused();

    const picker = dialog.getByLabel(scenario.locale === 'fa' ? 'انتخاب فایل‌ها' : 'Choose files', { exact: true });
    await expect(picker).toBeEnabled();
    await page.keyboard.press('Tab');
    await expect(picker).toBeFocused();
    const label = dialog.locator('label[for="submission-files-picker"]');
    const labelBox = await label.boundingBox();
    expect(labelBox?.height ?? 0).toBeGreaterThanOrEqual(44);

    // Reflow at the project's narrow viewport and reduced motion. No data
    // mutation is performed by this read-only journey.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    for (const width of [320, 375, 430, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      const footer = dialog.locator('.et-submission-composer__footer');
      await expect(footer).toBeVisible();
      const send = footer.getByRole('button', { name: scenario.locale === 'fa' ? 'ارسال تکلیف' : 'Send assignment', exact: true });
      await expect(send).toBeDisabled();
      const sendBox = await send.boundingBox();
      expect(sendBox?.height ?? 0).toBeGreaterThanOrEqual(44);
      expect(sendBox?.x ?? -1).toBeGreaterThanOrEqual(0);
      expect((sendBox?.x ?? 0) + (sendBox?.width ?? 0)).toBeLessThanOrEqual(width + 1);
      expect(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth + 1)).toBeTruthy();
      for (const dark of [false, true]) {
        await page.evaluate(value => document.documentElement.classList.toggle('dark', value), dark);
        // A theme change can repaint the dialog and descendants on different frames.
        // Require the real rendered foreground and background to reach the paired tokens.
        await expect.poll(() => dialog.locator('.et-submission-composer').evaluate((element, isDark) => {
          const style = getComputedStyle(element);
          return style.color === (isDark ? 'rgb(243, 245, 255)' : 'rgb(27, 32, 65)')
            && style.backgroundColor === (isDark ? 'rgb(27, 32, 57)' : 'rgb(255, 255, 255)');
        }, dark)).toBeTruthy();
        await expectNoSeriousAxeViolations(page, '[role="dialog"]');
        if (width === 320 || width === 1280) {
          await info.attach(`student-composer-${scenario.locale}-${width}-${dark ? 'dark' : 'light'}`, {
            body: await dialog.screenshot({ animations: 'disabled' }),
            contentType: 'image/png',
          });
        }
      }
    }
    // Chromium CSS zoom supplies an explicit 200% layout stress case.
    // Unlike pinch zoom, this increases the size of the rendered controls.
    await page.evaluate(() => { document.documentElement.style.zoom = '2'; });
    try {
      const body = dialog.locator('.et-ui-dialog__body');
      expect(await body.evaluate(element => element.scrollWidth <= element.clientWidth + 1)).toBeTruthy();
      await expect(dialog.getByRole('button', { name: scenario.locale === 'fa' ? 'ارسال تکلیف' : 'Send assignment', exact: true })).toBeVisible();
    } finally {
      await page.evaluate(() => { document.documentElement.style.zoom = ''; });
    }
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(card.getByRole('button', { name: scenario.start, exact: true })).toBeFocused();
  });
}
