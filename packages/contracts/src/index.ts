/** Read-only contract for the Core Runtime status command. */
export interface CoreStatus {
  contract_version: number;
  state: 'starting' | 'ready' | 'degraded' | 'stopping' | 'stopped';
  version: string;
  modules_running: number;
  modules_unavailable: number;
  tasks_running: number;
  tasks_queued: number;
  tasks_completed: number;
  events_dropped: number;
  errors_total: number;
}

export function isCoreStatus(value: unknown): value is CoreStatus {
  if (typeof value !== 'object' || value === null) return false;
  const record = value as Record<string, unknown>;
  const states = ['starting', 'ready', 'degraded', 'stopping', 'stopped'];
  const counters = [
    'modules_running', 'modules_unavailable', 'tasks_running', 'tasks_queued',
    'tasks_completed', 'events_dropped', 'errors_total',
  ];
  return record.contract_version === 1
    && states.includes(record.state as string)
    && typeof record.version === 'string'
    && /^\d+\.\d+\.\d+$/.test(record.version)
    && counters.every((key) => Number.isSafeInteger(record[key]) && (record[key] as number) >= 0);
}

/** Hardware values are read from the host. null means the capability has not been detected. */
export interface RuntimeCapabilities {
  contract_version: number;
  logical_cpus: number;
  physical_memory_bytes: number | null;
  gpu_memory_bytes: number | null;
  profile: 'lite' | 'balanced' | 'performance';
  gaming_priority: boolean;
  power_saving: boolean;
  background_poll_seconds: number;
  background_cpu_percent_target: number;
  task_memory_budget_bytes: number;
}

export function isRuntimeCapabilities(value: unknown): value is RuntimeCapabilities {
  if (typeof value !== 'object' || value === null) return false;
  const record = value as Record<string, unknown>;
  const safePositive = (item: unknown) => Number.isSafeInteger(item) && (item as number) > 0;
  const optionalBytes = (item: unknown) => item === null || safePositive(item);
  return record.contract_version === 1
    && safePositive(record.logical_cpus)
    && optionalBytes(record.physical_memory_bytes)
    && optionalBytes(record.gpu_memory_bytes)
    && ['lite', 'balanced', 'performance'].includes(record.profile as string)
    && typeof record.gaming_priority === 'boolean'
    && typeof record.power_saving === 'boolean'
    && safePositive(record.background_poll_seconds)
    && Number.isFinite(record.background_cpu_percent_target)
    && (record.background_cpu_percent_target as number) >= 0
    && (record.background_cpu_percent_target as number) <= 2
    && safePositive(record.task_memory_budget_bytes);
}

/** App display preferences; separate from system-modifying commands. */
export interface UserPreferences {
  theme: 'system' | 'dark' | 'light';
  detail: 'simple' | 'advanced';
  transparency: boolean;
  animations: boolean;
  scale_percent: number;
  language: 'ru' | 'en';
  crash_collection: boolean;
}
export interface PreferencesResponse {
  contract_version: 1;
  preferences: UserPreferences;
}
export function isUserPreferences(value: unknown): value is UserPreferences {
  if (!value || typeof value !== 'object') return false;
  const data = value as Record<string, unknown>;
  return ['system', 'dark', 'light'].includes(data.theme as string)
    && ['simple', 'advanced'].includes(data.detail as string)
    && typeof data.transparency === 'boolean'
    && typeof data.animations === 'boolean'
    && Number.isSafeInteger(data.scale_percent) && (data.scale_percent as number) >= 75 && (data.scale_percent as number) <= 200
    && ['ru', 'en'].includes(data.language as string)
    && typeof data.crash_collection === 'boolean';
}
export function isPreferencesResponse(value: unknown): value is PreferencesResponse {
  if (!value || typeof value !== 'object') return false;
  const data = value as Record<string, unknown>;
  return data.contract_version === 1 && isUserPreferences(data.preferences);
}

export interface CrashReport {
  id: string;
  application_version: string;
  exit_code_hex: string;
  observed_at_unix_ms: number;
}
export function isCrashReportsResponse(value: unknown): value is { contract_version: 1; reports: CrashReport[] } {
  if (!value || typeof value !== 'object') return false;
  const data = value as Record<string, unknown>;
  return data.contract_version === 1 && Array.isArray(data.reports) && data.reports.length <= 16
    && data.reports.every((item: unknown) => {
      if (!item || typeof item !== 'object') return false;
      const report = item as Record<string, unknown>;
      return typeof report.id === 'string' && /^report-\d+-\d+\.json$/.test(report.id)
        && typeof report.application_version === 'string' && report.application_version.length <= 32
        && typeof report.exit_code_hex === 'string' && /^[0-9A-Fa-f]{8}$/.test(report.exit_code_hex)
        && Number.isSafeInteger(report.observed_at_unix_ms) && (report.observed_at_unix_ms as number) >= 0;
    });
}
