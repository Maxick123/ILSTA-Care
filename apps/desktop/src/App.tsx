import { useCallback, useEffect, useState } from 'react';
import type { CoreStatus } from '@ilsta/contracts';
import { readCoreStatus } from './coreBridge';
import './styles.css';

type ViewState =
  | { phase: 'loading' }
  | { phase: 'ready'; status: CoreStatus }
  | { phase: 'error'; message: string };

type AppProps = { readStatus?: () => Promise<CoreStatus> };

export default function App({ readStatus = readCoreStatus }: AppProps) {
  const [view, setView] = useState<ViewState>({ phase: 'loading' });

  const refresh = useCallback(async () => {
    setView({ phase: 'loading' });
    try {
      const status = await readStatus();
      if (status.state === 'stopping' || status.state === 'stopped') {
        throw new Error('Ядро завершает работу.');
      }
      setView({ phase: 'ready', status });
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setView({ phase: 'error', message });
    }
  }, [readStatus]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return (
    <main className="app-shell">
      <header className="header">
        <div className="brand-mark" aria-hidden="true">I</div>
        <div>
          <p className="eyebrow">01 Foundation</p>
          <h1>ILSTA Care</h1>
        </div>
        <span className="version">Версия {__APP_VERSION__}</span>
      </header>

      <section className="status-panel" aria-labelledby="status-heading">
        <p className="eyebrow">Рабочее окружение</p>
        <h2 id="status-heading">Состояние ядра</h2>
        {view.phase === 'loading' && <p role="status">Подключение к локальному ядру…</p>}
        {view.phase === 'ready' && (
          <>
            <p role="status" className={view.status.state === 'ready' ? 'healthy' : 'warning'}>
              {view.status.state === 'ready' && `Ядро работает · версия ${view.status.version}`}
              {view.status.state === 'degraded' && `Ядро работает с ограничениями · версия ${view.status.version}`}
              {view.status.state === 'starting' && 'Ядро запускается…'}
            </p>
            <p className="note">
              Модулей запущено: {view.status.modules_running} · Активных задач: {view.status.tasks_running} ·
              Завершено задач: {view.status.tasks_completed}
            </p>
            {view.status.events_dropped > 0 && (
              <p className="warning">Пропущено оперативных событий: {view.status.events_dropped}</p>
            )}
          </>
        )}
        {view.phase === 'error' && (
          <div role="alert" className="error">
            <p>Не удалось получить ответ от ядра: {view.message}</p>
            <button type="button" onClick={() => void refresh()}>Повторить</button>
          </div>
        )}
        <p className="note">
          Ядро работает локально. Диагностика и системные действия появятся на следующих этапах.
        </p>
      </section>
    </main>
  );
}
