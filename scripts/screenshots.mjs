// Generate documentation only from the offline browser build and synthetic data.
import { chromium } from '@playwright/test';
import { resolve } from 'node:path';
import { existsSync } from 'node:fs';

if (!existsSync('build/index.html')) throw new Error('Run npm run build first.');
const browser = await chromium.launch({
  channel: process.platform === 'win32' && !process.env.GP_CHROMIUM ? 'msedge' : undefined,
  executablePath: process.env.GP_CHROMIUM,
});
try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 1090 },
    reducedMotion: 'reduce',
  });
  const origin = 'http://gp-medic.test';
  await page.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname === '/' ? 'index.html' : url.pathname.slice(1);
    if (url.origin !== origin || !/^(assets\/)?[\w.-]+\.(js|css|html|svg|woff2)$/.test(path)) {
      return route.abort();
    }
    return route.fulfill({ path: resolve('build', path) });
  });
  await page.goto(origin);
  await page.getByRole('button', { name: 'Sample data', exact: true }).waitFor();
  await page.evaluate(() => document.fonts.ready);
  const shot = (name) => page.screenshot({ path: 'docs/' + name + '.png', animations: 'disabled' });
  await shot('overview');
  await page.getByRole('navigation').getByRole('button', { name: 'Diagnostics' }).click();
  await page.getByRole('button', { name: 'Attention', exact: true }).click();
  await page.getByRole('button', { name: /DNS resolution/ }).click();
  await page.mouse.move(0, 0);
  await shot('diagnostics');
  await page.getByText('GPC-24835', { exact: true }).click();
  await page.getByRole('dialog').waitFor();
  await page.mouse.move(0, 0);
  await shot('playbook');
} finally {
  await browser.close();
}
