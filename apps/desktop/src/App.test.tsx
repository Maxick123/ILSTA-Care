import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { isCoreStatus, isRuntimeCapabilities, isPreferencesResponse, isCrashReportsResponse, isFeedbackPreviewResponse, isFeedbackResponse, isAuditResponse, type CoreStatus } from '@ilsta/contracts';
import App from './App';

const ready: CoreStatus = {
  contract_version: 1, state: 'ready', version: '0.0.6', modules_running: 0, modules_unavailable: 0,
  tasks_running: 0, tasks_queued: 0, tasks_completed: 0, events_dropped: 0, errors_total: 0,
};
const readCapabilities = async () => ({
  contract_version: 1,
  logical_cpus: 12, physical_memory_bytes: null, gpu_memory_bytes: null,
  profile: 'balanced' as const, gaming_priority: false, power_saving: false, background_poll_seconds: 15,
  background_cpu_percent_target: 1, task_memory_budget_bytes: 100_000_000,
});

beforeEach(() => { window.location.hash = ''; window.localStorage.clear(); });

describe('desktop design shell and core boundary', () => {
  it('rejects forged feedback and audit IPC records', () => {
    const report = { id: '00000000-0000-0000-0000-000000000001', created_at_unix_ms: 10, summary: 'Ошибка', description: 'Подробности', attachment: null };
    expect(isFeedbackResponse({ contract_version: 1, reports: [report], queued_ids: [] })).toBe(true);
    expect(isFeedbackResponse({ contract_version: 2, reports: [report], queued_ids: [] })).toBe(false);
    expect(isFeedbackResponse({ contract_version: 1, reports: [{ ...report, id: '../state.json' }], queued_ids: [] })).toBe(false);
    expect(isFeedbackPreviewResponse({ contract_version: 1, preview: { draft: report, redacted: true } })).toBe(true);
    expect(isAuditResponse({ contract_version: 1, entries: [{ sequence: 1, action: 'save_feedback', outcome: 'allowed', occurred_at_unix_ms: 10 }] })).toBe(true);
    expect(isAuditResponse({ contract_version: 1, entries: [{ sequence: 1, action: 123, outcome: 'allowed', occurred_at_unix_ms: 10 }] })).toBe(false);
  });
  it('rejects forged crash report IDs and future report contracts', () => {
    const report = { id: 'report-12345-12.json', application_version: '0.0.6', exit_code_hex: 'C0000005', observed_at_unix_ms: 100 };
    expect(isCrashReportsResponse({ contract_version: 1, reports: [report] })).toBe(true);
    expect(isCrashReportsResponse({ contract_version: 2, reports: [report] })).toBe(false);
    expect(isCrashReportsResponse({ contract_version: 1, reports: [{ ...report, id: '../state.json' }] })).toBe(false);
    expect(isCrashReportsResponse({ contract_version: 1, reports: [{ ...report, exit_code_hex: 'SECRET' }] })).toBe(false);
  });
  it('rejects malformed or incompatible persisted preferences', () => {
    const saved = { contract_version: 1, preferences: {
      theme: 'dark', detail: 'simple', transparency: true, animations: false,
      scale_percent: 100, language: 'ru', crash_collection: false,
    } };
    expect(isPreferencesResponse(saved)).toBe(true);
    expect(isPreferencesResponse({ ...saved, contract_version: 2 })).toBe(false);
    expect(isPreferencesResponse({ ...saved, preferences: { ...saved.preferences, scale_percent: 0 } })).toBe(false);
    expect(isPreferencesResponse({ ...saved, preferences: { ...saved.preferences, language: 'custom<script>' } })).toBe(false);
    expect(isPreferencesResponse({ ...saved, preferences: { ...saved.preferences, crash_collection: 'yes' } })).toBe(false);
    expect(isPreferencesResponse({ ...saved, preferences: { ...saved.preferences, performance_profile: 'turbo' } })).toBe(false);
    expect(isPreferencesResponse({ ...saved, preferences: { ...saved.preferences, performance_profile: 'lite' } })).toBe(true);
  });
  it('rejects forged or incomplete IPC responses', () => {
    expect(isCoreStatus(ready)).toBe(true);
    expect(isCoreStatus({ ...ready, contract_version: 2 })).toBe(false);
    expect(isCoreStatus({ ...ready, tasks_completed: -1 })).toBe(false);
    const capabilities = {
      contract_version: 1, logical_cpus: 12, physical_memory_bytes: 16_000_000_000, gpu_memory_bytes: null,
      profile: 'balanced', gaming_priority: false, power_saving: false, background_poll_seconds: 15,
      background_cpu_percent_target: 1, task_memory_budget_bytes: 100_000_000,
    };
    expect(isRuntimeCapabilities(capabilities)).toBe(true);
    expect(isRuntimeCapabilities({ ...capabilities, gpu_memory_bytes: '8 GiB' })).toBe(false);
    expect(isRuntimeCapabilities({ ...capabilities, contract_version: 2 })).toBe(false);
  });

  it('shows a neutral hardware state while reading the real core and profile', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    expect(await screen.findByText('Ядро работает · версия 0.0.6')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: /Ваш компьютер/ })).toHaveTextContent('готов к проверке');
    expect(screen.getByText('Состояние оборудования ещё не проверено. Начните с диагностики, чтобы получить достоверные данные и рекомендации.')).toBeInTheDocument();
    expect(screen.getByText('Профиль Balanced')).toBeInTheDocument();
    expect(screen.queryByText('92%')).not.toBeInTheDocument();
  });

  it('navigates to diagnostics and keeps planned operations visibly unavailable', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    fireEvent.click(screen.getByRole('button', { name: /Открыть диагностику/ }));
    expect(screen.getByRole('heading', { name: 'Быстрая проверка', level: 1 })).toBeInTheDocument();
    expect(screen.getByText('Проверка не проводилась')).toBeInTheDocument();
    expect(window.location.hash).toBe('#/diagnostics/quick');
  });

  it('opens a component inspector without invented measurements', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    fireEvent.click(screen.getByRole('button', { name: 'Посмотреть: Видеокарта' }));
    expect(screen.getByRole('region', { name: 'Сведения: Видеокарта' })).toHaveTextContent('Данные не получены');
    expect(screen.queryByText('56 °C')).not.toBeInTheDocument();
    expect(screen.getByAltText('Концептуальное изображение системного блока. Реальный состав компьютера ещё не определён.')).toBeInTheDocument();
  });

  it('uses the lightweight schematic for a Lite device', async () => {
    const liteCapabilities = async () => ({ ...await readCapabilities(), profile: 'lite' as const });
    render(<App readStatus={async () => ready} readCapabilities={liteCapabilities} />);
    await screen.findByText('Профиль Lite');
    expect(screen.queryByAltText(/Иллюстрация настольного ПК/)).not.toBeInTheDocument();
    expect(screen.getByLabelText('Схема типового ПК')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Посмотреть: Процессор' }));
    expect(screen.getByRole('region', { name: 'Сведения: Процессор' })).toHaveTextContent('Логических потоков CPU по данным ОС: 12');
  });

  it('keeps navigation usable when the core call fails', async () => {
    render(<App readStatus={async () => { throw new Error('Нет соединения'); }} readCapabilities={readCapabilities} />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Нет соединения');
    expect(screen.getByRole('button', { name: 'Повторить' })).toBeEnabled();
    fireEvent.click(screen.getByRole('button', { name: 'Настройки' }));
    expect(screen.getByRole('heading', { name: 'Общие', level: 1 })).toBeInTheDocument();
  });

  it('reports unavailable capabilities and supports the light theme', async () => {
    render(<App readStatus={async () => ready} readCapabilities={async () => { throw new Error('Недоступно'); }} />);
    expect(await screen.findByText('Данные о профиле компьютера недоступны.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Настройки' }));
    fireEvent.click(screen.getByRole('button', { name: 'Внешний вид' }));
    fireEvent.click(screen.getByRole('button', { name: 'Светлая' }));
    expect(window.localStorage.getItem('ilsta.theme')).toBe('light');
    expect(screen.getByRole('button', { name: 'Светлая' })).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(screen.getByRole('switch', { name: 'Уменьшить анимацию' }));
    expect(screen.getByRole('switch', { name: 'Уменьшить анимацию' })).toHaveAttribute('aria-checked', 'true');
    expect(window.localStorage.getItem('ilsta.reduce-motion')).toBe('true');
  });

  it('ships icon license notices in the About page', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    fireEvent.click(screen.getByRole('button', { name: 'Настройки' }));
    fireEvent.click(screen.getByRole('button', { name: 'О программе' }));
    expect(screen.getByRole('heading', { name: 'Уведомления о сторонних компонентах' })).toBeInTheDocument();
    expect(screen.getByText(/Copyright \(c\) 2026 Lucide Icons and Contributors/)).toBeInTheDocument();
  });

  it('keeps section title in the topbar and only subsections in the horizontal navigation', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    const subnav = screen.getByRole('navigation', { name: 'Подразделы: Главная' });
    expect(within(subnav).queryByText('Главная')).not.toBeInTheDocument();
    expect(within(subnav).getByRole('button', { name: 'Обзор' })).toHaveAttribute('aria-current', 'page');
    fireEvent.click(screen.getByRole('button', { name: 'Восстановление и облако' }));
    const recoveryNav = screen.getByRole('navigation', { name: 'Подразделы: Восстановление и облако' });
    expect(within(recoveryNav).queryByText('Восстановление и облако')).not.toBeInTheDocument();
    fireEvent.click(within(recoveryNav).getByRole('button', { name: 'Переустановка Windows' }));
    expect(within(recoveryNav).getByRole('button', { name: 'Переустановка Windows' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('heading', { name: 'Переустановка Windows', level: 1 })).toBeInTheDocument();
    expect(screen.getAllByText(/Подготовка безопасной переустановки Windows/).length).toBeGreaterThan(0);
  });

  it('opens the four matching destinations from the dashboard summary', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    const cases = [
      ['Производительность', '#/repair'],
      ['Накопители', '#/diagnostics/storage'],
      ['Температуры', '#/diagnostics/temperatures'],
      ['Защита', '#/settings/security'],
    ];
    for (const [label, hash] of cases) {
      fireEvent.click(within(screen.getByLabelText('Сводка по компьютеру')).getByRole('button', { name: new RegExp(label) }));
      expect(window.location.hash).toBe(hash);
      fireEvent.click(screen.getByRole('button', { name: 'Главная' }));
    }
  });

  it('separates General from Appearance settings', async () => {
    render(<App readStatus={async () => ready} readCapabilities={readCapabilities} />);
    await screen.findByText('Профиль Balanced');
    fireEvent.click(screen.getByRole('button', { name: 'Настройки' }));
    expect(screen.getByText('Запуск приложения')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Светлая' })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Внешний вид' }));
    expect(screen.getByRole('heading', { name: 'Внешний вид', level: 1 })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Светлая' })).toBeEnabled();
    expect(screen.queryByText('Запуск приложения')).not.toBeInTheDocument();
  });
});
