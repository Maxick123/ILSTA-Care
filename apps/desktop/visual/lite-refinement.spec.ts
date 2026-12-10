import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const screenshots = path.resolve(process.cwd(), '../../docs/design/screenshots/0.0.6/lite-refinement');

test('vector components provide pointer and keyboard details without invented telemetry', async ({ page }) => {
  await installIpcFixture(page, 'lite');
  await page.goto('/#/dashboard');
  await expect(page.getByRole('group', { name: 'Схема типового ПК' })).toBeVisible();
  await expect(page.locator('.pc-part[role="button"]')).toHaveCount(8);
  await expect(page.locator('.hardware-hotspot, .digital-pc__schematic, .digital-pc img')).toHaveCount(0);

  const gpu = page.getByRole('button', { name: 'Посмотреть: Видеокарта' });
  await gpu.hover();
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toContainText('Данные не получены');
  await gpu.click();
  await expect(gpu).toHaveAttribute('aria-pressed', 'true');
  await mkdir(screenshots, { recursive: true });
  await page.screenshot({ path: path.join(screenshots, 'dark-gpu-details.png'), animations: 'disabled' });
  await page.getByRole('button', { name: 'Закрыть сведения' }).click();
  await expect(gpu).toHaveAttribute('aria-pressed', 'false');

  const cpu = page.getByRole('button', { name: 'Посмотреть: Процессор' });
  await cpu.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('region', { name: 'Сведения: Процессор' })).toContainText('по данным ОС: 2');
  await page.keyboard.press('Escape');
  await expect(cpu).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('region', { name: 'Сведения: Процессор' })).toHaveCount(0);
  await expect(page.getByText('92%')).toHaveCount(0);
  await expect(page.getByText('Схематичная модель · состав устройства пока не определён')).toBeVisible();
  const visible = await page.evaluate(() => ({ animations: document.getAnimations().filter((animation) => animation.playState === 'running').length, images: document.images.length }));
  expect(visible.images).toBe(0);
  expect(visible.animations).toBeLessThanOrEqual(7);
  await page.goto('/#/diagnostics');
  expect(await page.evaluate(() => document.getAnimations().filter((animation) => animation.playState === 'running').length)).toBe(0);
});

test('Lite layout remains legible in both themes and simulated Windows scales', async ({ browser }) => {
  await mkdir(screenshots, { recursive: true });
  const cases = [
    { name: 'dark-1440', width: 1440, height: 900, scale: 1, light: false },
    { name: 'dark-1440x1080', width: 1440, height: 1080, scale: 1, light: false },
    { name: 'light-1440', width: 1440, height: 900, scale: 1, light: true },
    { name: 'dark-125', width: 1536, height: 864, scale: 1.25, light: false },
    { name: 'dark-150', width: 1280, height: 720, scale: 1.5, light: false },
    { name: 'dark-200', width: 960, height: 540, scale: 2, light: false },
    { name: 'dark-720x480', width: 720, height: 480, scale: 1, light: false },
  ];
  for (const item of cases) {
    const context = await browser.newContext({ viewport: { width: item.width, height: item.height }, deviceScaleFactor: item.scale });
    try {
      const page = await context.newPage();
      await installIpcFixture(page, 'lite');
      await page.goto('/#/dashboard');
      await expect(page.getByRole('group', { name: 'Схема типового ПК' })).toBeVisible();
      if (item.light) {
        await page.getByRole('button', { name: 'Настройки' }).click();
        await page.getByRole('button', { name: 'Внешний вид' }).click();
        await page.getByRole('button', { name: 'Светлая' }).click();
        await page.locator('.sidebar__nav').getByRole('button', { name: 'Главная', exact: true }).click();
      }
      const geometry = await page.evaluate(() => {
        const copy = document.querySelector('.dashboard-copy')?.getBoundingClientRect();
        const vector = document.querySelector('.digital-pc__vector')?.getBoundingClientRect();
        return {
          overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
          overlap: !!copy && !!vector && copy.left < vector.right && copy.right > vector.left && copy.top < vector.bottom && copy.bottom > vector.top,
        };
      });
      expect(geometry.overflow, item.name).toBeLessThanOrEqual(1);
      expect(geometry.overlap, item.name).toBe(false);
      await page.screenshot({ path: path.join(screenshots, `${item.name}.png`), animations: 'disabled' });
      if (item.name === 'dark-720x480') {
        await page.locator('.digital-pc__vector').scrollIntoViewIfNeeded();
        await page.screenshot({ path: path.join(screenshots, 'dark-720x480-vector.png'), animations: 'disabled' });
      }
    } finally { await context.close(); }
  }
});
