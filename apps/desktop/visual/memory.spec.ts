import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const routes = ['dashboard', 'dashboard/computer', 'diagnostics', 'repair', 'apps', 'network', 'assistant', 'recovery', 'settings'];

test('repeated navigation releases page DOM and listeners', async ({ page }) => {
  test.setTimeout(60_000);
  await installIpcFixture(page);
  const externalRequests: string[] = [];
  page.on('request', (request) => {
    if (/^https?:/.test(request.url()) && !request.url().startsWith('http://127.0.0.1:5173/')) externalRequests.push(request.url());
  });
  await page.goto('/#/dashboard');
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Performance.enable');
  const cycle = async (repetitions: number) => {
    await page.evaluate(async ({ pageRoutes, count }) => {
      for (let n = 0; n < count; n++) {
        for (const route of pageRoutes) {
          window.location.hash = `#/${route}`;
          await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
        }
      }
      window.location.hash = '#/dashboard';
      await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    }, { pageRoutes: routes, count: repetitions });
  };
  const snapshot = async () => {
    await cdp.send('HeapProfiler.collectGarbage');
    const dom = await cdp.send('Memory.getDOMCounters');
    const perf = await cdp.send('Performance.getMetrics');
    return {
      documents: dom.documents as number,
      nodes: dom.nodes as number,
      listeners: dom.jsEventListeners as number,
      heapMiB: Number((Number(perf.metrics.find((metric: { name: string }) => metric.name === 'JSHeapUsedSize')?.value) / 1_048_576).toFixed(2)),
    };
  };
  await cycle(3);
  const before = await snapshot();
  await cycle(25);
  const after = await snapshot();
  const output = path.resolve(process.cwd(), '../../reports/local/perf');
  await mkdir(output, { recursive: true });
  await writeFile(path.join(output, 'web-route-memory.json'), JSON.stringify({ routes, transitions: 25 * routes.length, before, after, externalRequests }, null, 2));
  expect(externalRequests).toEqual([]);
  expect(after.documents).toBeLessThanOrEqual(before.documents + 1);
  expect(after.nodes).toBeLessThanOrEqual(before.nodes + 100);
  expect(after.listeners).toBeLessThanOrEqual(before.listeners + 20);
  expect(after.heapMiB).toBeLessThanOrEqual(before.heapMiB + 12);
});
