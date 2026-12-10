import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const output = path.resolve(process.cwd(), '../../docs/design/screenshots/0.0.7-recovery-network');

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  for (const route of ['network', 'recovery'] as const) {
    test(`${profile} ${route}: composition and honest empty state`, async ({ page }) => {
      await installIpcFixture(page, profile);
      await page.goto(`/#/${route}`);
      await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
      await expect(page.locator(`.${route}-page h1`)).toBeVisible();
      await expect(page.locator(`.${route}-page`)).toContainText(route === 'network' ? 'Сеть не проверялась' : 'Нет данных');
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
      expect(overflow).toBe(false);
      if (route === 'recovery') {
        const object = await page.locator('.recovery-object').boundingBox();
        const cards = await page.locator('.recovery-bottom').boundingBox();
        if (!object || !cards) throw new Error('Recovery layout is incomplete');
        expect(cards.y - (object.y + object.height)).toBeGreaterThanOrEqual(16);
      } else {
        const sphere = await page.locator('.network-orb__sphere').boundingBox();
        const content = await page.locator('.content-inner').boundingBox();
        if (!sphere || !content) throw new Error('Internet scene is incomplete');
        // The orbit is at most 136% of the sphere's diameter at any rotation.
        expect(sphere.x + sphere.width * .5 - sphere.width * .68).toBeGreaterThanOrEqual(content.x + 8);
        expect(sphere.x + sphere.width * .5 + sphere.width * .68).toBeLessThanOrEqual(content.x + content.width - 8);
      }
      await mkdir(output, { recursive: true });
      await page.screenshot({ path: path.join(output, `${profile}-${route}-1440.png`), animations: 'disabled' });
    });
  }
}

for (const size of [{ width: 1024, height: 768 }, { width: 720, height: 480 }, { width: 640, height: 360 }]) {
  for (const route of ['network', 'recovery'] as const) {
    test(`${route} fits ${size.width}×${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      await installIpcFixture(page, 'balanced');
      await page.goto(`/#/${route}`);
      await expect(page.locator(`.${route}-page h1`)).toBeVisible();
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
      expect(overflow).toBe(false);
      if (route === 'network') {
        const sphere = await page.locator('.network-orb__sphere').boundingBox();
        const content = await page.locator('.content-inner').boundingBox();
        if (!sphere || !content) throw new Error('Internet scene is incomplete');
        expect(sphere.x + sphere.width * .5 - sphere.width * .68).toBeGreaterThanOrEqual(content.x + 8);
        expect(sphere.x + sphere.width * .5 + sphere.width * .68).toBeLessThanOrEqual(content.x + content.width - 8);
      }
      await mkdir(output, { recursive: true });
      await page.screenshot({ path: path.join(output, `balanced-${route}-${size.width}x${size.height}.png`), fullPage: true, animations: 'disabled' });
      if (route === 'network' && size.width === 720) {
        await page.locator('.network-orb').scrollIntoViewIfNeeded();
        await page.screenshot({ path: path.join(output, 'balanced-network-720x480-scene.png'), animations: 'disabled' });
      }
    });
  }
}

test('internet scene stays contained in light theme with expanded navigation', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/network');
  await page.locator('.app-shell').evaluate((node) => node.setAttribute('data-theme', 'light'));
  await page.locator('.sidebar__expand').click();
  const sphere = await page.locator('.network-orb__sphere').boundingBox();
  const content = await page.locator('.content-inner').boundingBox();
  if (!sphere || !content) throw new Error('Internet scene is incomplete');
  expect(sphere.x + sphere.width * .5 - sphere.width * .68).toBeGreaterThanOrEqual(content.x + 8);
  expect(sphere.x + sphere.width * .5 + sphere.width * .68).toBeLessThanOrEqual(content.x + content.width - 8);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBeLessThanOrEqual(1);
  await page.screenshot({ path: path.join(output, 'performance-network-light-expanded-1024.png'), animations: 'disabled' });
});
