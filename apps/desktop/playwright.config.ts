import { defineConfig } from '@playwright/test';

const visualPort = Number(process.env.ILSTA_VISUAL_PORT ?? '5173');

export default defineConfig({
  testDir: './visual',
  timeout: 30_000,
  retries: 0,
  workers: 1,
  reporter: 'list',
  use: { baseURL: `http://127.0.0.1:${visualPort}`, channel: 'msedge', viewport: { width: 1440, height: 900 } },
  webServer: {
    command: `pnpm exec vite --host 127.0.0.1 --port ${visualPort} --strictPort`,
    url: `http://127.0.0.1:${visualPort}`,
    reuseExistingServer: false,
    timeout: 30_000,
  },
});
