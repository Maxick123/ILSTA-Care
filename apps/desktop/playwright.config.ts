import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './visual',
  timeout: 30_000,
  retries: 0,
  workers: 1,
  reporter: 'list',
  use: { baseURL: 'http://127.0.0.1:5173', channel: 'msedge', viewport: { width: 1440, height: 900 } },
  webServer: {
    command: 'pnpm dev:web',
    url: 'http://127.0.0.1:5173',
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
  },
});
