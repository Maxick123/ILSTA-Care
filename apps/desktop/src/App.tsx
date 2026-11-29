import { useCallback, useEffect, useState } from 'react';
import type { CoreStatus, RuntimeCapabilities } from '@ilsta/contracts';
import { readCoreStatus, readRuntimeCapabilities } from './coreBridge';
import './styles.css';

type ViewState =
  | { phase: 'loading' }
  | { phase: 'ready'; status: CoreStatus }
  | { phase: 'error'; message: string };

type AppProps = {
  readStatus?: () => Promise<CoreStatus>;
  readCapabilities?: () => Promise<RuntimeCapabilities>;
};

export default function App({ readStatus = readCoreStatus, readCapabilities = readRuntimeCapabilities }: AppProps) {
  const [view, setView] = useState<ViewState>({ phase: 'loading' });
  const [capabilities, setCapabilities] = useState<RuntimeCapabilities | null>(null);
  const [capabilityError, setCapabilityError] = useState(false);

  const refresh = useCallback(async () => {
    setView({ phase: 'loading' });
    setCapabilityError(false);
    try {
      const status = await readStatus();
      if (status.state === 'stopping' || status.state === 'stopped') {
        throw new Error('Ядро завершает работу.');
      }
      setView({ phase: 'ready', status });
      try {
        setCapabilities(await readCapabilities());
      } catch {
        setCapabilities(null);
        setCapabilityError(true);
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setView({ phase: 'error', message });
    }
  }, [readStatus, readCapabilities]);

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
            {capabilities && (
              <p className="note" aria-label="Профиль компьютера">
                Профиль: {{ lite: 'Lite', balanced: 'Balanced', performance: 'Performance' }[capabilities.profile]}
                {' · '}Потоки CPU: {capabilities.logical_cpus}
                {' · '}RAM: {capabilities.physical_memory_bytes === null
                  ? 'не определена' : `${(capabilities.physical_memory_bytes / 1_073_741_824).toFixed(1)} ГиБ`}
                {' · '}GPU: {capabilities.gpu_memory_bytes === null ? 'данные пока недоступны' : `${(capabilities.gpu_memory_bytes / 1_073_741_824).toFixed(1)} ГиБ`}
                {' · '}Фон: {capabilities.gaming_priority ? 'приостановлен (игра)' : capabilities.power_saving ? 'приостановлен (аккумулятор)' : 'активен'}
                {' · '}Интервал: {capabilities.background_poll_seconds} с
              </p>
            )}
            {capabilityError && <p className="warning" role="status">Данные о профиле компьютера недоступны.</p>}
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
