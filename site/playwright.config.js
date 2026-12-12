import { defineConfig } from '@playwright/test'

export default defineConfig({
  use: { baseURL: process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793', screenshot: 'only-on-failure' },
  testDir: './tests',
  workers: 1, // Browser clipboard is shared across tabs.
  testMatch: '**/*.spec.js',
  webServer: process.env.RUSTCRAFT_TEST_URL ? undefined : {
    command: 'npx --no-install wrangler dev --local --ip 127.0.0.1 --port 8793',
    url: 'http://127.0.0.1:8793',
    timeout: 30000,
  },
})
