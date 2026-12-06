import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';
import { sections } from '../src/navigation';

const routes = sections.flatMap((section) => section.routes.map((route) => route.id));

const sizes = [
  ...([ { width: 1024, height: 768 }, { width: 1280, height: 720 },
    { width: 1366, height: 768 }, { width: 1440, height: 900 },
    { width: 1920, height: 1080 }, { width: 2560, height: 1440 },
    { width: 3840, height: 2160 } ]).flatMap(({ width, height }) =>
    [1, 1.25, 1.5, 1.75, 2].map((scale) => ({ width: Math.round(width / scale), height: Math.round(height / scale), scale })) ),
  { width: 640, height: 360, scale: 2 }, // 1280 × 720 screen at 200% Windows scale.
];

test('all sections fit their workspace as DPI and the sidebar change', async ({ browser }) => {
  test.setTimeout(900_000);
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
          const paired = [
            ['.recovery-object', '.recovery-bottom'],
            ['.diagnostic-orb', '.choice-grid'],
            ['.performance-gauge', '.feature-grid'],
            ['.computer-page .digital-pc__vector', '.computer-page .segmented-bar'],
          ];
          const overlaps = paired.filter(([first, second]) => {
            const a = document.querySelector(first)?.getBoundingClientRect();
            const b = document.querySelector(second)?.getBoundingClientRect();
            return a && b && a.bottom > b.top + 2 && a.top < b.bottom - 2 && a.left < b.right - 2 && a.right > b.left + 2;
          }).map(([first, second]) => `${first} / ${second}`);
          return {
            pageOverflow: document.documentElement.scrollWidth - viewport,
            fixedLine: getComputedStyle(document.querySelector('.app-shell')!, '::after').content,
            scrollReachable: (() => {
              const scroller = document.querySelector<HTMLElement>('.content-scroll')!;
              scroller.scrollTop = scroller.scrollHeight;
              const reached = scroller.scrollHeight <= scroller.clientHeight + 1 || scroller.scrollTop >= scroller.scrollHeight - scroller.clientHeight - 2;
              scroller.scrollTop = 0;
              return reached;
            })(),
            topbarOverflow: topbar.right > viewport + 2 || title.right > actions.left + 2,
            clipped,
            texts,
            overlaps,
          };
        });
        expect(measure.pageOverflow, `${route} at ${width}px/${scale}x`).toBeLessThanOrEqual(1);
        expect(measure.fixedLine, `fixed line: ${route} at ${width}px/${scale}x`).toBe('none');
        expect(measure.scrollReachable, `scroll: ${route} at ${width}px/${scale}x`).toBe(true);
        expect(measure.topbarOverflow, `topbar: ${route} at ${width}px/${scale}x`).toBe(false);
        expect(measure.clipped, `cards: ${route} at ${width}px/${scale}x`).toEqual([]);
        expect(measure.texts, `text: ${route} at ${width}px/${scale}x`).toEqual([]);
        expect(measure.overlaps, `overlaps: ${route} at ${width}px/${scale}x`).toEqual([]);
      }
      await page.goto('/#/apps/drivers');
      await page.locator('.sidebar__expand').click();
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

test('theme, runtime profile and live resize keep the same scroll region', async ({ browser }) => {
  test.setTimeout(180_000);
  for (const profile of ['lite', 'balanced', 'performance'] as const) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    try {
      const page = await context.newPage();
      await installIpcFixture(page, profile);
      for (const route of ['dashboard', 'diagnostics', 'repair', 'apps/drivers', 'recovery', 'dashboard/computer']) {
        await page.goto(`/#/${route}`);
        for (const width of [1440, 900, 720]) {
          await page.setViewportSize({ width, height: width === 720 ? 480 : 900 });
          await expect(page.locator('.content-scroll')).toHaveCSS('overflow-y', 'auto');
          const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
          expect(overflow, `${profile}/${route}/${width}`).toBeLessThanOrEqual(1);
        }
      }
      await page.goto('/#/settings/appearance');
      await page.locator('.setting-actions button').nth(1).click();
      await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'light');
      await page.goto('/#/recovery');
      await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'light');
      await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    } finally { await context.close(); }
  }
});
