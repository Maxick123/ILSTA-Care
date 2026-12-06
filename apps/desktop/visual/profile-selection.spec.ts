import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';

test('switches the active profile and restores its persisted selection', async ({ page }) => {
  await installIpcFixture(page);
  await page.goto('/#/settings/performance');
  const performance = page.locator('.profile-option').nth(3);
  await expect(performance).toBeEnabled();
  await performance.click();
  await expect(performance).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.settings-panel .page-subtitle')).toContainText('Performance');
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await page.reload();
  await expect(performance).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await page.locator('.profile-option').nth(1).click();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'lite');
  await expect(page.locator('.app-shell')).toHaveAttribute('data-motion', 'reduced');
});
