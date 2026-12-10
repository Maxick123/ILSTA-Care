import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const output = path.resolve(process.cwd(), '../../docs/design/screenshots/0.0.7-browser');

test('captures all primary destinations with honest unavailable states', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  await mkdir(output, { recursive: true });
  const routes = [
    ['dashboard', 'home'], ['dashboard/computer', 'digital-pc'],
    ['diagnostics', 'diagnostics'], ['repair', 'performance'],
    ['apps/drivers', 'drivers'], ['network', 'network'],
    ['assistant', 'assistant'], ['recovery', 'recovery'],
    ['recovery/cloud', 'cloud'], ['settings/performance', 'settings'],
  ] as const;
  for (const [route, name] of routes) {
    await page.goto(`/#/${route}`);
    await expect(page.locator('.page')).toBeVisible();
    const scroll = await page.locator('.content-scroll').evaluate((element) => ({ width: element.clientWidth, scrollWidth: element.scrollWidth }));
    expect(scroll.scrollWidth, route).toBeLessThanOrEqual(scroll.width + 2);
    await page.screenshot({ path: path.join(output, `balanced-dark-${name}.png`), animations: 'disabled' });
  }
  await page.goto('/#/dashboard/computer');
  await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).focus();
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(output, 'digital-pc-keyboard.png'), animations: 'disabled' });
});

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`captures ${profile} materials and narrow layout`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await mkdir(output, { recursive: true });
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    await page.screenshot({ path: path.join(output, `${profile}-dark-home.png`), animations: 'disabled' });
    await page.setViewportSize({ width: 900, height: 640 });
    await page.goto('/#/dashboard');
    const scroll = await page.locator('.content-scroll').evaluate((element) => ({ width: element.clientWidth, scrollWidth: element.scrollWidth }));
    expect(scroll.scrollWidth).toBeLessThanOrEqual(scroll.width + 2);
    await page.screenshot({ path: path.join(output, `${profile}-narrow-home.png`), animations: 'disabled' });
    if (profile === 'balanced') {
      await page.goto('/#/settings/appearance');
      await page.getByRole('button', { name: 'Светлая' }).click();
      await page.goto('/#/dashboard');
      await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'light');
      await page.screenshot({ path: path.join(output, 'balanced-light-home.png'), animations: 'disabled' });
    }
  });
}
