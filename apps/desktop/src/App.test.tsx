import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { CoreStatus } from '@ilsta/contracts';
import App from './App';

const ready: CoreStatus = {
  state: 'ready', version: '0.0.4', modules_running: 0, modules_unavailable: 0,
  tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0,
};

describe('desktop core status', () => {
  it('shows the version returned by the Rust core', async () => {
    render(<App readStatus={async () => ready} />);
    expect(await screen.findByText('Ядро работает · версия 0.0.4')).toBeInTheDocument();
    expect(screen.getByText(/Модулей запущено: 0/)).toBeInTheDocument();
  });

  it('shows degraded status without claiming full health', async () => {
    render(<App readStatus={async () => ({ ...ready, state: 'degraded', modules_unavailable: 1 })} />);
    expect(await screen.findByText('Ядро работает с ограничениями · версия 0.0.4')).toBeInTheDocument();
  });

  it('keeps the interface usable when the core call fails', async () => {
    const readStatus = async () => { throw new Error('Нет соединения'); };
    render(<App readStatus={readStatus} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Нет соединения');
    expect(screen.getByRole('button', { name: 'Повторить' })).toBeEnabled();
  });
});
