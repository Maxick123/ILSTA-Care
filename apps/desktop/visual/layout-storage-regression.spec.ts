import { expect, test } from '@playwright/test';
import { installIpcFixture } from './ipcFixture';

test('shared layout scales without horizontal overflow or visible scrollbars', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  for (const width of [1440, 720, 480]) {
    await page.setViewportSize({ width, height: width === 1440 ? 900 : 480 });
    for (const route of ['dashboard', 'dashboard/computer', 'diagnostics', 'repair', 'apps', 'network', 'assistant', 'recovery', 'settings/about']) {
      await page.goto(`/#/${route}`);
      const state = await page.evaluate(() => {
        const scroll = document.querySelector<HTMLElement>('.content-scroll')!;
        const content = document.querySelector<HTMLElement>('.content-inner')!;
        const bounds = content.getBoundingClientRect();
        const graphics = Array.from(document.querySelectorAll<HTMLElement>('.digital-pc__image-stage, .diagnostic-orb__ring, .performance-gauge__ring, .network-orb__sphere, .recovery-object, .assistant-mark'));
        return {
          rootOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
          contentOverflow: scroll.scrollWidth - scroll.clientWidth,
          offenders: Array.from(document.querySelectorAll<HTMLElement>('.content-inner *')).filter((node) => {
            const rect = node.getBoundingClientRect();
            return rect.width > 0 && rect.right > scroll.getBoundingClientRect().right + 2;
          }).slice(0, 8).map((node) => `${node.tagName}.${String(node.className).slice(0, 65)}`),
          scrollbar: getComputedStyle(scroll).scrollbarWidth,
          graphicsOutside: graphics.some((node) => {
            const rect = node.getBoundingClientRect();
            return rect.width && (rect.left < bounds.left - 2 || rect.right > bounds.right + 2);
          }),
        };
      });
      expect(state.rootOverflow, `${route} / ${width}`).toBeLessThanOrEqual(1);
      expect(state.contentOverflow, `${route} / ${width}: ${state.offenders.join(', ')}`).toBeLessThanOrEqual(2);
      expect(state.scrollbar).toBe('none');
      expect(state.graphicsOutside, `${route} / ${width}`).toBe(false);
    }
  }
  await page.setViewportSize({ width: 720, height: 480 });
  await page.goto('/#/settings/about');
  await page.mouse.move(450, 340);
  await page.mouse.wheel(0, 500);
  await expect.poll(() => page.locator('.content-scroll').evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
});

test('subsection arrows keep the last route reachable in a compact window', async ({ page }) => {
  await installIpcFixture(page);
  await page.setViewportSize({ width: 640, height: 480 });
  await page.goto('/#/recovery');
  const nav = page.getByRole('navigation', { name: 'Подразделы: Восстановление и облако' });
  const next = page.getByRole('button', { name: 'Следующие подразделы' });
  await expect(next).toBeEnabled();
  const before = await nav.evaluate((node) => node.scrollLeft);
  await next.click();
  expect(await nav.evaluate((node) => node.scrollLeft)).toBeGreaterThan(before);
  await nav.getByRole('button', { name: 'Управление хранилищем' }).click();
  await expect(nav.getByRole('button', { name: 'Управление хранилищем' })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('button', { name: 'Предыдущие подразделы' })).toBeEnabled();
});

test('preferences recover after a transient local-store failure', async ({ page }) => {
  await installIpcFixture(page, 'balanced', 1);
  await page.goto('/#/settings/appearance');
  await expect(page.locator('.runtime-banner')).toContainText('Другое окно ILSTA Care использует хранилище');
  await page.getByRole('button', { name: 'Повторить' }).click();
  await expect(page.getByText('Другое окно ILSTA Care использует хранилище')).toHaveCount(0);
  await page.getByRole('button', { name: 'Светлая' }).click();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-theme', 'light');
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('ilsta.test.preferences') || '{}').theme)).toBe('light');
});
