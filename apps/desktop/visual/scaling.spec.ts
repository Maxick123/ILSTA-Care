import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { applicationVersion, installIpcFixture } from './ipcFixture';

const screenshotDir = path.resolve(process.cwd(), '../../docs/design/screenshots/0.0.6/scaling');

test('keeps eight directions reachable at simulated 100–200% scaling', async ({ browser }) => {
  await mkdir(screenshotDir, { recursive: true });
  for (const scale of [1, 1.25, 1.5, 2]) {
    const context = await browser.newContext({ deviceScaleFactor: scale, viewport: { width: Math.round(1920 / scale), height: Math.round(1080 / scale) } });
    try {
      const page = await context.newPage();
      await installIpcFixture(page);
      await page.goto('/#/dashboard');
      await expect(page.locator('.app-topbar__version')).toHaveText(`Версия приложения ${applicationVersion} · ядро ${applicationVersion}`);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      await expect(page.locator('.sidebar__nav button')).toHaveCount(7);
      await page.screenshot({ path: path.join(screenshotDir, `dashboard-${Math.round(scale * 100)}.png`), animations: 'disabled' });
      await page.locator('.sidebar__nav').getByRole('button', { name: 'Диагностика' }).click();
      await expect(page.getByRole('heading', { name: 'Диагностика компьютера' })).toBeVisible();
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    } finally { await context.close(); }
  }
});

test('minimum 720×480 viewport keeps controls keyboard accessible', async ({ page }) => {
  await installIpcFixture(page);
  await page.setViewportSize({ width: 720, height: 480 });
  await page.goto('/#/dashboard');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.locator('.sidebar__nav').getByRole('button', { name: 'ИИ-помощник' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'ILSTA Ассистент' })).toBeVisible();
});

test('semantic text tokens meet baseline contrast on solid surfaces', async ({ page }) => {
  await installIpcFixture(page);
  await page.goto('/#/settings');
  const ratios = await page.evaluate(() => {
    const luminance = (hex: string) => {
      const value = hex.replace('#', '');
      const normalized = value.length === 3 ? [...value].map((part) => part + part).join('') : value;
      const channels = normalized.match(/[\da-f]{2}/gi)?.slice(0, 3).map((part) => parseInt(part, 16) / 255) ?? [];
      const linear = channels.map((value) => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
      return linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722;
    };
    const root = document.querySelector('.app-shell') as HTMLElement;
    const inspect = () => {
      const style = getComputedStyle(root);
      const surface = luminance(style.getPropertyValue('--surface').trim());
      return ['--text-primary', '--text-secondary', '--text-muted'].map((token) => {
        const foreground = luminance(style.getPropertyValue(token).trim());
        return (Math.max(surface, foreground) + 0.05) / (Math.min(surface, foreground) + 0.05);
      });
    };
    const dark = inspect();
    root.setAttribute('data-theme', 'light');
    const light = inspect();
    return { dark, light };
  });
  for (const ratio of [...ratios.dark, ...ratios.light]) expect(ratio).toBeGreaterThanOrEqual(4.5);
});
