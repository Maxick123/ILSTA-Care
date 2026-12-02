import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const requireFromDesktop = createRequire(new URL('../../apps/desktop/package.json', import.meta.url));
const { chromium } = requireFromDesktop('@playwright/test');

const args = process.argv.slice(2);
const option = (name) => args[args.indexOf(name) + 1];
const dist = path.resolve(option('--dist'));
const label = option('--label');
if (!label || !args.includes('--dist')) throw new Error('Usage: --dist <Vite dist> --label <name>');
const output = path.resolve('reports/local/qa/lite-refinement');
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' };

function powershell(script) {
  return new Promise((resolve, reject) => {
    const process = spawn('powershell', ['-NoProfile', '-Command', script]);
    let stdout = ''; let stderr = '';
    process.stdout.on('data', (data) => { stdout += data; });
    process.stderr.on('data', (data) => { stderr += data; });
    process.on('error', reject);
    process.on('close', (code) => code === 0 ? resolve(stdout.trim()) : reject(new Error(stderr || `PowerShell exit ${code}`)));
  });
}

async function processSnapshot(rootPid) {
  const script = `
$rootPid = ${rootPid}
$all = Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,CommandLine
$ids = [System.Collections.Generic.HashSet[int]]::new()
[void]$ids.Add([int]$rootPid)
$added = $true
while ($added) { $added = $false; foreach ($item in $all) { if ($ids.Contains([int]$item.ParentProcessId) -and $ids.Add([int]$item.ProcessId)) { $added = $true } } }
$rows = @()
foreach ($item in $all | Where-Object { $ids.Contains([int]$_.ProcessId) }) {
  $p = Get-Process -Id $item.ProcessId -ErrorAction SilentlyContinue
  if (-not $p) { continue }
  $kind = if ($item.ProcessId -eq $rootPid) { 'EdgeBrowser' } elseif ($item.CommandLine -match '--type=gpu-process') { 'GPU' } elseif ($item.CommandLine -match '--type=renderer') { 'Renderer' } elseif ($item.CommandLine -match '--type=utility') { 'Utility' } else { 'Other' }
  $rows += @{ pid=$p.Id; kind=$kind; privateMiB=[math]::Round($p.PrivateMemorySize64/1MB,2); cpuSeconds=[double]$p.CPU }
}
$dedicated = 0L; $shared = 0L
foreach ($counter in @(@{path='\\GPU Process Memory(*)\\Dedicated Usage'; key='dedicated'},@{path='\\GPU Process Memory(*)\\Shared Usage'; key='shared'})) {
  $sample = Get-Counter -Counter $counter.path -ErrorAction SilentlyContinue
  if (-not $sample) { continue }
  foreach ($entry in $sample.CounterSamples) {
    if ($entry.InstanceName -match '^pid_(\\d+)_' -and $ids.Contains([int]$Matches[1])) {
      if ($counter.key -eq 'dedicated') { $dedicated += [long]$entry.CookedValue } else { $shared += [long]$entry.CookedValue }
    }
  }
}
@{ processes=$rows; gpuDedicatedMiB=[math]::Round($dedicated/1MB,2); gpuSharedMiB=[math]::Round($shared/1MB,2) } | ConvertTo-Json -Compress -Depth 5
`;
  const result = JSON.parse(await powershell(script));
  result.processes = Array.isArray(result.processes) ? result.processes : [result.processes];
  result.privateMiB = Number(result.processes.reduce((sum, item) => sum + item.privateMiB, 0).toFixed(2));
  return result;
}

async function main() {
  await mkdir(output, { recursive: true });
  const server = createServer(async (request, response) => {
    const requested = decodeURIComponent((request.url ?? '/').split('?')[0]);
    const file = path.resolve(dist, requested === '/' ? 'index.html' : requested.slice(1));
    if (!file.startsWith(`${dist}${path.sep}`)) { response.writeHead(403).end(); return; }
    try { const body = await readFile(file); response.writeHead(200, { 'content-type': mime[path.extname(file)] ?? 'application/octet-stream' }).end(body); }
    catch { response.writeHead(404).end(); }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    const port = server.address().port;
    browser = await chromium.launch({ channel: 'msedge', headless: true });
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    await page.addInitScript(() => {
      const status = { contract_version: 1, state: 'ready', version: '0.0.6', modules_running: 0, modules_unavailable: 0, tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0 };
      const capabilities = { contract_version: 1, logical_cpus: 2, physical_memory_bytes: 2147483648, gpu_memory_bytes: null, profile: 'lite', gaming_priority: false, power_saving: false, background_poll_seconds: 60, background_cpu_percent_target: 0.5, task_memory_budget_bytes: 62914560 };
      Object.defineProperty(window, '__TAURI_INTERNALS__', { value: { invoke: async (command) => command === 'core_status' ? status : capabilities } });
    });
    await page.goto(`http://127.0.0.1:${port}/#/dashboard`);
    await page.locator('.app-shell[data-profile="lite"]').waitFor();
    const cdp = await context.newCDPSession(page);
    await cdp.send('Performance.enable');
    const pid = Number(await powershell(`Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq ${process.pid} -and $_.Name -eq 'msedge.exe' } | Select-Object -First 1 -ExpandProperty ProcessId`));
    if (!pid) throw new Error('Edge root PID unavailable');
    const start = Date.now();
    const samples = [];
    for (const second of [5, 20, 40]) {
      await page.waitForTimeout(Math.max(0, second * 1000 - (Date.now() - start)));
      const snapshot = await processSnapshot(pid);
      const metrics = await cdp.send('Performance.getMetrics');
      const metric = (name) => metrics.metrics.find((item) => item.name === name)?.value ?? 0;
      const ui = await page.evaluate(() => ({ nodes: document.querySelectorAll('*').length, images: document.images.length, runningAnimations: document.getAnimations().filter((animation) => animation.playState === 'running').length }));
      samples.push({ second, ...snapshot, ...ui, layoutCount: metric('LayoutCount'), styleRecalcCount: metric('RecalcStyleCount') });
      console.log(`${label} ${second}s: private=${snapshot.privateMiB} MiB GPU=${snapshot.gpuDedicatedMiB} MiB processes=${snapshot.processes.length}`);
    }
    for (let index = 1; index < samples.length; index++) {
      const previous = samples[index - 1]; const current = samples[index];
      const oldCpu = new Map(previous.processes.map((item) => [item.pid, item.cpuSeconds]));
      const cpuDelta = current.processes.reduce((sum, item) => sum + Math.max(0, item.cpuSeconds - (oldCpu.get(item.pid) ?? item.cpuSeconds)), 0);
      current.cpuPercentOneCore = Number((cpuDelta / (current.second - previous.second) * 100).toFixed(3));
    }
    const report = { label, dist, channel: 'msedge', viewport: '1440x900', profile: 'lite', mode: 'headless browser fixture, not Tauri/WebView2 production', samples };
    await writeFile(path.join(output, `${label}-browser.json`), JSON.stringify(report, null, 2));
  } finally { if (browser) await browser.close(); await new Promise((resolve) => server.close(resolve)); }
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
