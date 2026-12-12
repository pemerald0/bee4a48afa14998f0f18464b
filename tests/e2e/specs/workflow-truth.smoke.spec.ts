// @smoke @workflow-truth — PR-1 browser evidence for production-backed workflows.
//
// These journeys intentionally use the real Dioxus server functions and local
// Auth/Storage HTTP contracts. They do not stub application responses.
import { test, expect, type Page } from '@playwright/test';
import { enforceOfflineAllowlist, assertNoUnexpectedOrigins } from '../fixtures/network-policy';
import { watchConsole, assertNoConsoleErrors } from '../fixtures/console-guard';

// Real secure-cookie journeys use the runner's loopback-only HTTPS listener.
const accountTestOrigin = process.env.E2E_ACCOUNT_HTTPS_ORIGIN;
if (accountTestOrigin) {
  if (accountTestOrigin !== 'https://127.0.0.1:8443') {
    throw new Error('Account browser evidence requires the isolated HTTPS origin');
  }
  test.use({ baseURL: accountTestOrigin, ignoreHTTPSErrors: true });
}

const FIXTURE_PASSWORD = 'e2e-password';
const MANAGER_EMAIL = 'e2e-manager-a@example.test';
const TEACHER_EMAIL = 'e2e-teacher-a@example.test';
const STUDENT_EMAIL = 'e2e-pr1-student@example.test';
const CREATED_TEACHER_EMAIL = 'e2e-pr1-teacher@example.test';
const PARENT_EMAIL = 'e2e-pr1-parent@example.test';
const EMPTY_CLASS = 'E2E Empty Class A';
const GUIDED_ASSIGNMENT = 'E2E Guided Publish Draft';

type CreationRole = 'Student' | 'Teacher' | 'Parent';

async function signIn(page: Page, email: string, password = FIXTURE_PASSWORD, completeSetup = password !== FIXTURE_PASSWORD): Promise<void> {
  // This workflow intentionally asserts English product labels. Make the locale
  // contract explicit now that those labels are correctly localized instead of
  // relying on the old hardcoded-English implementation.
  await page.addInitScript(() => localStorage.setItem('edutalent_locale', 'en'));
  await page.goto('/');
  await page.locator('input[name="email"]').fill(email);
  await page.locator('input[type="password"]').fill(password);
  await page.getByRole('button', { name: /sign in|ورود/i }).click();
  if (completeSetup) {
    // A manager-issued credential permits setup only. Finish setup through the
    // real form before any student, teacher or parent dashboard assertions.
    const permanentPassword = 'E2eWorkflow!Permanent42';
    await expect(page.getByRole('heading', { name: 'Set your password' })).toBeVisible();
    await page.locator('input[name="first-login-password"]').fill(permanentPassword);
    await page.locator('input[name="first-login-password-confirmation"]').fill(permanentPassword);
    await saveFirstPassword(page);
    await page.locator('input[name="email"]').fill(email);
    await page.locator('input[name="password"]').fill(permanentPassword);
    await page.getByRole('button', { name: 'Sign In', exact: true }).click();
  }
  await expect(page).toHaveURL(/\/dashboard$/);
}

async function saveFirstPassword(page: Page): Promise<void> {
  const [response] = await Promise.all([
    page.waitForResponse(res =>
      new URL(res.url()).pathname === '/api/auth/first-login' && res.request().method() === 'POST',
      { timeout: 10_000 }),
    page.getByRole('button', { name: 'Save password', exact: true }).click(),
  ]);
  expect(response.status(), 'setup must save the selected password').toBe(204);
}

async function endSession(page: Page): Promise<void> {
  const response = await page.context().request.post('/api/auth/logout');
  expect(response.ok(), 'role-switch logout endpoint must succeed').toBeTruthy();
  await page.goto('/');
  await expect(page).toHaveURL(/\/$/);
}

function actionWithIcon(page: Page, icon: string) {
  return page.locator('button', {
    has: page.locator('span.material-icons-outlined', {
      hasText: new RegExp(`^${icon}$`),
    }),
  }).first();
}

function creationRoleTab(page: Page, role: CreationRole) {
  const roleIndex: Record<CreationRole, number> = {
    Student: 0,
    Teacher: 1,
    Parent: 2,
  };
  return page.getByRole('tab').nth(roleIndex[role]);
}

