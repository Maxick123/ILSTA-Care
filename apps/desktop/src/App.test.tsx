import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { isCoreStatus, isRuntimeCapabilities, type CoreStatus } from '@ilsta/contracts';
import App from './App';

const ready: CoreStatus = {
  contract_version: 1, state: 'ready', version: '0.0.5', modules_running: 0, modules_unavailable: 0,
  tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0,
};
const readCapabilities = async () => ({
  contract_version: 1,
  logical_cpus: 12, physical_memory_bytes: null, gpu_memory_bytes: null,
  profile: 'balanced' as const, gaming_priority: false, power_saving: false, background_poll_seconds: 15,
  background_cpu_percent_target: 1, task_memory_budget_bytes: 100_000_000,
});

describe('desktop core status', () => {
  it('rejects forged or incomplete capability responses at the IPC boundary', () => {
    expect(isCoreStatus(ready)).toBe(true);
    expect(isCoreStatus({ ...ready, contract_version: 2 })).toBe(false);
    expect(isCoreStatus({ ...ready, tasks_completed: -1 })).toBe(false);
    const capabilities = {
      contract_version: 1,
      logical_cpus: 12, physical_memory_bytes: 16_000_000_000, gpu_memory_bytes: null,
      profile: 'balanced', gaming_priority: false, power_saving: false, background_poll_seconds: 15,
      background_cpu_percent_target: 1, task_memory_budget_bytes: 100_000_000,
    };
    expect(isRuntimeCapabilities(capabilities)).toBe(true);
    expect(isRuntimeCapabilities({ ...capabilities, logical_cpus: -1 })).toBe(false);
    expect(isRuntimeCapabilities({ ...capabilities, gpu_memory_bytes: '8 GiB' })).toBe(false);
    expect(isRuntimeCapabilities({ ...capabilities, profile: 'admin' })).toBe(false);
    expect(isRuntimeCapabilities({ ...capabilities, contract_version: 2 })).toBe(false);
  });
  it('shows the version returned by the Rust core', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    expect(await screen.findByText('Ядро работает · версия 0.0.5')).toBeInTheDocument();
    expect(screen.getByText(/Модулей запущено: 0/)).toBeInTheDocument();
    expect(await screen.findByLabelText('Профиль компьютера')).toHaveTextContent('RAM: не определена');
  });

  it('shows degraded status without claiming full health', async () => {
    render(<App readStatus={async () => ({ ...ready, state: 'degraded', modules_unavailable: 1 })} readCapabilities={readCapabilities} />);
    expect(await screen.findByText('Ядро работает с ограничениями · версия 0.0.5')).toBeInTheDocument();
  });

  it('keeps the interface usable when the core call fails', async () => {
    const readStatus = async () => { throw new Error('Нет соединения'); };
    render(<App readStatus={readStatus} readCapabilities={readCapabilities} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Нет соединения');
    expect(screen.getByRole('button', { name: 'Повторить' })).toBeEnabled();
  });

  it('shows missing hardware data explicitly without making up values', async () => {
    render(<App readStatus={async () => ready} readCapabilities={async () => { throw new Error('Не удалось прочитать'); }} />);
    expect(await screen.findByText('Данные о профиле компьютера недоступны.')).toBeInTheDocument();
    expect(screen.queryByLabelText('Профиль компьютера')).not.toBeInTheDocument();
  });
});
