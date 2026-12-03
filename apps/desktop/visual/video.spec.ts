import { expect, test } from '@playwright/test';
import { copyFile, mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

test.use({ video: { mode: 'on', size: { width: 1440, height: 900 }, fps: 30 } });

test('record the eight desktop directions', async ({ page }) => {
  test.setTimeout(60_000);
  await installIpcFixture(page);
  await page.goto('/#/dashboard');
  await expect(page.getByText('Ядро 0.0.6')).toBeVisible();
  await page.waitForTimeout(900);
  await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).click();
  await page.waitForTimeout(750);
  await page.getByRole('button', { name: 'Закрыть сведения' }).click();

  for (const section of ['Диагностика', 'Ремонт и оптимизация', 'Приложения и драйверы', 'Сеть и игры', 'ИИ-помощник', 'Восстановление и облако']) {
    await page.locator('.sidebar__nav').getByRole('button', { name: section }).click();
    await expect(page.locator('.page')).toBeVisible();
    await page.waitForTimeout(850);
  }
  await page.locator('.sidebar__bottom').getByRole('button', { name: 'Настройки' }).click();
  await page.waitForTimeout(850);
  await page.getByRole('button', { name: 'Внешний вид' }).click();
  await page.getByRole('button', { name: 'Светлая' }).click();
  await page.waitForTimeout(900);

  const video = page.video();
  if (!video) throw new Error('Playwright video capture is unavailable.');
  await page.close();
  const directory = path.resolve(process.cwd(), '../../docs/design/videos/0.0.6');
  await mkdir(directory, { recursive: true });
  await copyFile(await video.path(), path.join(directory, 'walkthrough.webm'));
});
