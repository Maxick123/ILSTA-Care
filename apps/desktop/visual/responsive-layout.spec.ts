import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';

const routes = [
  'dashboard', 'diagnostics', 'diagnostics/quick', 'diagnostics/results',
  'repair', 'repair/startup', 'apps', 'apps/drivers', 'network',
  'assistant', 'recovery', 'recovery/cloud', 'settings',
  'settings/appearance', 'settings/privacy', 'settings/history', 'settings/feedback',
];

const sizes = [
  { width: 1440, height: 900, scale: 1 },
  { width: 1152, height: 720, scale: 1.25 },
  { width: 960, height: 600, scale: 1.5 },
  { width: 800, height: 515, scale: 1.75 },
  { width: 720, height: 450, scale: 2 },
  { width: 640, height: 360, scale: 2 }, // 1280 × 720 screen at 200% Windows scale.
];

test('all sections fit their workspace as DPI and the sidebar change', async ({ browser }) => {
  test.setTimeout(240_000);
  for (const { width, height, scale } of sizes) {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: scale });
    try {
      const page = await context.newPage();
      await installIpcFixture(page, 'lite');
      for (const route of routes) {
        await page.goto(`/#/${route}`);
        await expect(page.locator('.app-topbar__section')).toBeVisible();
        const measure = await page.evaluate(() => {
          const viewport = document.documentElement.clientWidth;
          const topbar = document.querySelector('.app-topbar')!.getBoundingClientRect();
          const title = document.querySelector('.app-topbar__section')!.getBoundingClientRect();
          const actions = document.querySelector('.app-topbar__right')!.getBoundingClientRect();
          const content = document.querySelector('.content-inner')!.getBoundingClientRect();
          const selectors = '.page-header, .summary-strip__item, .feature-row, .choice-grid button, .apps-panel, .settings-panel, .infra-preview, .infra-form, .performance-panel, .recovery-bottom .surface';
          const clipped = Array.from(document.querySelectorAll<HTMLElement>(selectors))
            .filter((element) => {
              const rect = element.getBoundingClientRect();
              return rect.width > 0 && (rect.left < content.left - 2 || rect.right > content.right + 2 || element.scrollWidth > element.clientWidth + 2);
            })
            .map((element) => ({ className: element.className, width: element.clientWidth, scroll: element.scrollWidth }));
          const texts = Array.from(document.querySelectorAll<HTMLElement>('.page :is(h1, h2, h3, strong, small), .app-topbar__section'))
            .filter((element) => element.clientWidth > 0 && element.scrollWidth > element.clientWidth + 2)
            .map((element) => element.textContent?.slice(0, 60));
          return {
            pageOverflow: document.documentElement.scrollWidth - viewport,
            topbarOverflow: topbar.right > viewport + 2 || title.right > actions.left + 2,
            clipped,
            texts,
          };
        });
        expect(measure.pageOverflow, `${route} at ${width}px/${scale}x`).toBeLessThanOrEqual(1);
        expect(measure.topbarOverflow, `topbar: ${route} at ${width}px/${scale}x`).toBe(false);
        expect(measure.clipped, `cards: ${route} at ${width}px/${scale}x`).toEqual([]);
        expect(measure.texts, `text: ${route} at ${width}px/${scale}x`).toEqual([]);
      }
      await page.goto('/#/apps/drivers');
      await page.getByRole('button', { name: 'Развернуть навигацию' }).click();
      await expect(page.locator('.sidebar--expanded')).toBeVisible();
      const expanded = await page.evaluate(() => {
        const content = document.querySelector('.content-inner')!.getBoundingClientRect();
        const panel = document.querySelector('.apps-panel')!.getBoundingClientRect();
        const title = document.querySelector('.app-topbar__section')!.getBoundingClientRect();
        const actions = document.querySelector('.app-topbar__right')!.getBoundingClientRect();
        return {
          overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
          panelOutside: panel.left < content.left - 2 || panel.right > content.right + 2,
          titleOverlap: title.right > actions.left + 2,
        };
      });
      expect(expanded.overflow, `expanded sidebar at ${width}px/${scale}x`).toBeLessThanOrEqual(1);
      expect(expanded.panelOutside, `expanded driver panel at ${width}px/${scale}x`).toBe(false);
      expect(expanded.titleOverlap, `expanded topbar at ${width}px/${scale}x`).toBe(false);
    } finally { await context.close(); }
  }
});
