import { defineConfig } from '@playwright/test'

const wrangler = 'npx --no-install wrangler'
const local = '--local --persist-to .wrangler/playwright'

export default defineConfig({
  use: { baseURL: process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793', screenshot: 'only-on-failure' },
  testDir: './tests',
  workers: 1, // Browser clipboard is shared across tabs.
  testMatch: '**/*.spec.js',
  webServer: process.env.RUSTCRAFT_TEST_URL ? undefined : {
    // Count real page visits in the test database, including on a clean CI runner.
    command: [
      `${wrangler} d1 execute TRAFFIC ${local} --file=traffic.sql`,
      `${wrangler} dev ${local} --ip 127.0.0.1 --port 8793`,
    ].join(' && '),
    url: 'http://127.0.0.1:8793',
    timeout: 30000,
  },
})
