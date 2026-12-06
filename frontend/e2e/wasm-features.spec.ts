import { expect, test } from '@playwright/test';

test.describe('WASM features end-to-end', () => {
  test('Login password reset blocks weak passphrase via member WASM before hitting API', async ({ page }) => {
    let resetPostCalled = false;

    await page.route('**/api/**', async (route) => {
      const url = route.request().url();
      const method = route.request().method();
      if (url.includes('/api/auth/me')) {
        return route.fulfill({ status: 401, json: { error: 'unauthorized' } });
      }
      if (url.includes('/api/auth/dev-users')) {
        return route.fulfill({ status: 200, json: [] });
      }
      if (url.includes('/api/auth/google/config')) {
        return route.fulfill({ status: 200, json: { enabled: true } });
      }
      if (url.includes('/api/auth/turnstile')) {
        return route.fulfill({ status: 200, json: { enabled: false, site_key: null } });
      }
      if (url.includes('/api/auth/password-reset/status')) {
        return route.fulfill({ status: 200, json: { valid: true, email: 'member@example.org' } });
      }
      if (url.includes('/api/auth/password-reset/complete') && method === 'POST') {
        resetPostCalled = true;
        return route.fulfill({ status: 200, json: { ok: true } });
      }
      return route.fulfill({ status: 200, json: {} });
    });

    await page.goto('/login?google_reset=1&email=member@example.org');

    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();

    const newPw = dialog.getByLabel(/^new password/i);
    const confirmPw = dialog.getByLabel(/^confirm password$/i);
    await newPw.fill('123456789012345');
    await confirmPw.fill('123456789012345');

    await expect(dialog.getByRole('status')).toContainText(/breached|1234567890|sequence/i);

    await dialog.getByRole('button', { name: /reset password/i }).click();
    await expect(dialog.getByRole('alert')).toContainText(/breached|1234567890|sequence/i);
    expect(resetPostCalled).toBe(false);
  });

  test('Grok Bot Studio renders and morphs SVG vectors via studio WASM', async ({ page }) => {
    await page.route('**/api/**', async (route) => {
      const url = route.request().url();
      if (url.includes('/api/auth/me')) {
        return route.fulfill({
          status: 200,
          json: {
            id: 1,
            name: 'Grace Member',
            email: 'member@example.org',
            phone: '0123456789',
            photo_file_id: null,
            avatar_icon: null,
            roles: ['member'],
            role_names: {},
            permissions: ['rides.view'],
            status: 'active',
            terms_accepted: true,
            mfa_ok: true,
            totp_enabled: false,
            has_password: true,
            passkey_count: 0,
            google_verified: false,
            google_email: null,
            badges_opt_out: false,
            privileged: false,
          },
        });
      }
      if (url.includes('/api/auth/turnstile')) {
        return route.fulfill({ status: 200, json: { enabled: false, site_key: null } });
      }
      return route.fulfill({ status: 200, json: [] });
    });

    await page.goto('/studio?shape=circle&face=happy');

    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const stageSvg = page.locator('.grok-studio-stage-svg').first();
    await expect(stageSvg).toBeVisible();

    const firstBodyPath = await stageSvg.locator('path').first().getAttribute('d');
    expect(firstBodyPath).toBeTruthy();
    expect(firstBodyPath!.length).toBeGreaterThan(20);

    // Switch shape and verify WASM path updates dynamically
    const hexBtn = page.getByRole('radio', { name: /hexagon/i }).first();
    await hexBtn.click();
    await expect(page).toHaveURL(/shape=hexagon/);
    await expect
      .poll(async () => stageSvg.locator('path').first().getAttribute('d'))
      .not.toBe(firstBodyPath);
  });
});
