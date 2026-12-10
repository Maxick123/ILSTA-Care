import type { Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

export const applicationVersion = readFileSync(new URL('../../../VERSION', import.meta.url), 'utf8').trim();

export async function installIpcFixture(page: Page, profile: 'lite' | 'balanced' | 'performance' = 'balanced', preferenceReadFailures = 0) {
  await page.addInitScript(({ selectedProfile, preferenceReadFailures, applicationVersion }) => {
    let remainingReadFailures = preferenceReadFailures;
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
    let preferences = { theme: 'dark', detail: 'simple', transparency: true, animations: true, scale_percent: 100, language: 'ru', crash_collection: false, performance_profile: 'auto' };
    try { preferences = { ...preferences, ...JSON.parse(localStorage.getItem('ilsta.test.preferences') || '{}') }; } catch { /* fixture starts clean */ }
    if (preferences.performance_profile !== 'auto') {
      const active = preferences.performance_profile as typeof capabilities.profile;
      capabilities.profile = active;
      capabilities.background_poll_seconds = active === 'lite' ? 60 : active === 'performance' ? 5 : 15;
      capabilities.background_cpu_percent_target = active === 'lite' ? 0.5 : active === 'performance' ? 2 : 1;
      capabilities.task_memory_budget_bytes = active === 'lite' ? 62_914_560 : active === 'performance' ? 209_715_200 : 104_857_600;
    }
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: { invoke: async (command: string, args?: Record<string, unknown>) => {
        if (command === 'core_status') return coreStatus;
        if (command === 'runtime_capabilities') return capabilities;
        if (command === 'read_preferences') {
          if (remainingReadFailures-- > 0) throw new Error('Local data is in use by another ILSTA Care process.');
          return { contract_version: 1, preferences };
        }
        if (command === 'write_preferences') {
          preferences = args?.preferences as typeof preferences;
          localStorage.setItem('ilsta.test.preferences', JSON.stringify(preferences));
          return { contract_version: 1, preferences };
        }
        if (command === 'set_runtime_profile') {
          preferences.performance_profile = args?.profile as string;
          localStorage.setItem('ilsta.test.preferences', JSON.stringify(preferences));
          const active = preferences.performance_profile === 'auto' ? selectedProfile : preferences.performance_profile;
          capabilities.profile = active as typeof capabilities.profile;
          capabilities.background_poll_seconds = active === 'lite' ? 60 : active === 'performance' ? 5 : 15;
          capabilities.background_cpu_percent_target = active === 'lite' ? 0.5 : active === 'performance' ? 2 : 1;
          capabilities.task_memory_budget_bytes = active === 'lite' ? 62_914_560 : active === 'performance' ? 209_715_200 : 104_857_600;
          return capabilities;
        }
        throw new Error(`Unknown test command: ${command}`);
      } },
    });
  }, { selectedProfile: profile, preferenceReadFailures, applicationVersion });
}
