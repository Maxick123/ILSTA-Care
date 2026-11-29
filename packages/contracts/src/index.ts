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
