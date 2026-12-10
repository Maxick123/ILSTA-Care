import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`renders ${profile} capability profile without invented telemetry`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    await expect(page.getByText(`Профиль ${profile[0].toUpperCase()}${profile.slice(1)}`)).toBeVisible();
    await expect(page.getByText('Состояние оборудования ещё не проверено. Начните с диагностики, чтобы получить достоверные данные и рекомендации.')).toBeVisible();
    await expect(page.locator('.digital-pc [role="button"]')).toHaveCount(8);
    await expect(page.locator('.digital-pc canvas')).toHaveCount(0);
    if (profile === 'lite') {
      await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'lite');
      await expect(page.getByRole('group', { name: 'Схема типового ПК' })).toBeVisible();
      await expect(page.locator('.pc-part[role="button"]')).toHaveCount(8);
      await expect(page.locator('.digital-pc img')).toHaveCount(0);
      expect(await page.locator('.app-shell').evaluate((element) => getComputedStyle(element).getPropertyValue('--motion-normal').trim())).toBe('0ms');
    } else {
      await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
      await expect(page.locator('.digital-pc__vector')).toHaveCount(0);
      await expect(page.locator('.digital-pc__parts [role="button"]')).toHaveCount(8);
      const image = page.locator('.digital-pc__image');
      await expect(image).toHaveAttribute('src', '/images/digital-pc-reference.png');
      await expect.poll(() => image.evaluate((node: HTMLImageElement) => node.complete && node.naturalWidth === 1312 && node.naturalHeight === 1199)).toBe(true);
    }
  });
}

test('Lite navigation remains responsive with fourfold browser CPU throttling', async ({ page }) => {
  await installIpcFixture(page, 'lite');
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  await page.goto('/#/dashboard');
  const measurements: { section: string; milliseconds: number }[] = [];
  for (const [section, title] of [
    ['Диагностика', 'Диагностика компьютера'],
    ['Ремонт и оптимизация', 'Производительность'],
    ['Приложения и драйверы', 'Управление приложениями'],
    ['Сеть и игры', 'Подключение к интернету'],
    ['ИИ-помощник', 'ILSTA Ассистент'],
    ['Восстановление и облако', 'Восстановление системы'],
  ]) {
    const started = Date.now();
    await page.locator('.sidebar__nav').getByRole('button', { name: section }).click();
    await expect(page.getByRole('heading', { name: title })).toBeVisible();
    measurements.push({ section, milliseconds: Date.now() - started });
  }
  const output = path.resolve(process.cwd(), '../../reports/local/perf');
  await mkdir(output, { recursive: true });
  await writeFile(path.join(output, 'lite-throttled-navigation.json'), JSON.stringify({ fixture: '2 logical CPUs, 2 GiB reported; host remains Ryzen 5 5600X/16 GiB', browserCpuThrottle: 4, measurements }, null, 2));
  expect(Math.max(...measurements.map((item) => item.milliseconds))).toBeLessThan(3000);
});
