import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './qaFixture';

const outputDir = path.resolve(process.cwd(), '../../reports/local/qa');

const routes = ['dashboard', 'dashboard/computer', 'diagnostics', 'repair', 'apps', 'network', 'assistant', 'recovery', 'settings'];

test('frontend works with every outbound host blocked', async ({ page }) => {
  test.setTimeout(120_000);
  await mkdir(outputDir, { recursive: true });
  const attempted: string[] = [];
  await page.route('**/*', async (route) => {
    const url = route.request().url();
    if (url.startsWith('http://127.0.0.1:5173') || url.startsWith('data:') || url.startsWith('blob:')) {
      await route.continue();
      return;
    }
    attempted.push(url);
    await route.abort('internetdisconnected');
  });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await page.waitForSelector('.app-shell');
  const rendered: unknown[] = [];
  for (const route of routes) {
    await page.evaluate((next) => { window.location.hash = `#/${next}`; }, route);
    await page.waitForTimeout(120);
    rendered.push({
      route,
      heading: await page.evaluate(() => document.querySelector('h1')?.textContent ?? null),
      alertVisible: await page.evaluate(() => Boolean(document.querySelector('[role="alert"]'))),
    });
  }
  const imagesLoaded = await page.evaluate(() => Array.from(document.images).map((image) => ({
    complete: image.complete,
    naturalWidth: image.naturalWidth,
  })));
  await writeFile(path.join(outputDir, 'offline-browser.json'), JSON.stringify({ attempted, rendered, imagesLoaded }, null, 2));
  expect(attempted).toEqual([]);
  expect(rendered.every((entry) => (entry as { heading: string | null }).heading)).toBe(true);
});
