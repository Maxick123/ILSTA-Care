import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './qaFixture';

const outputDir = path.resolve(process.cwd(), '../../reports/local/qa');

const cases = [
  { scale: 1, cssViewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
  { scale: 1.25, cssViewport: { width: 1152, height: 720 }, deviceScaleFactor: 1.25 },
  { scale: 1.5, cssViewport: { width: 960, height: 600 }, deviceScaleFactor: 1.5 },
  { scale: 2, cssViewport: { width: 720, height: 450 }, deviceScaleFactor: 2 },
];

test('layout at 100/125/150/200% display scaling', async ({ browser }) => {
  test.setTimeout(180_000);
  await mkdir(outputDir, { recursive: true });
  const results: unknown[] = [];
  for (const testCase of cases) {
    const context = await browser.newContext({ viewport: testCase.cssViewport, deviceScaleFactor: testCase.deviceScaleFactor, channel: 'msedge' });
    const page = await context.newPage();
    await installIpcFixture(page, 'performance');
    await page.goto(new URL('/#/dashboard', test.info().project.use.baseURL).href);
    await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
    await expect.poll(() => page.locator('.digital-pc__image').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth === 1312)).toBe(true);
    const geometry = await page.evaluate(() => {
      const root = document.documentElement;
      const image = document.querySelector('.digital-pc__image') as HTMLImageElement | null;
      const copy = document.querySelector('.dashboard-copy') as HTMLElement | null;
      const hotspots = Array.from(document.querySelectorAll('.digital-pc__part')).map((node) => {
        const box = node.getBoundingClientRect();
        return { left: Math.round(box.left), top: Math.round(box.top), width: Math.round(box.width), height: Math.round(box.height) };
      });
      const scroller = document.querySelector('.content-scroll') as HTMLElement | null;
      return {
        viewport: { width: root.clientWidth, height: root.clientHeight },
        dpr: window.devicePixelRatio,
        horizontalOverflow: root.scrollWidth - root.clientWidth,
        verticalContentOverflow: scroller ? scroller.scrollHeight - scroller.clientHeight : null,
        imageBox: image ? { width: Math.round(image.getBoundingClientRect().width), height: Math.round(image.getBoundingClientRect().height) } : null,
        copyBox: copy ? { width: Math.round(copy.getBoundingClientRect().width), height: Math.round(copy.getBoundingClientRect().height) } : null,
        hotspots,
        overlapsCopy: copy ? hotspots.filter((box) => {
          const copyBox = copy.getBoundingClientRect();
          return box.left < copyBox.right && box.left + box.width > copyBox.left && box.top < copyBox.bottom && box.top + box.height > copyBox.top;
        }).length : null,
      };
    });
    expect(geometry.horizontalOverflow).toBeLessThanOrEqual(1);
    expect(geometry.hotspots).toHaveLength(8);
    expect(geometry.hotspots.every((box) => box.width > 0 && box.height > 0)).toBe(true);
    expect(geometry.imageBox).not.toBeNull();
    expect(geometry.imageBox!.width / geometry.imageBox!.height).toBeCloseTo(1312 / 1199, 2);
    expect(geometry.imageBox!.width).toBeLessThanOrEqual(geometry.viewport.width);
    expect(geometry.overlapsCopy).toBe(0);
    results.push({ ...testCase, geometry });
    await page.screenshot({ path: path.join(outputDir, `scaling-${Math.round(testCase.scale * 100)}-dashboard.png`) });
    await page.evaluate(() => { window.location.hash = '#/settings'; });
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(outputDir, `scaling-${Math.round(testCase.scale * 100)}-settings.png`) });
    await page.evaluate(() => { window.location.hash = '#/dashboard/computer'; });
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(outputDir, `scaling-${Math.round(testCase.scale * 100)}-computer.png`) });
    await context.close();
  }
  await writeFile(path.join(outputDir, 'scaling.json'), JSON.stringify(results, null, 2));
  expect(results.length).toBe(4);
});
