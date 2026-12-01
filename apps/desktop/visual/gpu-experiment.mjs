/* eslint-disable no-undef -- ad-hoc profiling script: browser globals live inside page.evaluate callbacks */
import { chromium } from '@playwright/test';
import { spawn } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

const dist = path.resolve('dist');
const outputDir = path.resolve('../../reports/local/qa/gpu');
const port = 4399;

const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.webp': 'image/webp' };

const server = http.createServer(async (request, response) => {
  const requested = decodeURIComponent((request.url ?? '/').split('?')[0]);
  const file = requested === '/' || requested === '/index.html' ? 'index.html' : requested.slice(1);
  try {
    const body = await readFile(path.join(dist, file));
    response.writeHead(200, { 'content-type': mime[path.extname(file)] ?? 'application/octet-stream' });
    response.end(body);
  } catch {
    response.writeHead(404); response.end('not found');
  }
});

function runPowerShell(script) {
  return new Promise((resolve, reject) => {
    const child = spawn('powershell', ['-NoProfile', '-Command', script]);
    let out = '';
    child.stdout.on('data', (chunk) => { out += chunk; });
    child.stderr.on('data', (chunk) => { out += chunk; });
    child.on('close', () => resolve(out.trim()));
    child.on('error', reject);
  });
}

async function gpuSnapshot(rootPid) {
  const script = `
$root = ${rootPid}
$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name
$ids = New-Object System.Collections.Generic.HashSet[int]
[void]$ids.Add([int]$root)
$added = $true
while ($added) { $added = $false; foreach ($c in $all) { if ($ids.Contains([int]$c.ParentProcessId) -and $ids.Add([int]$c.ProcessId)) { $added = $true } } }
$d = 0L; $s = 0L; $c2 = 0L; $priv = 0L; $count = 0
foreach ($counter in @(@{P='\\GPU Process Memory(*)\\Dedicated Usage'; K='d'}, @{P='\\GPU Process Memory(*)\\Shared Usage'; K='s'}, @{P='\\GPU Process Memory(*)\\Total Committed'; K='c'})) {
  $sample = Get-Counter -Counter $counter.P -ErrorAction SilentlyContinue
  if (-not $sample) { continue }
  foreach ($e in $sample.CounterSamples) {
    if ($e.InstanceName -match '^pid_(\\d+)_' -and $ids.Contains([int]$Matches[1])) {
      if ($counter.K -eq 'd') { $d += [long]$e.CookedValue }
      elseif ($counter.K -eq 's') { $s += [long]$e.CookedValue }
      else { $c2 += [long]$e.CookedValue }
    }
  }
}
foreach ($id in $ids) { $p = Get-Process -Id $id -ErrorAction SilentlyContinue; if ($p) { $priv += [long]$p.PrivateMemorySize64; $count++ } }
"{0}|{1}|{2}|{3}|{4}" -f [math]::Round($priv/1MB,2), [math]::Round($d/1MB,2), [math]::Round($s/1MB,2), [math]::Round($c2/1MB,2), $count
`;
  const raw = await runPowerShell(script);
  const [privateMiB, dedicatedMiB, sharedMiB, committedMiB, processes] = raw.split('|').map((value) => Number(value.replace(',', '.')));
  return { privateMiB, dedicatedMiB, sharedMiB, committedMiB, processes };
}

async function measure(page, rootPid, label, results) {
  await page.waitForTimeout(2500);
  const gpu = await gpuSnapshot(rootPid);
  const dom = await page.evaluate(() => ({
    nodes: document.querySelectorAll('*').length,
    images: Array.from(document.images).map((image) => ({ w: image.naturalWidth, h: image.naturalHeight, css: Math.round(image.getBoundingClientRect().width) })),
    heapMiB: (performance).memory ? Number(((performance).memory.usedJSHeapSize / 1048576).toFixed(2)) : null,
  }));
  results.push({ label, ...gpu, ...dom });
  console.log(label, JSON.stringify(results[results.length - 1]));
}

const main = async () => {
  await mkdir(outputDir, { recursive: true });
  await new Promise((resolve) => server.listen(port, '127.0.0.1', resolve));
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  await page.addInitScript(() => {
    const coreStatus = { contract_version: 1, state: 'ready', version: '0.0.5', modules_running: 0, modules_unavailable: 0, tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0 };
    const capabilities = { contract_version: 1, logical_cpus: 12, physical_memory_bytes: 17179869184, gpu_memory_bytes: null, profile: 'performance', gaming_priority: false, power_saving: false, background_poll_seconds: 5, background_cpu_percent_target: 2, task_memory_budget_bytes: 209715200 };
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: { invoke: async (command) => command === 'core_status' ? coreStatus : capabilities } });
  });
  await page.goto(`http://127.0.0.1:${port}/#/dashboard`);
  await page.waitForSelector('.digital-pc');
  const rootPid = await (async () => {
    const raw = await runPowerShell("Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object { $_.CommandLine -match 'playwright' -and $_.CommandLine -notmatch '--type=' } | Select-Object -First 1 -ExpandProperty ProcessId");
    return Number(raw.trim());
  })();
  console.log('edge root pid', rootPid);
  const results = [];
  await measure(page, rootPid, 'baseline-full', results);

  await page.evaluate(() => { const image = document.querySelector('.digital-pc__image'); if (image) { image.style.display = 'none'; } });
  await measure(page, rootPid, 'image-hidden', results);

  await page.evaluate(() => { const image = document.querySelector('.digital-pc__image'); if (image) { image.style.display = 'block'; image.style.filter = 'none'; } });
  await measure(page, rootPid, 'image-visible-no-filter', results);

  await page.evaluate(() => {
    const image = document.querySelector('.digital-pc__image');
    if (image) { image.style.filter = ''; }
    const halo = document.querySelector('.digital-pc__halo');
    if (halo) { halo.style.filter = 'none'; }
  });
  await measure(page, rootPid, 'image-filter-no-halo-blur', results);

  await page.addStyleTag({ content: '*{box-shadow:none !important}' });
  await measure(page, rootPid, 'no-box-shadow', results);

  await page.evaluate(() => { const image = document.querySelector('.digital-pc__image'); if (image) { image.style.display = 'none'; } });
  await measure(page, rootPid, 'no-box-shadow-image-hidden', results);

  await writeFile(path.join(outputDir, 'gpu-variants.json'), JSON.stringify(results, null, 2));
  await browser.close();
  server.close();
};

main().catch((error) => { console.error(error); process.exit(1); });
