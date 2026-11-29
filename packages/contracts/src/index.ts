/** Read-only contract for the Core Runtime status command. */
export interface CoreStatus {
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
  return states.includes(record.state as string)
    && typeof record.version === 'string'
    && /^\d+\.\d+\.\d+$/.test(record.version)
    && counters.every((key) => Number.isSafeInteger(record[key]) && (record[key] as number) >= 0);
}
