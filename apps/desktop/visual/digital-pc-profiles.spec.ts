import { expect, test } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { installIpcFixture } from './ipcFixture';

const output = path.resolve(process.cwd(), '../../docs/design/screenshots/digital-pc-profiles');

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`${profile}: independent parts, motion and honest values`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await mkdir(output, { recursive: true });
    await page.goto('/#/dashboard');
    await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', profile);
    await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
    if (profile === 'lite') {
      await expect(page.locator('.digital-pc__image')).toHaveCount(0);
      await expect(page.locator('.digital-pc__ambient')).toHaveCount(0);
      expect(await page.locator('.pc-fan__rotor').first().evaluate((node) => getComputedStyle(node).animationName)).toBe('pc-fan-spin');
    } else {
      await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
      await expect(page.locator('.digital-pc__image')).toBeVisible();
      await expect(page.locator('.digital-pc__ambient-lines')).toBeVisible();
      await expect.poll(() => page.locator('.digital-pc__image').evaluate((image: HTMLImageElement) => image.complete && image.naturalWidth === 1312)).toBe(true);
      const model = await page.locator('.digital-pc__image-stage').boundingBox();
      const strip = await page.locator('.summary-strip').boundingBox();
      if (!model || !strip) throw new Error('Dashboard composition is incomplete');
      expect(strip.y - (model.y + model.height)).toBeGreaterThanOrEqual(16);
    }
    await expect(page.getByRole('button', { name: 'Посмотреть: Материнская плата' })).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'Посмотреть: Вентиляторы' })).toHaveCount(1);
    if (profile !== 'lite') {
      await expect(page.locator('.digital-pc__parts circle')).toHaveCount(0);
      expect(await page.locator('.digital-pc__part').first().locator('.digital-pc__hit').evaluate((node) => getComputedStyle(node).stroke)).toBe('rgba(0, 0, 0, 0)');
    }
    await page.screenshot({ path: path.join(output, `${profile}-home.png`), animations: 'disabled' });
    if (profile === 'lite') await page.getByRole('button', { name: 'Посмотреть: Видеокарта' }).hover();
    else {
      const stage = await page.locator('.digital-pc__image-stage').boundingBox();
      if (!stage) throw new Error('Image is not visible');
      await page.mouse.move(stage.x + stage.width * 450 / 1312, stage.y + stage.height * 700 / 1199);
    }
    const card = page.getByRole('region', { name: 'Сведения: Видеокарта' });
    await expect(card).toContainText('Температура');
    await expect(card).toContainText('Видеопамять');
    await expect(card).toContainText('Нет данных');
    await page.screenshot({ path: path.join(output, `${profile}-hover.png`), animations: 'disabled' });
    await page.getByRole('button', { name: 'Посмотреть: Материнская плата' }).focus();
    await expect(page.getByRole('region', { name: 'Сведения: Материнская плата' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('region', { name: 'Сведения: Материнская плата' })).toHaveCount(0);
  });
}

test('system reduced motion disables image tilt', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-visible', 'true');
  expect(await page.locator('.digital-pc__image-stage').evaluate((node) => getComputedStyle(node).transform)).toBe('none');
});

test('all component regions expose their own facts on hover', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  const stage = await page.locator('.digital-pc__image-stage').boundingBox();
  if (!stage) throw new Error('Image is not visible');
  const points = [
    ['Материнская плата', 745, 450, 'motherboard'], ['Процессор', 510, 455, 'cpu'], ['Охлаждение', 390, 450, 'cooling'],
    ['Вентиляторы', 1030, 315, 'fans'], ['Оперативная память', 640, 450, 'ram'], ['Видеокарта', 450, 700, 'gpu'],
    ['Накопители', 550, 830, 'storage'], ['Блок питания', 300, 950, 'psu'],
  ] as const;
  for (const [label, x, y, part] of points) {
    await page.mouse.move(stage.x + stage.width * x / 1312, stage.y + stage.height * y / 1199);
    await expect(page.getByRole('region', { name: `Сведения: ${label}` })).toBeVisible();
    await page.screenshot({ path: path.join(output, `balanced-${part}-highlight.png`), animations: 'disabled' });
  }
});

for (const profile of ['balanced', 'performance'] as const) {
  test(`${profile}: precise highlights on overview and My Computer`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await installIpcFixture(page, profile);
    await mkdir(output, { recursive: true });
    const highlights = [
      ['cpu', 'Процессор'], ['cooling', 'Охлаждение'], ['motherboard', 'Материнская плата'],
      ['fans', 'Вентиляторы'], ['storage', 'Накопители'],
    ] as const;
    for (const [route, name] of [['dashboard', 'overview'], ['dashboard/computer', 'computer']] as const) {
      await page.goto(`/#/${route}`);
      await expect(page.locator('.digital-pc__image')).toBeVisible();
      for (const [part, label] of highlights) {
        const hotspot = page.locator(`.digital-pc__part[data-part="${part}"]`);
        await hotspot.focus();
        await expect(page.getByRole('region', { name: `Сведения: ${label}` })).toBeVisible();
        await expect(page.locator(`.digital-pc__connector[data-part="${part}"] path`)).toHaveAttribute('d', /^M /);
        expect(await hotspot.locator('.digital-pc__hit').evaluate((node) => getComputedStyle(node).fill)).toBe('rgba(0, 0, 0, 0)');
        expect(await hotspot.locator('.digital-pc__highlight').evaluate((node) => getComputedStyle(node).opacity)).toBe('1');
        await page.screenshot({ path: path.join(output, `${profile}-${name}-${part}-refined.png`), animations: 'disabled' });
      }
    }
  });
}

