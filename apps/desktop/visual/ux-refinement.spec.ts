import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';
import { sections } from '../src/navigation';

const screenshots = path.resolve(process.cwd(), '../../reports/local/ux-refinement');

test('section heading and subsection navigation stay distinct and keyboard accessible', async ({ page }) => {
  await installIpcFixture(page, 'lite');
  await page.goto('/#/dashboard');
  await mkdir(screenshots, { recursive: true });
  await page.screenshot({ path: path.join(screenshots, 'dashboard-1440.png'), animations: 'disabled' });
  const sections = [
    ['Главная', 'Обзор'], ['Диагностика', 'Обзор'], ['Ремонт и оптимизация', 'Производительность'],
    ['Приложения и драйверы', 'Установленные'], ['Сеть и игры', 'Интернет'],
    ['ИИ-помощник', 'Ассистент'], ['Восстановление и облако', 'Восстановление Windows'], ['Настройки', 'Общие'],
  ] as const;
  for (const [section, firstRoute] of sections) {
    await page.getByRole('button', { name: section, exact: true }).click();
    await expect(page.locator('.app-topbar__section')).toHaveText(section);
    const subnav = page.getByRole('navigation', { name: `Подразделы: ${section}` });
    await expect(subnav.getByRole('button', { name: firstRoute, exact: true })).toHaveAttribute('aria-current', 'page');
    await expect(subnav.getByText(section, { exact: true })).toHaveCount(0);
  }
  const appearance = page.getByRole('navigation', { name: 'Подразделы: Настройки' }).getByRole('button', { name: 'Внешний вид' });
  await page.screenshot({ path: path.join(screenshots, 'general-1440.png'), animations: 'disabled' });
  await appearance.focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/#\/settings\/appearance$/);
  await expect(appearance).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('heading', { name: 'Внешний вид', level: 1 })).toBeVisible();
});

test('every route has its own heading and a selected subsection', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  const titles: Record<string, string> = {
    dashboard: 'Ваш компьютер готов к проверке',
    diagnostics: 'Диагностика компьютера',
    'diagnostics/results': 'Результаты проверок',
    apps: 'Управление приложениями',
    'apps/drivers': 'Обновление драйверов',
    network: 'Подключение к интернету',
    assistant: 'ILSTA Ассистент',
    recovery: 'Восстановление системы',
    'recovery/cloud': 'Ваше облачное хранилище',
    'settings/feedback': 'Сообщить о проблеме',
  };
  for (const section of sections) {
    for (const route of section.routes) {
      await page.goto(`/#/${route.id}`);
      await expect(page.getByRole('heading', { level: 1 })).toHaveText(titles[route.id] ?? route.label);
      await expect(page.getByRole('navigation', { name: `Подразделы: ${section.title}` }).getByRole('button', { name: route.label, exact: true })).toHaveAttribute('aria-current', 'page');
      await expect(page.locator('.app-topbar__section')).toHaveText(section.title);
    }
  }
  await page.goto('/#/assistant');
  await expect(page.locator('.assistant-page button, .assistant-page textarea')).toHaveCount(0);
  await page.goto('/#/apps');
  await expect(page.locator('.apps-panel input')).toHaveCount(0);
});

test('recovery subsections remain reachable without horizontal clipping at small sizes', async ({ browser }) => {
  await mkdir(screenshots, { recursive: true });
  for (const { width, height, dpr } of [
    { width: 1280, height: 720, dpr: 1 },
    { width: 960, height: 600, dpr: 1.5 },
    { width: 720, height: 480, dpr: 2 },
    { width: 520, height: 480, dpr: 1 },
  ]) {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: dpr });
    try {
      const page = await context.newPage();
      await installIpcFixture(page, 'lite');
      await page.goto('http://127.0.0.1:5173/#/recovery');
      await expect(page.locator('.app-topbar__section')).toBeVisible();
      const subnav = page.getByRole('navigation', { name: 'Подразделы: Восстановление и облако' });
      for (const label of ['Восстановление Windows', 'Точки восстановления', 'Локальные копии', 'Переустановка Windows', 'Загрузочные носители', 'ILSTA Cloud', 'Восстановление данных', 'Управление хранилищем']) {
        const button = subnav.getByRole('button', { name: label, exact: true });
        await button.click();
        await expect(button).toHaveAttribute('aria-current', 'page');
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        const geometry = await page.evaluate(() => {
          const viewport = document.documentElement.clientWidth;
          const content = document.querySelector('.content-inner')?.getBoundingClientRect();
          const object = document.querySelector('.recovery-object')?.getBoundingClientRect();
          return { overflow: document.documentElement.scrollWidth - viewport, contentRight: content?.right ?? 0, objectRight: object?.right ?? 0, viewport };
        });
        expect(geometry.overflow, `${width}px ${label}`).toBeLessThanOrEqual(1);
        expect(geometry.contentRight, `${width}px ${label}`).toBeLessThanOrEqual(geometry.viewport + 1);
        expect(geometry.objectRight, `${width}px ${label}`).toBeLessThanOrEqual(geometry.viewport + 1);
      }
      if (width === 720) {
        await page.goto('http://127.0.0.1:5173/#/recovery');
        await expect(subnav.getByRole('button', { name: 'Восстановление Windows' })).toBeInViewport();
        await page.screenshot({ path: path.join(screenshots, 'recovery-720.png'), animations: 'disabled' });
        await page.goto('http://127.0.0.1:5173/#/settings/appearance');
        await page.screenshot({ path: path.join(screenshots, 'appearance-720.png'), animations: 'disabled' });
      }
    } finally { await context.close(); }
  }
});
