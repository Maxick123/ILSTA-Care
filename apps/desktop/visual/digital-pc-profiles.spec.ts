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
    await expect(page.getByRole('button', { name: 'Посмотреть: Материнская плата' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Посмотреть: Вентиляторы' })).toBeVisible();
    expect(await page.locator('.pc-fan__rotor').first().evaluate((node) => getComputedStyle(node).animationName)).toBe('pc-fan-spin');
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

test('system reduced motion stops decorative fan and light animations', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
  expect(await page.locator('.pc-fan__rotor').first().evaluate((node) => getComputedStyle(node).animationName)).toBe('none');
  expect(await page.locator('.pc-illumination').evaluate((node) => getComputedStyle(node).animationName)).toBe('none');
});

test('all component regions expose their own facts on hover', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/dashboard');
  for (const label of ['Материнская плата', 'Процессор', 'Охлаждение', 'Вентиляторы', 'Оперативная память', 'Видеокарта', 'Накопители', 'Блок питания']) {
    await page.getByRole('button', { name: `Посмотреть: ${label}` }).hover(label === 'Материнская плата' ? { position: { x: 20, y: 20 } } : undefined);
    await expect(page.getByRole('region', { name: `Сведения: ${label}` })).toBeVisible();
  }
});
