import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';

const scenes = [
  ['dashboard', '.digital-pc'],
  ['dashboard/computer', '.digital-pc'],
  ['diagnostics', '.diagnostic-orb__ring'],
  ['repair', '.performance-gauge__ring'],
  ['network', '.network-orb__sphere'],
  ['recovery', '.recovery-object'],
  ['assistant', '.assistant-mark'],
] as const;

test('major illustrations scale into their columns across profiles and window sizes', async ({ browser }) => {
  test.setTimeout(180_000);
  for (const profile of ['lite', 'balanced', 'performance'] as const) {
    const wide = new Map<string, number>();
    for (const size of [{ width: 1440, height: 900 }, { width: 1024, height: 768 }, { width: 720, height: 480 }, { width: 640, height: 360 }]) {
      const context = await browser.newContext({ viewport: size });
      try {
        const page = await context.newPage();
        await installIpcFixture(page, profile);
        for (const [route, selector] of scenes) {
          await page.goto(`/#/${route}`);
          const element = route.startsWith('dashboard')
            ? page.locator(profile === 'lite' ? '.digital-pc__vector' : '.digital-pc__image-stage')
            : page.locator(selector);
          await expect(element).toBeVisible();
          const graphic = await element.boundingBox();
          const content = await page.locator('.content-inner').boundingBox();
          if (!graphic || !content) throw new Error(`Missing ${route} artwork`);
          expect(graphic.width, `${profile}/${route}/${size.width} width`).toBeGreaterThan(0);
          expect(graphic.x, `${profile}/${route}/${size.width} left`).toBeGreaterThanOrEqual(content.x - 2);
          expect(graphic.x + graphic.width, `${profile}/${route}/${size.width} right`).toBeLessThanOrEqual(content.x + content.width + 2);
          expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), `${profile}/${route}/${size.width} overflow`).toBeLessThanOrEqual(1);
          if (size.width === 1440) wide.set(route, graphic.width);
          if (size.width <= 720) expect(graphic.width, `${profile}/${route} scales down`).toBeLessThanOrEqual(wide.get(route)! + 1);
        }
      } finally { await context.close(); }
    }
  }
});
