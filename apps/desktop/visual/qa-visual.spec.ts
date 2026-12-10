import { expect, test } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './qaFixture';

const outputDir = path.resolve(process.cwd(), '../../reports/local/qa');

const groups: Record<string, string[]> = {
  dashboard: ['dashboard', 'dashboard/computer'],
  diagnostics: ['diagnostics', 'diagnostics/quick', 'diagnostics/full', 'diagnostics/deep', 'diagnostics/custom', 'diagnostics/hardware', 'diagnostics/windows', 'diagnostics/results'],
  repair: ['repair', 'repair/system', 'repair/startup', 'repair/storage', 'repair/recommendations', 'repair/history', 'repair/rollback'],
  apps: ['apps', 'apps/doctor', 'apps/updates', 'apps/drivers', 'apps/dependencies', 'apps/install', 'apps/remove'],
  network: ['network', 'network/diagnostics', 'network/interfaces', 'network/router', 'network/devices', 'network/gaming', 'network/game-diagnostics'],
  assistant: ['assistant', 'assistant/analysis', 'assistant/guides', 'assistant/screen', 'assistant/history'],
  recovery: ['recovery', 'recovery/points', 'recovery/local-backup', 'recovery/reinstall', 'recovery/media', 'recovery/cloud', 'recovery/data', 'recovery/storage'],
  settings: ['settings', 'settings/appearance', 'settings/performance', 'settings/notifications', 'settings/privacy', 'settings/security', 'settings/ai', 'settings/connectivity', 'settings/about'],
};

const allRoutes = Object.values(groups).flat();

test('structured visual audit of all routes', async ({ page }) => {
  test.setTimeout(240_000);
  await mkdir(outputDir, { recursive: true });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await page.waitForSelector('.app-shell');

  const report: Record<string, unknown> = {};
  for (const route of allRoutes) {
    await page.evaluate((next) => { window.location.hash = `#/${next}`; }, route);
    await page.waitForTimeout(120);
    report[route] = await page.evaluate(() => {
      const root = document.documentElement;
      const parse = (value: string) => {
        const match = value.match(/rgba?\(([^)]+)\)/);
        if (!match) return null;
        const parts = match[1].split(',').map((part) => Number(part.trim()));
        return { r: parts[0], g: parts[1], b: parts[2], a: parts[3] ?? 1 };
      };
      const luminance = (color: { r: number; g: number; b: number }) => {
        const channel = (value: number) => {
          const scaled = value / 255;
          return scaled <= 0.03928 ? scaled / 12.92 : Math.pow((scaled + 0.055) / 1.055, 2.4);
        };
        return 0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b);
      };
      const contrast = (foreground: { r: number; g: number; b: number }, background: { r: number; g: number; b: number }) => {
        const one = luminance(foreground);
        const two = luminance(background);
        const high = Math.max(one, two);
        const low = Math.min(one, two);
        return Number(((high + 0.05) / (low + 0.05)).toFixed(2));
      };
      const effectiveBackground = (element: Element | null): { r: number; g: number; b: number } => {
        let node: Element | null = element;
        while (node) {
          const style = getComputedStyle(node);
          const parsed = parse(style.backgroundColor);
          if (parsed && parsed.a > 0.5) return parsed;
          node = node.parentElement;
        }
        return { r: 16, g: 19, b: 25 };
      };

      const lowContrast: { text: string; ratio: number; size: string }[] = [];
      const truncated: string[] = [];
      const outside: string[] = [];
      for (const element of Array.from(document.querySelectorAll<HTMLElement>('p, span, strong, small, h1, h2, h3, button, a'))) {
        const text = (element.textContent ?? '').trim();
        if (!text || element.children.length > 0) continue;
        const style = getComputedStyle(element);
        if (style.visibility === 'hidden' || style.display === 'none' || Number(style.opacity) === 0) continue;
        const color = parse(style.color);
        if (color) {
          const ratio = contrast(color, effectiveBackground(element));
          if (ratio < 4.5) lowContrast.push({ text: text.slice(0, 48), ratio, size: `${style.fontSize}/${style.fontWeight}` });
        }
        if (element.scrollWidth - element.clientWidth > 2 && style.overflow !== 'visible') {
          truncated.push(text.slice(0, 40));
        }
        const box = element.getBoundingClientRect();
        if (box.width > 0 && (box.right > root.clientWidth + 2 || box.left < -2)) {
          outside.push(`${text.slice(0, 32)} @ ${Math.round(box.left)}..${Math.round(box.right)}`);
        }
      }

      const scroller = document.querySelector('.content-scroll') as HTMLElement | null;
      const interactive = Array.from(document.querySelectorAll<HTMLElement>('button, a, input, textarea, [role="button"]'));
      const smallTargets = interactive
        .map((element) => {
          const box = element.getBoundingClientRect();
          return { label: (element.getAttribute('aria-label') ?? element.textContent ?? '').trim().slice(0, 32), width: Math.round(box.width), height: Math.round(box.height) };
        })
        .filter((entry) => entry.height > 0 && (entry.height < 44 || entry.width < 44));

      return {
        heading: document.querySelector('h1')?.textContent?.trim() ?? null,
        textLength: (document.querySelector('.content-inner') as HTMLElement | null)?.innerText.length ?? 0,
        textHash: (() => {
          const text = (document.querySelector('.content-inner') as HTMLElement | null)?.innerText ?? '';
          let hash = 0;
          for (let index = 0; index < text.length; index++) { hash = (hash * 31 + text.charCodeAt(index)) | 0; }
          return hash;
        })(),
        nodes: document.querySelectorAll('*').length,
        horizontalOverflow: root.scrollWidth - root.clientWidth,
        verticalOverflow: scroller ? scroller.scrollHeight - scroller.clientHeight : null,
        lowContrast: lowContrast.slice(0, 12),
        truncated: truncated.slice(0, 8),
        outside: outside.slice(0, 8),
        smallTargets: smallTargets.slice(0, 10),
        smallTargetCount: smallTargets.length,
      };
    });
  }

  const duplicates: Record<string, string[]> = {};
  for (const [route, entry] of Object.entries(report)) {
    const hash = String((entry as { textHash: number }).textHash);
    duplicates[hash] = [...(duplicates[hash] ?? []), route];
  }
  const identicalBodies = Object.values(duplicates).filter((items) => items.length > 1);

  await writeFile(path.join(outputDir, 'visual-audit.json'), JSON.stringify({ report, identicalBodies }, null, 2));
  expect(Object.keys(report).length).toBe(allRoutes.length);
});

