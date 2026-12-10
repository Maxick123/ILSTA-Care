import type { Page } from '@playwright/test';
import { applicationVersion } from './ipcFixture';

export async function installIpcFixture(page: Page, profile: 'lite' | 'balanced' | 'performance' = 'balanced') {
  await page.addInitScript(({ selectedProfile, applicationVersion }) => {
    const coreStatus = { contract_version: 1, state: 'ready', version: applicationVersion, modules_running: 0, modules_unavailable: 0, tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0 };
    const capabilities = {
      contract_version: 1,
      logical_cpus: selectedProfile === 'lite' ? 2 : selectedProfile === 'performance' ? 16 : 8,
      physical_memory_bytes: selectedProfile === 'lite' ? 2_147_483_648 : selectedProfile === 'performance' ? 34_359_738_368 : null,
      gpu_memory_bytes: null,
      profile: selectedProfile, gaming_priority: false, power_saving: false,
      background_poll_seconds: selectedProfile === 'lite' ? 60 : selectedProfile === 'performance' ? 5 : 15,
      background_cpu_percent_target: selectedProfile === 'lite' ? 0.5 : selectedProfile === 'performance' ? 2 : 1,
      task_memory_budget_bytes: selectedProfile === 'lite' ? 62_914_560 : selectedProfile === 'performance' ? 209_715_200 : 104_857_600,
    };
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: { invoke: async (command: string) => {
        if (command === 'core_status') return coreStatus;
        if (command === 'runtime_capabilities') return capabilities;
        throw new Error(`Unknown test command: ${command}`);
      } },
    });
  }, { selectedProfile: profile, applicationVersion });
}