test('image remains legible in light theme and a small window', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 480 });
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/dashboard');
  await page.locator('.app-shell').evaluate((node) => { node.setAttribute('data-theme', 'light'); });
  const image = page.locator('.digital-pc__image');
  await expect(image).toBeVisible();
  await expect.poll(() => image.evaluate((node: HTMLImageElement) => node.complete && node.naturalWidth === 1312)).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
  expect(await page.locator('.digital-pc__part[data-part="gpu"] path').evaluate((node) => getComputedStyle(node).stroke)).toBe('rgba(0, 0, 0, 0)');
  await page.goto('/#/dashboard/computer');
  await page.locator('.app-shell').evaluate((node) => node.setAttribute('data-theme', 'light'));
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  await page.locator('.segmented-bar').scrollIntoViewIfNeeded();
  await expect(page.getByRole('button', { name: 'Компоненты' })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
  await page.screenshot({ path: path.join(output, 'balanced-computer-light-small.png'), animations: 'disabled' });
});

test('visual profile switches immediately and survives reload', async ({ page }) => {
  await installIpcFixture(page, 'balanced');
  await page.goto('/#/settings/performance');
  await page.getByRole('button', { name: /Performance.*Более детальная графика/ }).click();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'image');
  await page.reload();
  await expect(page.locator('.app-shell')).toHaveAttribute('data-profile', 'performance');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  await page.goto('/#/settings/performance');
  await page.getByRole('button', { name: /Lite.*Меньше эффектов/ }).click();
  await page.goto('/#/dashboard');
  await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', 'lite');
  await expect(page.locator('.digital-pc__image')).toHaveCount(0);
});

test('expanded computer view keeps the larger scene clear of controls', async ({ page }) => {
  await installIpcFixture(page, 'performance');
  await page.goto('/#/dashboard/computer');
  await expect(page.locator('.digital-pc__image')).toBeVisible();
  const scene = await page.locator('.digital-pc__image-scene').boundingBox();
  const model = await page.locator('.digital-pc__image-stage').boundingBox();
  const controls = await page.locator('.segmented-bar').boundingBox();
  if (!scene || !model || !controls) throw new Error('Computer view is incomplete');
  expect(model.y).toBeGreaterThanOrEqual(scene.y - 1);
  expect(model.y + model.height).toBeLessThanOrEqual(scene.y + scene.height + 1);
  expect(controls.y - (scene.y + scene.height)).toBeGreaterThanOrEqual(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
  await page.mouse.move(model.x + model.width * 450 / 1312, model.y + model.height * 700 / 1199);
  await expect(page.getByRole('region', { name: 'Сведения: Видеокарта' })).toBeVisible();
  await page.screenshot({ path: path.join(output, 'performance-computer-gpu.png'), animations: 'disabled' });
  await page.mouse.move(model.x + model.width * 1030 / 1312, model.y + model.height * 315 / 1199);
  const fanCard = page.getByRole('region', { name: 'Сведения: Вентиляторы' });
  await expect(fanCard).toBeVisible();
  const fanBounds = await fanCard.boundingBox();
  if (!fanBounds) throw new Error('Fan card is missing');
  expect(fanBounds.x).toBeGreaterThanOrEqual(0);
  expect(fanBounds.x + fanBounds.width).toBeLessThanOrEqual(1440);
  await page.locator('.segmented-bar').scrollIntoViewIfNeeded();
  await page.screenshot({ path: path.join(output, 'performance-computer-controls.png'), animations: 'disabled' });
});

for (const profile of ['lite', 'balanced', 'performance'] as const) {
  test(`${profile}: home and computer controls in both themes`, async ({ page }) => {
    await installIpcFixture(page, profile);
    await page.setViewportSize({ width: profile === 'balanced' ? 1024 : 1440, height: profile === 'balanced' ? 768 : 900 });
    for (const theme of ['dark', 'light'] as const) {
      await page.goto('/#/dashboard');
      await page.locator('.app-shell').evaluate((node, value) => node.setAttribute('data-theme', value), theme);
      await expect(page.locator('.digital-pc')).toHaveAttribute('data-renderer', profile === 'lite' ? 'lite' : 'image');
      const tiles = await page.locator('.summary-strip__item').all();
      expect(tiles).toHaveLength(4);
      const first = await tiles[0].boundingBox();
      const second = await tiles[1].boundingBox();
      if (!first || !second) throw new Error('Metric cards are missing');
      if (profile !== 'lite') {
        const gap = second.x - (first.x + first.width);
        expect(gap).toBeGreaterThanOrEqual(15);
        expect(gap).toBeLessThanOrEqual(25);
      }
      await page.screenshot({ path: path.join(output, `${profile}-home-${theme}.png`), fullPage: true, animations: 'disabled' });
      await page.goto('/#/dashboard/computer');
      await page.locator('.app-shell').evaluate((node, value) => node.setAttribute('data-theme', value), theme);
      const controls = page.locator('.segmented-bar');
      await expect(controls.locator('button')).toHaveCount(3);
      await expect(controls.getByRole('button', { name: 'Компоненты' })).toHaveAttribute('aria-pressed', 'true');
      await expect(controls.getByRole('button', { name: /Температуры/ })).toBeDisabled();
      await expect(controls.getByRole('button', { name: /Состояние/ })).toBeDisabled();
      await page.screenshot({ path: path.join(output, `${profile}-computer-${theme}.png`), fullPage: true, animations: 'disabled' });
      await controls.getByRole('button', { name: 'Компоненты' }).focus();
      await expect(controls.getByRole('button', { name: 'Компоненты' })).toBeFocused();
      const radii = await controls.evaluate((node) => [getComputedStyle(node).overflow, getComputedStyle(node.querySelector('button')!).borderTopLeftRadius]);
      expect(radii).toEqual(['hidden', '17px']);
      expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
    }
  });
}
