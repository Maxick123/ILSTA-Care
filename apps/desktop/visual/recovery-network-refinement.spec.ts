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
      }
      await mkdir(output, { recursive: true });
      await page.screenshot({ path: path.join(output, `${profile}-${route}-1440.png`), animations: 'disabled' });
    });
  }
}

for (const size of [{ width: 1024, height: 768 }, { width: 720, height: 480 }]) {
  for (const route of ['network', 'recovery'] as const) {
    test(`${route} fits ${size.width}×${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      await installIpcFixture(page, 'balanced');
      await page.goto(`/#/${route}`);
      await expect(page.locator(`.${route}-page h1`)).toBeVisible();
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
      expect(overflow).toBe(false);
      await mkdir(output, { recursive: true });
      await page.screenshot({ path: path.join(output, `balanced-${route}-${size.width}x${size.height}.png`), fullPage: true, animations: 'disabled' });
    });
  }
}