async function openUserCreation(page: Page): Promise<void> {
  await page.goto('/dashboard');
  await page.getByTestId('school-manager-home').getByRole('link', { name: 'School directory', exact: true }).click();
  await actionWithIcon(page, 'person_add').click();
  const roleTabs = page.getByRole('tab');
  await expect(roleTabs).toHaveCount(3);
  await expect(creationRoleTab(page, 'Student')).toHaveAttribute('aria-selected', 'true');
}

async function revealTemporaryPassword(page: Page): Promise<string> {
  await expect(page.getByText('Account created successfully.', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: /reveal once/i }).click();
  const password = (await page.locator('code').textContent())?.trim() ?? '';
  expect(password.length, 'server-generated temporary credential must be returned once').toBeGreaterThan(10);
  expect(password).not.toContain('••');
  return password;
}

async function createStudent(page: Page): Promise<string> {
  await creationRoleTab(page, 'Student').click();
  await page.getByLabel('First name').fill('E2E PR1');
  await page.getByLabel('Last name').fill('Student');
  await page.getByLabel('Email').fill(STUDENT_EMAIL);
  await page.getByLabel('Date of birth').fill('2012-05-10');
  await page.getByLabel('Student ID').fill('E2E-PR1-STUDENT');
  await page.getByLabel('Grade level').fill('8');
  await page.getByLabel('Enrollment date').fill('2026-08-22');
  await page.getByLabel('Academic year').fill('2026-2027');
  await page.getByLabel('Class enrollment').selectOption({ label: `${EMPTY_CLASS} · E2E Mathematics` });
  await page.getByRole('button', { name: 'Create account', exact: true }).click();
  return revealTemporaryPassword(page);
}

async function createTeacher(page: Page): Promise<string> {
  await creationRoleTab(page, 'Teacher').click();
  await page.getByLabel('First name').fill('E2E PR1');
  await page.getByLabel('Last name').fill('Teacher');
  await page.getByLabel('Email').fill(CREATED_TEACHER_EMAIL);
  await page.getByLabel('Phone').fill('+41000000001');
  await page.getByLabel('Employee ID').fill('E2E-PR1-TEACHER');
  await page.getByLabel('Department').fill('Mathematics');
  await page.getByLabel('Hire date').fill('2026-08-01');
  await page.getByRole('checkbox', { name: /E2E Mathematics \(E2EMATH\)/ }).check();
  await page.getByRole('checkbox', { name: /E2E Class A1 · E2E Mathematics/ }).check();
  await page.getByRole('button', { name: 'Create account', exact: true }).click();
  return revealTemporaryPassword(page);
}

async function createParent(page: Page): Promise<string> {
  await creationRoleTab(page, 'Parent').click();
  await page.getByLabel('First name').fill('E2E PR1');
  await page.getByLabel('Last name').fill('Parent');
  await page.getByLabel('Email').fill(PARENT_EMAIL);
  await page.getByLabel('Phone').fill('+41000000002');
  await page.getByLabel('Parent ID').fill('E2E-PR1-PARENT');
  await page.getByRole('checkbox', { name: new RegExp(`E2E PR1 Student .* ${STUDENT_EMAIL}`) }).check();
  await page.getByRole('button', { name: 'Create account', exact: true }).click();
  return revealTemporaryPassword(page);
}

