import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const output = path.resolve(process.cwd(), '../../docs/design/screenshots/digital-pc-profiles');

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`${profile}: independent parts, motion and honest values`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await mkdir(output, { recursive: true });
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
    if (profile === 'lite') {
      await expect(page.locator('.digital-pc__image')).toHaveCount(0);
      expect(await page.locator('.pc-fan__rotor').first().evaluate((node) => getComputedStyle(node).animationName)).toBe('pc-fan-spin');
    } else {
      await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
      await expect(page.locator('.digital-pc__image')).toBeVisible();
      expect(await page.locator('.digital-pc__image').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth === 1312)).toBe(true);
    }
    await expect(page.getByRole('button', { name: 'Посмотреть: Материнская плата' })).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'Посмотреть: Вентиляторы' })).toHaveCount(1);
    await page.screenshot({ path: path.join(output, `${profile}-home.png`), animations: 'disabled' });
    await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).hover();
    const card = page.getByRole('region', { name: 'Сведения: Видеокарта' });
    await expect(card).toContainText('Температура');
    await expect(card).toContainText('Видеопамять');
    await expect(card).toContainText('Нет данных');
    await page.screenshot({ path: path.join(output, `${profile}-hover.png`), animations: 'disabled' });
    await page.getByRole('button', { name: 'Посмотреть: Материнская плата' }).focus();
    await expect(page.getByRole('region', { name: 'Сведения: Материнская плата' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('region', { name: 'Сведения: Материнская плата' })).toHaveCount(0);
  });
}

test('system reduced motion disables image tilt', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
  expect(await page.locator('.digital-pc__image-stage').evaluate((node) => getComputedStyle(node).transform)).toBe('none');
});

test('all component regions expose their own facts on hover', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  for (const label of ['Материнская плата', 'Процессор', 'Охлаждение', 'Вентиляторы', 'Оперативная память', 'Видеокарта', 'Накопители', 'Блок питания']) {
    const marker = await page.getByRole('button', { name: `Посмотреть: ${label}` }).locator('span').boundingBox();
    if (!marker) throw new Error(`Marker not visible: ${label}`);
    await page.mouse.move(marker.x + marker.width / 2, marker.y + marker.height / 2);
    await expect(page.getByRole('region', { name: `Сведения: ${label}` })).toBeVisible();
  }
});

test('image remains legible in light theme and a small window', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 480 });
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/dashboard');
  await page.locator('.app-shell').evaluate((node) => { node.setAttribute('data-theme', 'light'); });
  const image = page.locator('.digital-pc__image');
  await expect(image).toBeVisible();
  expect(await image.evaluate((node: HTMLImageElement) => node.complete && node.naturalWidth === 1312)).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
  expect(await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).evaluate((node) => getComputedStyle(node).backgroundColor)).toBe('rgba(0, 0, 0, 0)');
});

test('visual profile switches immediately and survives reload', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/settings/performance');
  await page.getByRole('button', { name: /Performance.*Более детальная графика/ }).click();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
  await page.reload();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  await page.goto('/#/settings/performance');
  await page.getByRole('button', { name: /Lite.*Меньше эффектов/ }).click();
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'lite');
  await expect(page.locator('.digital-pc__image')).toHaveCount(0);
});
