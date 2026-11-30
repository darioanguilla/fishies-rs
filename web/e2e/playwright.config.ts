import { defineConfig, devices } from '@playwright/test';

// Port and directory of the static server. While `trunk serve` is running it
// holds port 8080 (reuseExistingServer would test against it, and its live
// reload breaks the tests) and rewrites ../dist with debug builds, so use
// E2E_PORT and a release build in its own E2E_DIST directory instead.
const port = Number(process.env.E2E_PORT ?? 8080);
const dist = process.env.E2E_DIST ?? '../dist';

/**
 * See https://playwright.dev/docs/test-configuration.
 */
export default defineConfig({
  testDir: '.',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  workers: process.env.CI ? 1 : undefined,
  reporter: [
    ['html'],
    ['list']
  ],
  use: {
    baseURL: `http://localhost:${port}`,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
  },

  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
    {
      name: 'firefox',
      use: { ...devices['Desktop Firefox'] },
    },
  ],

  webServer: {
    command: `npx http-server "${dist}" -p ${port} -c-1 --silent`,
    port,
    timeout: 120000,
    reuseExistingServer: !process.env.CI,
  },
});
