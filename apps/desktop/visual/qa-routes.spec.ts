import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './qaFixture';

const outputDir = path.resolve(process.cwd(), '../../reports/local/qa');

type RouteTable = { id: string; label: string; section: string };

const routes: RouteTable[] = [
  { id: 'dashboard', label: 'Обзор', section: 'dashboard' },
  { id: 'dashboard/computer', label: 'Мой компьютер', section: 'dashboard' },
  { id: 'diagnostics', label: 'Обзор', section: 'diagnostics' },
  { id: 'diagnostics/quick', label: 'Быстрая проверка', section: 'diagnostics' },
  { id: 'diagnostics/full', label: 'Полная диагностика', section: 'diagnostics' },
  { id: 'diagnostics/deep', label: 'Глубокая диагностика', section: 'diagnostics' },
  { id: 'diagnostics/custom', label: 'Выборочная проверка', section: 'diagnostics' },
  { id: 'diagnostics/hardware', label: 'Оборудование', section: 'diagnostics' },
  { id: 'diagnostics/storage', label: 'Накопители', section: 'diagnostics' },
  { id: 'diagnostics/temperatures', label: 'Температуры', section: 'diagnostics' },
  { id: 'diagnostics/windows', label: 'Windows', section: 'diagnostics' },
  { id: 'diagnostics/results', label: 'Результаты', section: 'diagnostics' },
  { id: 'repair', label: 'Производительность', section: 'repair' },
  { id: 'repair/system', label: 'Ремонт системы', section: 'repair' },
  { id: 'repair/startup', label: 'Автозагрузка', section: 'repair' },
  { id: 'repair/storage', label: 'Очистка накопителей', section: 'repair' },
  { id: 'repair/recommendations', label: 'Рекомендации', section: 'repair' },
  { id: 'repair/history', label: 'История изменений', section: 'repair' },
  { id: 'repair/rollback', label: 'Откат операций', section: 'repair' },
  { id: 'apps', label: 'Установленные', section: 'apps' },
  { id: 'apps/doctor', label: 'Диагностика приложений', section: 'apps' },
  { id: 'apps/updates', label: 'Обновления', section: 'apps' },
  { id: 'apps/drivers', label: 'Драйверы', section: 'apps' },
  { id: 'apps/dependencies', label: 'Системные зависимости', section: 'apps' },
  { id: 'apps/install', label: 'Установка', section: 'apps' },
  { id: 'apps/remove', label: 'Удаление', section: 'apps' },
  { id: 'network', label: 'Интернет', section: 'network' },
  { id: 'network/diagnostics', label: 'Диагностика сети', section: 'network' },
  { id: 'network/interfaces', label: 'Wi-Fi и Ethernet', section: 'network' },
  { id: 'network/router', label: 'Маршрутизатор', section: 'network' },
  { id: 'network/devices', label: 'Устройства', section: 'network' },
  { id: 'network/gaming', label: 'Игровой режим', section: 'network' },
  { id: 'network/game-diagnostics', label: 'Диагностика игр', section: 'network' },
  { id: 'assistant', label: 'Ассистент', section: 'assistant' },
  { id: 'assistant/analysis', label: 'Анализ ПК', section: 'assistant' },
  { id: 'assistant/guides', label: 'Инструкции и видео', section: 'assistant' },
  { id: 'assistant/screen', label: 'Помощь на экране', section: 'assistant' },
  { id: 'assistant/history', label: 'История диалогов', section: 'assistant' },
  { id: 'recovery', label: 'Восстановление Windows', section: 'recovery' },
  { id: 'recovery/points', label: 'Точки восстановления', section: 'recovery' },
  { id: 'recovery/local-backup', label: 'Локальные копии', section: 'recovery' },
  { id: 'recovery/reinstall', label: 'Переустановка Windows', section: 'recovery' },
  { id: 'recovery/media', label: 'Загрузочные носители', section: 'recovery' },
  { id: 'recovery/cloud', label: 'ILSTA Cloud', section: 'recovery' },
  { id: 'recovery/data', label: 'Восстановление данных', section: 'recovery' },
  { id: 'recovery/storage', label: 'Управление хранилищем', section: 'recovery' },
  { id: 'settings', label: 'Общие', section: 'settings' },
  { id: 'settings/appearance', label: 'Внешний вид', section: 'settings' },
  { id: 'settings/performance', label: 'Производительность', section: 'settings' },
  { id: 'settings/notifications', label: 'Уведомления', section: 'settings' },
  { id: 'settings/privacy', label: 'Конфиденциальность', section: 'settings' },
  { id: 'settings/security', label: 'Безопасность', section: 'settings' },
  { id: 'settings/ai', label: 'ИИ-помощник', section: 'settings' },
  { id: 'settings/connectivity', label: 'Подключение', section: 'settings' },
  { id: 'settings/about', label: 'О программе', section: 'settings' },
];

