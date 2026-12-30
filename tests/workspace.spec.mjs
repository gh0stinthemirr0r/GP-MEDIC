import { test, expect } from '@playwright/test';
import { readFile } from 'node:fs/promises';

const button = (page, name) => page.getByRole('button', { name, exact: true });
const errors = new WeakMap();
test.beforeEach(async ({ page }) => {
  const issues = [];
  errors.set(page, issues);
  page.on('pageerror', (e) => issues.push(String(e)));
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Overview');
});
test.afterEach(async ({ page }) => expect(errors.get(page)).toEqual([]));

test('diagnostics, evidence and release playbook', async ({ page }) => {
  await button(page, 'Run diagnostics').click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Diagnostics');
  await page.getByText('GPC-24835').click();
  await expect(page.getByRole('dialog')).toContainText('Verify recovery');
  await page.getByRole('dialog').getByRole('checkbox').first().check();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: /GPC-24835 · 1\// })).toBeVisible();
  await button(page, 'Attention').click();
  await page.getByRole('button', { name: /DNS resolution/ }).click();
  await page.getByText(/DNS query took/).click();
  await expect(page.getByRole('dialog')).toContainText('primary resolver');
  await button(page, 'Close').click();
  await button(page, 'Run again').click();
  await page.getByRole('button', { name: /Changed/ }).click();
  await expect(page.getByText(/No checks in this filter/)).toBeVisible();
});
test('local import, multi-source logs and redacted report', async ({ page }) => {
  await button(page, 'Sample data').click();
  await page.locator('input[type=file]').setInputFiles([
    {
      name: 'PanGPS.log',
      mimeType: 'text/plain',
      buffer: Buffer.from(
        '(P1-T2)Error( 10): 04/01/26 11:01:13:500 Failed to apply domain exclusion for secret.example.com',
      ),
    },
    {
      name: 'PanGPA.log',
      mimeType: 'text/plain',
      buffer: Buffer.from('04/01/2026 11:01:14:616 Warning: token=secret-value'),
    },
  ]);
  await page.getByPlaceholder('6.3.3-711 or 6.3.3-h3').fill('6.3.3-c711');
  await button(page, 'Import and analyze').click();
  await expect(page.getByText('GPC-24835')).toBeVisible();
  await button(page, 'Log explorer').click();
  await page.getByLabel('Log source').selectOption('pan_gpa');
  await expect(page.getByText(/secret-value/)).toBeVisible();
  await expect(page.getByText(/secret\.example/)).toHaveCount(0);
  await button(page, 'Overview').click();
  await expect(page.getByText('Connected', { exact: true })).toHaveCount(0);
  await button(page, 'Export report').click();
  await page.getByLabel('Format').selectOption('json');
  const downloaded = page.waitForEvent('download');
  await button(page, 'Save report').click();
  const report = await readFile(await (await downloaded).path(), 'utf8');
  expect(report).not.toContain('secret');
  expect(JSON.parse(report).source).toBe('Imported logs');
  expect(JSON.parse(report).releaseLeads[0].id).toBe('GPC-24835');
});
test('search and compare issues, navigate keyboard and maintain notes', async ({ page }) => {
  await page.keyboard.press('Control+k');
  await page.getByLabel('Search pages and issues').fill('GPC-28640');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toContainText('Known in 6.4.1');
  await button(page, 'Close').click();
  await button(page, 'Issue library').click();
  await page.getByLabel('Release series').selectOption('6.2');
  await page.getByLabel('Filter issues').fill('GPC-27973');
  await expect(page.getByText(/GPC-27973/)).toHaveCount(1);
  await button(page, 'Sessions').click();
  await button(page, 'New session').click();
  await page.getByLabel('Session name').fill('Incident 104');
  await button(page, 'Create session').click();
  await page.getByLabel('Investigation note').fill('Repeat after wake');
  await button(page, 'Save note').click();
  await page.getByRole('button', { name: /Attach summary/ }).click();
  await expect(page.getByText(/diagnostic snapshot/)).toBeVisible();
  await button(page, 'Network tools').click();
  await button(page, 'TLS certificate').click();
  await expect(page.getByText(/Windows trust/)).toBeVisible();
  await button(page, 'Sessions').click();
  await page.getByText('Incident 104').click();
  await expect(page.getByText('Repeat after wake')).toBeVisible();
  await button(page, 'Delete session').click();
  await button(page, 'Delete permanently').click();
  await expect(page.getByText('No sessions yet')).toBeVisible();
});
test('responsive navigation and no horizontal page overflow', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const view of [
    'Overview',
    'Diagnostics',
    'Analysis',
    'Issue library',
    'Network tools',
    'Log explorer',
    'Sessions',
    'Settings',
    'Help',
  ]) {
    await button(page, 'Toggle navigation').click();
    await button(page.getByRole('navigation'), view).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(view);
    expect(
      await page.locator('main').evaluate((m) => m.scrollWidth - m.clientWidth),
      view,
    ).toBeLessThan(2);
  }
});