async function openGuidedAssignment(page: Page): Promise<void> {
  await actionWithIcon(page, 'assignment').click();
  const card = page
    .getByText(GUIDED_ASSIGNMENT, { exact: true })
    .locator('xpath=ancestor::article[1]');
  await expect(card).toBeVisible();
  await card.getByRole('button', { name: 'View details', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText(GUIDED_ASSIGNMENT);
}

async function openStudentAssignmentCard(page: Page) {
  await actionWithIcon(page, 'assignment').click();
  const card = page
    .getByText(GUIDED_ASSIGNMENT, { exact: true })
    .locator('xpath=ancestor::article[1]');
  await expect(card).toBeVisible();
  return card;
}

test.beforeEach(async ({ page }) => {
  await enforceOfflineAllowlist(page);
  watchConsole(page);
});

test.afterEach(() => {
  assertNoUnexpectedOrigins();
  assertNoConsoleErrors();
});

test('manager provisions Student Teacher Parent and guided publish persists @smoke @workflow-truth', async ({ page }) => {
  test.setTimeout(120_000);

  // The teacher first proves an empty class cannot be falsely published.
  await signIn(page, TEACHER_EMAIL);
  await actionWithIcon(page, 'assignment').click();
  const draftCard = page
    .getByText(GUIDED_ASSIGNMENT, { exact: true })
    .locator('xpath=ancestor::article[1]');
  await page.getByRole('button', { name: 'Draft', exact: true }).click();
  await expect(draftCard).toBeVisible();
  await expect(draftCard).toContainText('Draft');
  await page.getByRole('button', { name: 'Active', exact: true }).click();
  await expect(draftCard).toHaveCount(0);
  await page.getByRole('button', { name: 'All', exact: true }).click();
  await openGuidedAssignment(page);
  await page.getByRole('dialog').getByRole('button', { name: 'Publish', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText(/no active enrolled students/i);
  await endSession(page);

  // The manager provisions all three supported roles through the browser. The
  // Student is enrolled into the previously-empty class in the same atomic
  // provisioning workflow; the Parent is linked to that newly-created Student.
  await signIn(page, MANAGER_EMAIL);
  await openUserCreation(page);
  const studentPassword = await createStudent(page);
  const teacherPassword = await createTeacher(page);
  const parentPassword = await createParent(page);
  await endSession(page);

  // After the real enrollment exists, the original teacher can publish and the
  // assignment becomes visible to the newly-provisioned Student.
  await signIn(page, TEACHER_EMAIL);
  await openGuidedAssignment(page);
  await page.getByRole('dialog').getByRole('button', { name: 'Publish', exact: true }).click();
  await expect(page.getByText('Assignment published.', { exact: true })).toBeVisible();
  const publishedCard = page
    .getByText(GUIDED_ASSIGNMENT, { exact: true })
    .locator('xpath=ancestor::article[1]');
  // Lifecycle remains Published while the separate derived phase is Active;
  // the generated student assignment count and journey below prove the
  // publication transaction persisted its downstream record.
  await expect(publishedCard).toContainText('Published');
  await expect(publishedCard).toContainText('Active');
  await expect(publishedCard).toContainText('0/1 submitted');
  await endSession(page);

  // The newly-created Student authenticates with the generated credential.
  // Browser acceptance runs with the personalization provider intentionally
  // unavailable, so publication must remain truthful: the student sees an
  // explicit preparation/unavailable state and never receives the teacher's
  // source text or a work action as though personalization had succeeded.
  await signIn(page, STUDENT_EMAIL, studentPassword);
  const studentCard = await openStudentAssignmentCard(page);
  await expect(studentCard).toContainText('Pending');
  await studentCard.getByRole('button', { name: 'Start assignment', exact: true }).click();
  const deliveryDialog = page.getByRole('dialog');
  await expect(deliveryDialog).toBeVisible();
  await expect(deliveryDialog.getByRole('status')).toContainText(
    /Your assignment is being prepared|Personalized assignment is temporarily unavailable/,
  );
  await expect(deliveryDialog).not.toContainText(
    'Must remain draft until an active student is enrolled.',
  );
  await expect(
    deliveryDialog.getByRole('button', { name: 'Open my submission', exact: true }),
  ).toHaveCount(0);
  await endSession(page);

  // A newly-created Teacher can authenticate with the one-time credential and
  // sees the persisted class assignment as an available assignment-form class.
  await signIn(page, CREATED_TEACHER_EMAIL, teacherPassword);
  await actionWithIcon(page, 'assignment').click();
  await page.getByRole('button', { name: 'Create assignment', exact: true }).first().click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(page.getByRole('dialog').locator('select').first().locator('option', { hasText: 'E2E Class A1' })).toHaveCount(1);
  await endSession(page);

  // The newly-created Parent authenticates and sees only the child linked by
  // the manager's provisioning transaction.
  await signIn(page, PARENT_EMAIL, parentPassword);
  const home = page.getByTestId('parent-home');
  await expect(home.getByRole('button', { name: 'E2E PR1 Student', exact: true })).toBeVisible();
  await expect(home.getByRole('button', { name: 'E2E Student B', exact: true })).toHaveCount(0);
});

test('manager Settings and Profile open distinct keyboard-accessible screens @smoke @workflow-truth @account', async ({ page }) => {
  await signIn(page, MANAGER_EMAIL);
  await page.goto('/dashboard/settings');
  const settings = page.getByTestId('account-settings');
  await expect(settings).toBeVisible();
  await expect(page.getByTestId('account-profile')).toHaveCount(0);

  const current = settings.locator('#account-current-password');
  const next = settings.locator('#account-new-password');
  const confirm = settings.locator('#account-confirm-password');
  await current.focus();
  await page.keyboard.press('Tab');
  await expect(next).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(confirm).toBeFocused();

  await page.locator('.et-account__header-link').click();
  await expect(page).toHaveURL(/\/dashboard\/profile$/);
  await expect(page.getByTestId('account-profile')).toBeVisible();
  await expect(settings).toHaveCount(0);
  await expect(page.locator('input[type="password"]')).toHaveCount(0);
});

test('knowledge storage unavailable state recovers and real PDF upload persists @smoke @workflow-truth', async ({ page, request }) => {
  const unavailable = await request.post('http://127.0.0.1:9100/__e2e/storage-mode', {
    data: { mode: 'unavailable' },
  });
  expect(unavailable.ok()).toBeTruthy();

  await signIn(page, MANAGER_EMAIL);
  await page.getByTestId('school-manager-home').getByRole('link', { name: 'Knowledge submissions', exact: true }).click();
  await expect(page.getByText(/Knowledge storage is temporarily unavailable/i)).toBeVisible();
  await expect(page.getByLabel('PDF file *')).toBeDisabled();

  const ready = await page.context().request.post('http://127.0.0.1:9100/__e2e/storage-mode', {
    data: { mode: 'ready' },
  });
  expect(ready.ok()).toBeTruthy();
  await page.getByRole('button', { name: 'Retry storage check', exact: true }).click();
  await expect(page.getByText(/Private knowledge storage is ready/i)).toBeVisible();
  await expect(page.getByLabel('PDF file *')).toBeEnabled();

  await page.getByLabel('Title *').fill('E2E PR1 Uploaded PDF');
  await page.getByLabel('PDF file *').setInputFiles({
    name: 'e2e-pr1.pdf',
    mimeType: 'application/pdf',
    buffer: Buffer.from('%PDF-1.4\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n'),
  });
  await page.getByRole('button', { name: 'Upload for review', exact: true }).click();

  await expect(page.getByRole('status')).toContainText(/uploaded and registered with status submitted/i);
  const submission = page
    .getByText('E2E PR1 Uploaded PDF', { exact: true })
    .locator('xpath=ancestor::article[1]');
  await expect(submission).toContainText('Submitted');
  await expect(submission.getByRole('button', { name: 'Edit', exact: true })).toBeEnabled();
  await expect(submission).not.toContainText('Published');
});

test('manager can replace a lost credential and first login must set a password and can recover it @smoke @workflow-truth @account', async ({ page }) => {
  const email = 'e2e-first-login-student@example.test';
  await signIn(page, MANAGER_EMAIL);
  await openUserCreation(page);
  await page.getByLabel('First name').fill('E2E Credential');
  await page.getByLabel('Last name').fill('Student');
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Date of birth').fill('2012-05-10');
  await page.getByLabel('Student ID').fill('E2E-FIRST-LOGIN');
  await page.getByLabel('Grade level').fill('8');
  await page.getByLabel('Enrollment date').fill('2026-08-22');
  await page.getByLabel('Academic year').fill('2026-2027');
  await page.getByRole('button', { name: 'Create account', exact: true }).click();
  const supersededSecret = await revealTemporaryPassword(page);

  await page.reload();
  await openUserCreation(page);
  const unclaimed = page.getByRole('region', { name: 'Unclaimed accounts' });
  const account = unclaimed.getByRole('listitem').filter({ hasText: email });
  await expect(account).toBeVisible();
  await expect(page.locator('code')).toHaveCount(0);
  await account.getByTestId('credential-reissue').click();
  await page.getByTestId('credential-reissue-confirm').click();
  await expect(page.getByText('New temporary credential issued.')).toBeVisible();
  await page.getByTestId('credential-reveal').click();
  const setupSecret = (await page.locator('code').textContent())?.trim() ?? '';
  expect(setupSecret).not.toBe(supersededSecret);
  expect(setupSecret.length).toBeGreaterThan(32);

  await endSession(page);
  const revoked = await page.request.post('/api/auth/login', {
    data: { email, password: supersededSecret },
  });
  expect(revoked.status()).toBe(401);
  await page.locator('input[name="email"]').fill(email);
  await page.locator('input[name="password"]').fill(setupSecret);
  await page.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Set your password', exact: true })).toBeVisible();
  const cookies = await page.context().cookies();
  expect(cookies.map(cookie => cookie.name)).not.toContain('access_token');
  expect(cookies.map(cookie => cookie.name)).not.toContain('refresh_token');
  expect(cookies.find(cookie => cookie.name === '__Secure-edu_first_login')).toMatchObject({
    path: '/api/auth/first-login', httpOnly: true, secure: true, sameSite: 'Strict',
  });
  expect((await page.request.post('/api/auth/whoami', { data: {} })).status()).toBe(401);
  // Reload can resume setup, but the original slip cannot create a second setup.
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Set your password', exact: true })).toBeVisible();
  expect((await page.request.post('/api/auth/login', { data: { email, password: setupSecret } })).status()).toBe(401);

  const password = 'E2eFirstLogin!Permanent42';
  await page.locator('input[name="first-login-password"]').fill(password);
  await page.locator('input[name="first-login-password-confirmation"]').fill(password);
  await page.getByLabel('Create a one-time recovery code to save offline (optional)', { exact: true }).check();
  await page.getByRole('button', { name: 'Save password', exact: true }).click();
  const backup = (await page.locator('.et-auth-recovery-secret code').textContent())?.trim() ?? '';
  expect(backup).toMatch(/^[a-f0-9]{64}$/);
  await page.getByRole('button', { name: 'I saved the code. Continue to sign-in' }).click();
  await expect(page.locator('input[name="email"]')).toBeVisible();
  expect((await page.request.post('/api/auth/first-login', { data: { new_password: password } })).status()).toBe(401);
  expect((await page.request.post('/api/auth/login', { data: { email, password: setupSecret } })).status()).toBe(401);
  await signIn(page, email, password, false);
  const oldAuth = (await page.context().cookies()).filter(c => ['access_token', 'refresh_token'].includes(c.name));
  expect(oldAuth).toHaveLength(2);
  await endSession(page);

  const reset = 'E2eRecovered!Permanent42';
  expect((await page.request.post('/api/auth/recovery/complete', {data: {new_password:reset}})).status()).toBe(401);
  await page.getByRole('button', { name: /forgot password/i }).click();
  await page.getByRole('button', { name: 'Use a saved recovery code' }).click();
  await expect(page.getByRole('heading', { name: 'Set a new password' })).toHaveCount(0);
  await page.getByLabel('Recovery code', { exact: true }).fill(backup);
  await page.getByRole('button', { name: 'Verify code' }).click();
  await expect(page.getByRole('heading', { name: 'Set a new password' })).toBeVisible();
  expect((await page.request.post('/api/auth/whoami', {data:{}})).status()).toBe(401);
  expect((await page.request.post('/api/auth/recovery/verify', {data:{method:'backup',code:backup}})).status()).toBe(401);
  expect((await page.context().cookies()).find(c => c.name === '__Secure-edu_recovery')).toMatchObject({
    path:'/api/auth/recovery', httpOnly:true, secure:true, sameSite:'Strict',
  });
  await page.reload();
  await page.getByRole('button', { name: /forgot password/i }).click();
  await expect(page.getByRole('heading', { name: 'Set a new password' })).toBeVisible();
  await page.locator('input[name="recovery-password"]').fill(reset);
  await page.locator('input[name="recovery-confirmation"]').fill(reset);
  await page.getByRole('button', { name: 'Reset password' }).click();
  await expect(page.getByRole('heading', { name: 'Password reset' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Back to sign-in' })).toBeVisible();
  expect((await page.request.post('/api/auth/recovery/complete',{data:{new_password:reset}})).status()).toBe(401);
  await page.context().addCookies(oldAuth);
  expect((await page.request.post('/api/auth/whoami', {data:{}})).status()).toBe(401);
  await endSession(page);
  expect((await page.request.post('/api/auth/login',{data:{email,password}})).status()).toBe(401);
  await signIn(page, email, reset, false);

  await endSession(page);
  await signIn(page, MANAGER_EMAIL);
  await openUserCreation(page);
  await expect(unclaimed.getByRole('listitem').filter({ hasText: email })).toHaveCount(0);
});
