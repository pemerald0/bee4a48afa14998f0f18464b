import { test, expect, type Page } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { allowHttpResponse, watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

async function signIn(page: Page, email: string, locale: 'en' | 'fa' = 'en') {
  await page.addInitScript(value => {
    if (localStorage.getItem('edutalent_locale') === null) {
      localStorage.setItem('edutalent_locale', value);
    }
  }, locale);
  await page.context().request.post('/api/auth/logout');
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

test('Profile and Settings stay separate on mobile and remember language @smoke @account @workflow-truth @i18n', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await signIn(page, 'e2e-student-a@example.test');
  await page.goto('/dashboard/profile');

  const profile = page.getByTestId('account-profile');
  await expect(profile).toHaveCSS('display', 'grid');
  await expect(profile.getByText('E2E Student A', { exact: true }).first()).toBeVisible();
  await expect(profile.getByRole('heading', { name: 'Personal information' })).toBeVisible();
  await expect(profile.getByText('e2e-student-a@example.test', { exact: true })).toBeVisible();
  await expect(page.getByTestId('account-settings')).toHaveCount(0);
  await testInfo.attach('profile-mobile', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });

  await page.locator('.et-account__header-link').click();
  await expect(page).toHaveURL(/\/dashboard\/settings$/);
  const settings = page.getByTestId('account-settings');
  await expect(settings).toBeVisible();
  await expect(profile).toHaveCount(0);
  await expect(settings.getByLabel('Current password')).toBeVisible();
  await expect(settings.getByLabel('New password', { exact: true })).toBeVisible();
  await expect(settings.getByRole('button', { name: 'Change password' })).toBeDisabled();
  await settings.getByRole('radio', { name: 'فارسی' }).check();
  await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
  await page.reload();
  await expect(settings.getByRole('radio', { name: 'فارسی' })).toBeChecked();
  await expect(settings.getByLabel('رمز عبور فعلی')).toBeVisible();
  await expect(settings).toHaveCSS('display', 'grid');
  await expect(settings.getByRole('form')).toHaveCSS('display', 'grid');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1)).toBe(true);
  await testInfo.attach('settings-mobile-rtl', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });

  await page.setViewportSize({ width: 1440, height: 960 });
  await settings.getByRole('radio', { name: 'English' }).check();
  await expect(settings.getByLabel('Current password')).toBeVisible();
  await testInfo.attach('settings-desktop', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });
  await page.locator('.et-account__header-link').click();
  await expect(profile.getByText('e2e-student-a@example.test', { exact: true })).toBeVisible();
  await testInfo.attach('profile-desktop', { body: await page.screenshot({ fullPage: true }), contentType: 'image/png' });
});

test('A profile change stays pending until reviewed by the school manager @smoke @account @workflow-truth', async ({ page }, info) => {
  await signIn(page, 'e2e-parent-empty@example.test');
  await page.goto('/dashboard/profile');
  const profile = page.getByTestId('account-profile');
  const originalName = 'E2E Parent Empty';
  const requestedName = 'E2E Parent Requested Edit';
  const originalPhone = '+12025550101';

  await expect(profile.getByText(originalName, { exact: true }).first()).toBeVisible();
  await profile.getByRole('button', { name: 'Request a change' }).click();
  const editor = profile.getByRole('form', { name: 'Request a change' });
  await editor.getByLabel('Full name').fill(requestedName);
  await expect(editor.getByLabel('Phone number')).toHaveValue(originalPhone);
  await editor.getByLabel('Phone number').fill('');
  await editor.getByRole('button', { name: 'Submit for review' }).click();
  const history = profile.getByTestId('account-request-history');
  await expect(history.getByText('Pending review', { exact: true })).toBeVisible();
  await expect(profile.getByText(originalName, { exact: true }).first()).toBeVisible();
  await expect(profile.getByText(requestedName, { exact: true })).toHaveCount(0);

  await signIn(page, 'e2e-manager-a@example.test');
  await page.goto('/dashboard/profile-approvals');
  await page.setViewportSize({ width: 390, height: 844 });
  const approvals = page.getByTestId('profile-approvals');
  const pending = approvals.getByRole('article').filter({ hasText: requestedName });
  const filters = approvals.getByRole('group', { name: 'Filter by changed field' });
  const all = filters.getByRole('button', { name: /^All pending/ });
  const email = filters.getByRole('button', { name: /^Sign-in email/ });
  const phone = filters.getByRole('button', { name: /^Phone number/ });
  const name = filters.getByRole('button', { name: /^Full name/ });
  await expect(all).toHaveAttribute('aria-pressed', 'true');
  await email.focus();
  await page.keyboard.press('Enter');
  await expect(email).toBeFocused();
  await expect(email).toHaveAttribute('aria-pressed', 'true');
  await expect(pending).toHaveCount(0);
  await phone.click();
  await expect(phone).toHaveAttribute('aria-pressed', 'true');
  await expect(pending).toBeVisible();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await info.attach('approval-queue-phone-filter-mobile', { body: await page.screenshot(), contentType: 'image/png' });
  await name.click();
  await expect(pending).toBeVisible();
  await all.click();
  await expect(all).toHaveAttribute('aria-pressed', 'true');
  expect(await approvals.evaluate(e => e.scrollWidth <= e.clientWidth + 1)).toBeTruthy();
  await expect(pending).toBeVisible();
  await expect(pending.getByText('Remove phone number and disable sign-in with it', { exact: true })).toBeVisible();
  // Decline so this test leaves the fixture's original identity and sign-in unchanged.
  await pending.getByRole('button', { name: /reject/i }).click();
  await expect(page.getByText('Decision saved.', { exact: true })).toBeVisible();

  await signIn(page, 'e2e-parent-empty@example.test');
  await page.goto('/dashboard/profile');
  await expect(history.getByText('Declined', { exact: true })).toBeVisible();
  await expect(profile.getByText(originalPhone, { exact: true })).toBeVisible();
  await expect(profile.getByText(originalName, { exact: true }).first()).toBeVisible();
});

test('Settings confirms the new password and keeps provider errors private @smoke @account @workflow-truth', async ({ page }) => {
  await signIn(page, 'e2e-student-a@example.test');
  await page.goto('/dashboard/settings');
  const settings = page.getByTestId('account-settings');
  const current = settings.getByLabel('Current password');
  const next = settings.getByLabel('New password', { exact: true });
  const confirm = settings.getByLabel('Confirm new password');
  const submit = settings.getByRole('button', { name: 'Change password' });
  const path = '/api/auth/change-password';
  let requests = 0;
  await page.route(`**${path}`, async route => {
    requests += 1;
    expect(route.request().method()).toBe('POST');
    expect(route.request().postDataJSON()).toEqual({
      current_password: 'synthetic-wrong-password',
      new_password: 'Synthetic-New-Password-34!',
    });
    await route.fulfill({ status: 401, body: 'Synthetic provider diagnostic' });
  });
  await current.fill('synthetic-wrong-password');
  await next.fill('Synthetic-New-Password-34!');
  await confirm.fill('Different-Synthetic-Password-35!');
  await submit.click();
  await expect(settings.getByRole('alert')).toContainText('The new passwords do not match.');
  expect(requests).toBe(0);

  await confirm.fill('Synthetic-New-Password-34!');
  allowHttpResponse(path, 401);
  await submit.click();
  await expect(settings.getByRole('alert')).toContainText('Your current password could not be verified.');
  await expect(current).toHaveValue('');
  await expect(settings).not.toContainText('Synthetic provider diagnostic');
  expect(requests).toBe(1);
});
