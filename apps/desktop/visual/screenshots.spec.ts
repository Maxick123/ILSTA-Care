import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { applicationVersion, installIpcFixture } from './ipcFixture';

const screenshotDir = path.resolve(process.cwd(), '../../docs/design/screenshots/0.0.6');

test.beforeEach(async ({ page }) => { await installIpcFixture(page); });

test('renders major pages and saves browser visual evidence', async ({ page }) => {
  await mkdir(screenshotDir, { recursive: true });
  const routes = [
    ['dashboard', 'dashboard'], ['dashboard/computer', 'digital-pc'],
    ['diagnostics', 'diagnostics'], ['diagnostics/results', 'diagnostic-results'],
    ['repair', 'performance'], ['repair/system', 'repair'],
    ['apps', 'applications'], ['apps/drivers', 'drivers'],
    ['network', 'network'], ['network/gaming', 'gaming'],
    ['assistant', 'assistant'], ['recovery', 'recovery'],
    ['recovery/cloud', 'cloud'], ['repair/history', 'history'],
    ['settings/security', 'security'], ['settings', 'settings'],
  ] as const;

  for (const [route, name] of routes) {
    await page.goto(`/#/${route}`);
    await expect(page.locator('.app-topbar__version')).toHaveText(`Версия приложения ${applicationVersion} · ядро ${applicationVersion}`);
    await expect(page.locator('.page')).toBeVisible();
    await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'dark');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await page.screenshot({ path: path.join(screenshotDir, `${name}.png`), animations: 'disabled' });
  }

  await page.goto('/#/dashboard/computer');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect.poll(() => page.locator('.digital-pc__image').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth === 1312)).toBe(true);
  const stage = await page.locator('.digital-pc__image-stage').boundingBox();
  if (!stage) throw new Error('Digital PC image is unavailable');
  await page.mouse.move(stage.x + stage.width * 450 / 1312, stage.y + stage.height * 700 / 1199);
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(screenshotDir, 'component-hover.png'), animations: 'disabled' });
  await page.mouse.click(stage.x + stage.width * 450 / 1312, stage.y + stage.height * 700 / 1199);
  await expect(page.getByRole('button', { name: 'Посмотреть: Видеокарта' })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(screenshotDir, 'component-inspector.png'), animations: 'disabled' });
});

test('fits small desktop viewport and supports theme and keyboard focus', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto('/#/dashboard');
  await expect(page.locator('.app-topbar__version')).toHaveText(`Версия приложения ${applicationVersion} · ядро ${applicationVersion}`);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement?.tagName)).toBe('BUTTON');
  await page.goto('/#/settings/appearance');
  await page.getByRole('button', { name: 'Светлая' }).click();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'light');
  await page.screenshot({ path: path.join(screenshotDir, 'light-theme.png'), animations: 'disabled' });
});

test('renders 2D schematic in Lite without loading the PC image', async ({ page }) => {
  await installIpcFixture(page, 'lite');
  await page.goto('/#/dashboard/computer');
  await expect(page.getByLabel('Схема типового ПК')).toBeVisible();
  await expect(page.locator('.digital-pc img')).toHaveCount(0);
  await expect(page.locator('.digital-pc .pc-part[role="button"]')).toHaveCount(8);
  await page.screenshot({ path: path.join(screenshotDir, 'lite-digital-pc.png'), animations: 'disabled' });
});

test('keeps dashboard within standard desktop webview sizes', async ({ page }) => {
  for (const [width, height] of [[1440, 870], [1920, 1080], [2560, 1440]]) {
    await page.setViewportSize({ width, height });
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-topbar__version')).toHaveText(`Версия приложения ${applicationVersion} · ядро ${applicationVersion}`);
    // UX-021 allows vertical flow; every summary action must remain reachable.
    const cards = page.locator('.summary-strip button');
    await expect(cards).toHaveCount(4);
    for (const card of await cards.all()) {
      await card.scrollIntoViewIfNeeded();
      await expect(card).toBeInViewport();
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  }
});
