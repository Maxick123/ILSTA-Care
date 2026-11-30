import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './qaFixture';

const outputDir = path.resolve(process.cwd(), '../../reports/local/qa');
const allRoutes = ['dashboard', 'dashboard/computer', 'diagnostics', 'repair', 'apps', 'network', 'assistant', 'recovery', 'settings'];

type Profile = 'lite' | 'balanced' | 'performance';

async function snapshot(page: import('@playwright/test').Page, cdp: import('@playwright/test').CDPSession) {
  await cdp.send('HeapProfiler.collectGarbage');
  const dom = await cdp.send('Memory.getDOMCounters');
  const perf = await cdp.send('Performance.getMetrics');
  const metric = (name: string) => Number(perf.metrics.find((entry) => entry.name === name)?.value ?? 0);
  return {
    documents: dom.documents as number,
    nodes: dom.nodes as number,
    listeners: dom.jsEventListeners as number,
    heapMiB: Number((metric('JSHeapUsedSize') / 1_048_576).toFixed(2)),
    heapTotalMiB: Number((metric('JSHeapTotalSize') / 1_048_576).toFixed(2)),
    layoutCount: metric('LayoutCount'),
    recalcStyleCount: metric('RecalcStyleCount'),
    taskDuration: Number(metric('TaskDuration').toFixed(3)),
  };
}

test('profile comparison: image mounting, DOM size and heap', async ({ page }) => {
  test.setTimeout(120_000);
  await mkdir(outputDir, { recursive: true });
  const results: Record<string, unknown> = {};
  for (const profile of ['lite', 'balanced', 'performance'] as Profile[]) {
    await page.addInitScript(() => { window.localStorage.clear(); });
    await installIpcFixture(page, profile);
    await page.goto('/#/dashboard');
    await page.waitForSelector('.app-shell');
    await page.waitForTimeout(1200);
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Performance.enable');
    const entry = {
      profile,
      images: await page.evaluate(() => Array.from(document.images).map((image) => ({
        file: image.currentSrc.split('/').pop(),
        naturalWidth: image.naturalWidth,
        naturalHeight: image.naturalHeight,
        cssWidth: Math.round(image.getBoundingClientRect().width),
        cssHeight: Math.round(image.getBoundingClientRect().height),
      }))),
      schematicVisible: await page.evaluate(() => {
        const node = document.querySelector('.digital-pc__schematic') as HTMLElement | null;
        return node ? getComputedStyle(node).display !== 'none' : false;
      }),
      filters: await page.evaluate(() => Array.from(document.querySelectorAll<HTMLElement>('.digital-pc *'))
        .map((node) => getComputedStyle(node).filter)
        .filter((value) => value && value !== 'none')),
      metrics: await snapshot(page, cdp),
    };
    results[profile] = entry;
    await page.screenshot({ path: path.join(outputDir, `profile-${profile}.png`) });
    await page.goto('about:blank');
  }
  await writeFile(path.join(outputDir, 'profiles.json'), JSON.stringify(results, null, 2));
  expect(results.performance).toBeTruthy();
});

test('repeated route transitions do not accumulate DOM or listeners', async ({ page }) => {
  test.setTimeout(180_000);
  await mkdir(outputDir, { recursive: true });
  await installIpcFixture(page, 'performance');
  const externalRequests: string[] = [];
  page.on('request', (request) => {
    if (/^https?:/.test(request.url()) && !request.url().startsWith('http://127.0.0.1:5173/')) externalRequests.push(request.url());
  });
  await page.goto('/#/dashboard');
  await page.waitForSelector('.app-shell');
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Performance.enable');
  const cycle = async (count: number) => {
    await page.evaluate(async ({ list, repetitions }) => {
      for (let index = 0; index < repetitions; index++) {
        for (const route of list) {
          window.location.hash = `#/${route}`;
          await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
        }
      }
      window.location.hash = '#/dashboard';
      await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    }, { list: allRoutes, repetitions: count });
  };
  await cycle(5);
  const before = await snapshot(page, cdp);
  await cycle(40);
  const after = await snapshot(page, cdp);
  await writeFile(path.join(outputDir, 'route-cycle.json'), JSON.stringify({
    transitions: 45 * allRoutes.length, before, after, externalRequests,
  }, null, 2));
  expect(externalRequests).toEqual([]);
  expect(after.nodes).toBeLessThanOrEqual(before.nodes + 100);
  expect(after.listeners).toBeLessThanOrEqual(before.listeners + 20);
  expect(after.heapMiB).toBeLessThanOrEqual(before.heapMiB + 8);
});

test('image decode cost and repeat decode stability', async ({ page }) => {
  await mkdir(outputDir, { recursive: true });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await page.waitForSelector('.digital-pc__image');
  const decode = await page.evaluate(async () => {
    const source = (document.querySelector('.digital-pc__image') as HTMLImageElement).currentSrc;
    const timings: number[] = [];
    for (let index = 0; index < 5; index++) {
      const image = new Image();
      image.src = source;
      const started = performance.now();
      await image.decode();
      timings.push(Number((performance.now() - started).toFixed(2)));
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    const entry = performance.getEntriesByName(source)[0] as PerformanceResourceTiming | undefined;
    return {
      timingsMs: timings,
      transferSize: entry?.transferSize ?? null,
      decodedBodySize: entry?.decodedBodySize ?? null,
      encodedBodySize: entry?.encodedBodySize ?? null,
    };
  });
  await writeFile(path.join(outputDir, 'image-decode.json'), JSON.stringify(decode, null, 2));
  expect(decode.timingsMs.length).toBe(5);
});
