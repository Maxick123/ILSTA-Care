import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const output = path.resolve(process.cwd(), '../../docs/design/videos/digital-pc-profiles');

test.use({ video: 'on', viewport: { width: 1440, height: 900 } });

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`${profile}: recorded interactive dashboard`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
    if (profile !== 'lite') await expect(page.locator('.digital-pc__image')).toBeVisible();
    await page.waitForTimeout(1500);
    if (profile === 'lite') await page.getByRole('button', { name: 'Посмотреть: Вентиляторы' }).hover();
    else {
      const bounds = await page.locator('.digital-pc__image-stage').boundingBox();
      if (!bounds) throw new Error('Image stage has no bounds');
      await page.mouse.move(bounds.x + bounds.width * .55, bounds.y + bounds.height * .5);
      await page.mouse.move(bounds.x + bounds.width * .7, bounds.y + bounds.height * .53, { steps: 18 });
      await page.getByRole('button', { name: 'Посмотреть: Вентиляторы' }).focus();
    }
    await expect(page.getByRole('region', { name: 'Сведения: Вентиляторы' })).toBeVisible();
    await page.waitForTimeout(900);
    if (profile === 'lite') await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).hover();
    else await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).focus();
    await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toContainText('Нет данных');
    await page.waitForTimeout(900);
    const video = page.video();
    await page.close();
    if (!video) throw new Error('Browser video was not recorded');
    await mkdir(output, { recursive: true });
    await video.saveAs(path.join(output, `${profile}-dashboard.webm`));
  });
}