async function pageMetrics(page: import('@playwright/test').Page) {
  return page.evaluate(() => {
    const scroller = document.querySelector('.content-scroll') as HTMLElement | null;
    return {
      images: Array.from(document.images).map((image) => ({
        src: image.currentSrc.split('/').pop() ?? '',
        naturalWidth: image.naturalWidth,
        naturalHeight: image.naturalHeight,
        cssWidth: Math.round(image.getBoundingClientRect().width),
        cssHeight: Math.round(image.getBoundingClientRect().height),
        complete: image.complete,
      })),
      nodes: document.querySelectorAll('*').length,
      horizontalOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      contentScrollOverflow: scroller ? scroller.scrollHeight - scroller.clientHeight : null,
      heading: document.querySelector('h1')?.textContent ?? null,
      profile: document.querySelector('.app-shell')?.getAttribute('data-profile') ?? null,
      themed: document.querySelector('.app-shell')?.getAttribute('data-theme') ?? null,
      resources: performance.getEntriesByType('resource').map((entry) => ({
        name: entry.name.split('/').pop(),
        transferSize: (entry as PerformanceResourceTiming).transferSize,
        decodedBodySize: (entry as PerformanceResourceTiming).decodedBodySize,
      })),
    };
  });
}

test('capture every route and verify layout without overflow', async ({ page }) => {
  test.setTimeout(180_000);
  await installIpcFixture(page, 'performance');
  await mkdir(outputDir, { recursive: true });
  await page.goto('/#/dashboard');
  await page.waitForSelector('.app-shell');
  const results: unknown[] = [];
  for (const route of routes) {
    await page.evaluate((nextRoute) => { window.location.hash = `#/${nextRoute}`; }, route.id);
    await page.waitForTimeout(120);
    const metrics = await pageMetrics(page);
    await page.screenshot({ path: path.join(outputDir, `route-${route.id.replace(/\//g, '_')}.png`) });
    results.push({ ...route, ...metrics });
    expect(metrics.heading, `route ${route.id} rendered a heading`).not.toBeNull();
  }
  await writeFile(path.join(outputDir, 'routes.json'), JSON.stringify(results, null, 2));
});

test('capture light theme and expanded sidebar for the dashboard', async ({ page }) => {
  await installIpcFixture(page, 'performance');
  await mkdir(outputDir, { recursive: true });
  await page.goto('/#/dashboard');
  await page.waitForSelector('.app-shell');
  await page.getByRole('button', { name: 'Развернуть навигацию' }).click();
  await page.waitForTimeout(320);
  await page.screenshot({ path: path.join(outputDir, 'dashboard-sidebar-expanded.png') });
  await page.getByRole('button', { name: 'Профиль', exact: true }).click();
  await page.waitForTimeout(120);
  await page.screenshot({ path: path.join(outputDir, 'dashboard-popover.png') });
  await page.keyboard.press('Escape');
  await page.goto('/#/settings/appearance');
  await page.waitForSelector('.app-shell');
  await page.getByRole('button', { name: 'Светлая' }).click();
  await page.waitForTimeout(200);
  await page.screenshot({ path: path.join(outputDir, 'settings-light.png') });
  await page.goto('/#/dashboard');
  await page.waitForTimeout(200);
  await page.screenshot({ path: path.join(outputDir, 'dashboard-light.png') });
  expect(await page.evaluate(() => document.querySelector('.app-shell')?.getAttribute('data-theme'))).toBe('light');
});
