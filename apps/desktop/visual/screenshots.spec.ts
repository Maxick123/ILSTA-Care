import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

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
    await expect(page.getByText('Ядро 0.0.6')).toBeVisible();
    await expect(page.locator('.page')).toBeVisible();
    await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'dark');
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    await page.screenshot({ path: path.join(screenshotDir, `${name}.png`), animations: 'disabled' });
  }

  await page.goto('/#/dashboard/computer');
  await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).hover();
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(screenshotDir, 'component-hover.png'), animations: 'disabled' });
  await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).click();
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(screenshotDir, 'component-inspector.png'), animations: 'disabled' });
});

test('fits small desktop viewport and supports theme and keyboard focus', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 720 });
  await page.goto('/#/dashboard');
  await expect(page.getByText('Ядро 0.0.6')).toBeVisible();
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
  await expect(page.getByAltText(/Иллюстрация настольного ПК/)).toHaveCount(0);
  await page.screenshot({ path: path.join(screenshotDir, 'lite-digital-pc.png'), animations: 'disabled' });
});

test('keeps dashboard within standard desktop webview sizes', async ({ page }) => {
  for (const [width, height] of [[1440, 870], [1920, 1080], [2560, 1440]]) {
    await page.setViewportSize({ width, height });
    await page.goto('/#/dashboard');
    await expect(page.getByText('Ядро 0.0.6')).toBeVisible();
    const size = await page.locator('.content-scroll').evaluate((element) => ({ scroll: element.scrollHeight, client: element.clientHeight }));
    expect(size.scroll).toBeLessThanOrEqual(size.client + 2);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  }
});
