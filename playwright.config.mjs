import { defineConfig } from '@playwright/test';
export default defineConfig({
  testDir: 'tests',
  testMatch: '**/*.spec.mjs',
  workers: 1,
  timeout: 30000,
  use: {
    baseURL: 'http://127.0.0.1:4191',
    channel: process.platform === 'win32' && !process.env.GP_CHROMIUM ? 'msedge' : undefined,
    launchOptions: { executablePath: process.env.GP_CHROMIUM },
    viewport: { width: 1360, height: 900 },
    screenshot: 'only-on-failure',
  },
  webServer: {
    command: 'npm run preview -- --host 127.0.0.1 --port 4191 --strictPort',
    url: 'http://127.0.0.1:4191',
    timeout: 30000,
  },
});