test('interactive states: hover, focus and popover keyboard behaviour', async ({ page }) => {
  await mkdir(outputDir, { recursive: true });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await page.waitForSelector('.digital-pc');
  const results: Record<string, unknown> = {};
  const image = page.locator('.digital-pc__image');
  await expect.poll(() => image.evaluate((node: HTMLImageElement) => node.complete && node.naturalWidth === 1312)).toBe(true);
  const stage = await page.locator('.digital-pc__image-stage').boundingBox();
  if (!stage) throw new Error('Digital PC image stage is unavailable');
  await page.mouse.move(stage.x + stage.width * 450 / 1312, stage.y + stage.height * 700 / 1199);
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  results.hoverInspector = await page.evaluate(() => Boolean(document.querySelector('.component-inspector')));
  await page.mouse.click(stage.x + stage.width * 450 / 1312, stage.y + stage.height * 700 / 1199);
  await expect(page.locator('.digital-pc__part[data-part="gpu"]')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toContainText('Нет данных');
  results.clickInspector = await page.evaluate(() => document.querySelector('.component-inspector')?.getAttribute('aria-label') ?? null);
  await page.getByRole('button', { name: 'Профиль', exact: true }).click();
  await page.waitForTimeout(150);
  results.popoverOpen = await page.evaluate(() => Boolean(document.querySelector('[role="dialog"]')));
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  results.popoverClosedByEscape = await page.evaluate(() => !document.querySelector('[role="dialog"]'));
  results.focusAfterEscape = await page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.tagName ?? null);
  if (!results.popoverClosedByEscape) await page.getByRole('button', { name: 'Закрыть', exact: true }).click();
  await page.waitForTimeout(120);
  await page.getByRole('button', { name: 'Уведомления' }).click();
  await page.waitForTimeout(130);
  await page.locator('body').click({ position: { x: 700, y: 500 } });
  await page.waitForTimeout(150);
  results.popoverClosedByOutsideClick = await page.evaluate(() => !document.querySelector('[role="dialog"]'));

  await page.keyboard.press('Tab');
  results.firstTabStop = await page.evaluate(() => {
    const element = document.activeElement as HTMLElement | null;
    return element ? { tag: element.tagName, label: element.getAttribute('aria-label') ?? element.textContent?.trim().slice(0, 24) ?? null, outline: getComputedStyle(element).outlineStyle, width: getComputedStyle(element).outlineWidth } : null;
  });
  await writeFile(path.join(outputDir, 'interactive-states.json'), JSON.stringify(results, null, 2));
  expect(results.hoverInspector).toBe(true);
  expect(results.clickInspector).toBe('Сведения: Видеокарта');
  expect(results.popoverOpen).toBe(true);
  expect(results.popoverClosedByEscape).toBe(true);
});
