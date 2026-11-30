import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import fs from 'node:fs';
import path from 'node:path';
import { chromium } from '@playwright/test';

const frontendDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const outDir = path.resolve(frontendDir, process.env.GRACE_RIDE_PREVIEW_OUT_DIR || 'dist');
const port = Number(process.env.GRACE_RIDE_PORT || 4185);
const origin = `http://127.0.0.1:${port}`;
const viteBin = path.resolve(frontendDir, 'node_modules/vite/bin/vite.js');

const preview = spawn(
  process.execPath,
  [viteBin, 'preview', '--host', '127.0.0.1', '--port', String(port), '--strictPort', '--outDir', outDir],
  { cwd: frontendDir, stdio: ['ignore', 'pipe', 'pipe'] },
);
let previewOutput = '';
let previewStarted = false;
const previewReady = new Promise((resolve, reject) => {
  preview.stdout.on('data', (chunk) => {
    previewOutput += String(chunk);
    if (previewOutput.includes(`http://127.0.0.1:${port}/`)) {
      previewStarted = true;
      resolve();
    }
  });
  preview.stderr.on('data', (chunk) => {
    previewOutput += String(chunk);
  });
  preview.on('error', reject);
  preview.on('exit', (code, signal) => {
    if (!previewStarted) {
      reject(new Error(`Vite preview exited before binding its port (code=${code}, signal=${signal}): ${previewOutput}`));
    }
  });
});
let browser;

try {
  let startupTimeout;
  try {
    await Promise.race([
      previewReady,
      new Promise((_, reject) => {
        startupTimeout = setTimeout(
          () => reject(new Error(`Vite preview did not announce readiness on ${origin}: ${previewOutput}`)),
          15_000,
        );
      }),
    ]);
  } finally {
    clearTimeout(startupTimeout);
  }
  const expectedBuild = JSON.parse(fs.readFileSync(path.join(outDir, 'version.json'), 'utf8')).build;
  const versionResponse = await fetch(`${origin}/version.json`, { cache: 'no-store' });
  const servedBuild = versionResponse.ok ? (await versionResponse.json()).build : null;
  assert.equal(servedBuild, expectedBuild, 'the spawned preview must serve the requested build output');
  browser = await chromium.launch({
    headless: true,
    ...(process.env.CHROMIUM_EXECUTABLE ? { executablePath: process.env.CHROMIUM_EXECUTABLE } : {}),
  });

  // #21: model a fresh installation, wait for first activation/control, then reload offline.
  const pwaContext = await browser.newContext({ serviceWorkers: 'allow' });
  const pwaPage = await pwaContext.newPage();
  const assetFailures = [];
  const assetResponses = [];
  pwaPage.on('requestfailed', (request) => {
    if (new URL(request.url()).pathname.startsWith('/assets/')) {
      assetFailures.push({ url: request.url(), error: request.failure()?.errorText });
    }
  });
  pwaPage.on('response', (response) => {
    if (new URL(response.url()).pathname.startsWith('/assets/')) {
      assetResponses.push({ url: response.url(), status: response.status(), fromServiceWorker: response.fromServiceWorker() });
    }
  });
  await pwaPage.route('**/api/**', (route) =>
    route.fulfill({ status: 401, contentType: 'application/json', body: JSON.stringify({ error: 'synthetic unauthenticated' }) }),
  );
  await pwaPage.goto(`${origin}/login`, { waitUntil: 'networkidle' });
  await pwaPage.evaluate(async () => globalThis.navigator.serviceWorker.ready);
  await pwaPage.waitForFunction(() => Boolean(globalThis.navigator.serviceWorker.controller));
  const precache = await pwaPage.evaluate(async () => {
    const names = await globalThis.caches.keys();
    const urls = await Promise.all(names.map(async (name) =>
      (await (await globalThis.caches.open(name)).keys()).map((request) => request.url),
    ));
    return { controlled: Boolean(globalThis.navigator.serviceWorker.controller), entries: urls.flat() };
  });
  await pwaContext.setOffline(true);
  await pwaPage.reload({ waitUntil: 'domcontentloaded' });
  await pwaPage.getByRole('heading', { name: 'Welcome back!' }).waitFor({ state: 'visible' });
  assert.equal(precache.controlled, true, 'the new profile should be controlled by the active worker');
  assert.ok(precache.entries.some((url) => url.includes('/assets/index-')), 'main app bundle should be precached');
  assert.equal(assetFailures.length, 0, 'no hashed assets should fail on the offline reload');
  assert.ok(assetResponses.some((response) => response.fromServiceWorker), 'assets should be served from the worker');
  const pwaEvidence = {
    controlled: precache.controlled,
    precacheEntries: precache.entries.length,
    offlineReloadUrl: pwaPage.url(),
    heading: await pwaPage.getByRole('heading', { name: 'Welcome back!' }).innerText(),
    assetResponses: assetResponses.filter((response) => response.fromServiceWorker).length,
    assetFailures,
  };
  await pwaContext.close();

  // #25: the signed-in member's first account lookup is temporarily unavailable.
  const authContext = await browser.newContext({ serviceWorkers: 'allow' });
  const authPage = await authContext.newPage();
  await authPage.clock.install();
  const lookups = [];
  const member = {
    id: 777,
    name: 'Synthetic Test Member',
    email: 'offline-test@example.invalid',
    phone: '',
    photo_file_id: null,
    roles: [],
    role_names: {},
    permissions: [],
    status: 'active',
    terms_accepted: true,
    mfa_ok: false,
    totp_enabled: false,
    has_password: true,
    passkey_count: 0,
    badges_opt_out: false,
    privileged: false,
    unread: 0,
    groups: [],
    dev_mode: false,
  };
  await authPage.route('**/api/**', async (route) => {
    const url = new URL(route.request().url());
    if (url.pathname === '/api/auth/me') {
      lookups.push(lookups.length + 1);
      return lookups.length === 1
        ? route.fulfill({ status: 503, contentType: 'application/json', body: JSON.stringify({ error: 'synthetic temporary outage' }) })
        : route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(member) });
    }
    return route.fulfill({ status: 404, contentType: 'application/json', body: JSON.stringify({ error: 'synthetic fixture' }) });
  });
  await authPage.goto(`${origin}/`, { waitUntil: 'networkidle' });
  await authPage.getByRole('heading', { name: 'Welcome back!' }).waitFor({ state: 'visible' });
  const initialUrl = authPage.url();
  assert.equal(lookups.length, 1, 'initial account lookup should fail once');
  await authPage.clock.fastForward(30_000);
  await authPage.getByText('Synthetic Test Member').first().waitFor({ state: 'visible' });
  assert.equal(lookups.length, 2, 'the active retry interval should make a second lookup');
  const recoveredUrl = new URL(authPage.url());
  const recoveredBody = await authPage.locator('body').innerText();
  assert.equal(recoveredUrl.pathname, '/', 'successful retry should return from Login to Home');
  assert.ok(recoveredBody.includes('Synthetic Test Member'), 'Home should display the signed-in synthetic member');
  const authEvidence = {
    initialUrl,
    recoveredUrl: authPage.url(),
    lookupStatuses: [503, 200],
    memberVisible: recoveredBody.includes('Synthetic Test Member'),
  };

  console.log(JSON.stringify({ item21: pwaEvidence, item25: authEvidence }, null, 2));
} finally {
  await browser?.close();
  if (preview.exitCode === null) {
    const stopped = new Promise((resolve) => preview.once('exit', resolve));
    preview.kill('SIGTERM');
    await stopped;
  }
}
