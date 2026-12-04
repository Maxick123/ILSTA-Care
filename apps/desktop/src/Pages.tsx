import type { CoreStatus, RuntimeCapabilities, CrashReport } from '@ilsta/contracts';
import { Activity, AppWindow, ArrowRight, BatteryCharging, ChevronRight, Cloud, Cpu, Download, Fan, FolderClock, Gamepad2, HardDrive, Info, Layers3, LockKeyhole, MemoryStick, Monitor, Search, Settings2, Shield, Sparkles, Wifi, Wrench } from 'lucide-react';
import DigitalPC from './DigitalPC';
import { AuditPage, FeedbackPage } from './InfrastructurePages';
import lucideLicense from './assets/licenses/lucide-react-ISC.txt?raw';
import reactLicense from './assets/licenses/react-MIT.txt?raw';
import tauriMitLicense from './assets/licenses/tauri-MIT.txt?raw';
import tauriApacheLicense from './assets/licenses/tauri-APACHE-2.0.txt?raw';
import { Button, EmptyState, FeatureRow, PageHeader, StatusIndicator, SummaryStrip, Surface } from './design/components';
import { findRouteLabel, findSection } from './navigation';

type Navigate = (route: string) => void;
type Common = { route: string; status: CoreStatus | null; capabilities: RuntimeCapabilities | null; navigate: Navigate };
type SettingsProps = Common & { theme: 'dark' | 'light'; onTheme: (value: 'dark' | 'light') => void; reducedMotion: boolean; onMotion: (value: boolean) => void; crashCollection: boolean; onCrashCollection: (value: boolean) => void; preferencesAvailable: boolean; crashReports: CrashReport[]; crashReportsError: boolean; deletingCrashReport: boolean; onDeleteCrashReport: (id: string) => Promise<void>; onExportCrashReport: (id: string) => Promise<void>; crashExportPath: string };

function profileName(profile: RuntimeCapabilities['profile'] | undefined) {
  return profile ? { lite: 'Lite', balanced: 'Balanced', performance: 'Performance' }[profile] : 'Не определён';
}

function Dashboard({ status, capabilities, navigate }: Common) {
  return <div className="page dashboard-page">
    <div className="dashboard-hero">
      <div className="dashboard-copy">
        <p className="eyebrow">Добро пожаловать в ILSTA Care</p>
        <h1>Ваш компьютер<br /><span> готов к проверке</span></h1>
        <div className="dashboard-state"><span className="dashboard-state__symbol" aria-hidden="true"><Info size={25} strokeWidth={1.8} /></span><span>{status?.state === 'ready' ? 'Локальное ядро активно' : status?.state === 'degraded' ? 'Ядро работает с ограничениями' : 'Состояние ядра пока неизвестно'}</span></div>
        <p className="dashboard-copy__detail">Состояние оборудования ещё не проверено. Начните с диагностики, чтобы получить достоверные данные и рекомендации.</p>
        <div className="dashboard-actions"><Button onClick={() => navigate('diagnostics/quick')}><Activity size={20} /> Открыть диагностику <ArrowRight size={17} /></Button><Button variant="secondary" aria-label="Открыть мой компьютер" onClick={() => navigate('dashboard/computer')}><Settings2 size={20} /></Button></div>
      </div>
      <DigitalPC capabilities={capabilities} onDetails={() => navigate('dashboard/computer')} />
    </div>
    <SummaryStrip items={[
      { label: 'Производительность', value: capabilities ? `Профиль ${profileName(capabilities.profile)}` : 'Нет данных', level: capabilities ? ({ lite: 1, balanced: 2, performance: 3 } as const)[capabilities.profile] : 0, icon: <Cpu size={22} strokeWidth={1.5} />, onClick: () => navigate('repair') },
      { label: 'Накопители', value: 'Нет данных', icon: <HardDrive size={22} strokeWidth={1.5} />, onClick: () => navigate('diagnostics/hardware') },
      { label: 'Температуры', value: 'Нет данных', icon: <Fan size={22} strokeWidth={1.5} />, onClick: () => navigate('diagnostics/hardware') },
      { label: 'Защита', value: 'Нет данных', icon: <Shield size={22} strokeWidth={1.5} />, onClick: () => navigate('settings/security') },
    ]} />
  </div>;
}

function Computer({ capabilities }: Common) {
  return <div className="page computer-page">
    <PageHeader eyebrow="ILSTA Care / Мой компьютер" title="Мой компьютер" description="Интерактивная карта компонентов и их состояния." />
    <DigitalPC capabilities={capabilities} expanded />
    <div className="segmented-bar" role="group" aria-label="Представления компьютера">
      <span className="segmented-bar__selected"><Monitor size={18} /> Компоненты</span><span><Fan size={18} /> Температуры · позже</span><span><Activity size={18} /> Состояние · позже</span>
    </div>
  </div>;
}

function Diagnostics({ route, navigate }: Common) {
  const isResults = route === 'diagnostics/results';
  const pendingDetail: Record<string, string> = {
    'diagnostics/quick': 'Быстрая проверка будет читать только безопасные базовые показатели.',
    'diagnostics/full': 'Полная проверка охватит оборудование, Windows и зависимости программ.',
    'diagnostics/deep': 'Глубокая проверка потребует отдельного предупреждения о времени и нагрузке.',
    'diagnostics/custom': 'Выборочная проверка позволит явно выбрать нужные компоненты.',
    'diagnostics/hardware': 'Данные оборудования появятся после подключения проверенных источников.',
    'diagnostics/windows': 'Состояние Windows появится после подключения системных проверок.',
    'diagnostics/results': 'Результаты будут показаны только после фактического запуска проверки.',
  };
  return <div className="page diagnostics-page">
    <PageHeader eyebrow="Диагностика" title={isResults ? 'Результаты проверок' : route === 'diagnostics' ? 'Диагностика компьютера' : findRouteLabel(route)} description={isResults ? 'Здесь появятся результаты после проведения настоящей проверки.' : 'Проверяйте состояние компьютера по подтверждённым данным.'} />
    <div className="diagnostics-layout"><div className="diagnostic-orb"><div className="diagnostic-orb__ring"><Activity size={42} strokeWidth={1.2} /><strong>Нет данных</strong><small>Проверка не проводилась</small></div></div>
      <div className="diagnostics-copy"><StatusIndicator>Ожидает проверки</StatusIndicator><h2>{isResults ? 'Пока нет результатов' : route === 'diagnostics' ? 'Выберите вид проверки' : findRouteLabel(route)}</h2><p>{pendingDetail[route] ?? 'Аппаратные и системные проверки будут подключены в фазе Diagnostics. До этого приложение не делает выводов о здоровье ПК.'}</p><Surface className="diagnostics-note"><Info size={20} /><span>Сведения о профиле компьютера не являются результатом диагностики.</span></Surface></div></div>
    <div className="choice-grid"><button type="button" onClick={() => navigate('diagnostics/quick')}><Activity size={22} /><strong>Быстрая проверка</strong><small>Интерфейс подготовлен; запуск станет доступен после подключения движка.</small><ChevronRight size={18} /></button><button type="button" onClick={() => navigate('diagnostics/full')}><Layers3 size={22} /><strong>Полная диагностика</strong><small>Подробный анализ оборудования и Windows на следующем этапе.</small><ChevronRight size={18} /></button></div>
  </div>;
}

function Repair({ route, capabilities, navigate }: Common) {
  const performance = route === 'repair';
  return <div className="page repair-page"><PageHeader eyebrow="Ремонт и оптимизация" title={performance ? 'Производительность' : findRouteLabel(route)} description={performance ? 'Понятные показатели и изменения только после измерений.' : 'Безопасные действия начнутся с объяснения и подтверждения.'} />
    {performance ? <><div className="performance-layout"><div className="performance-gauge"><div className="performance-gauge__ring"><span>—</span><small>Оценка появится<br />после диагностики</small></div></div><Surface className="performance-panel"><div className="panel-heading"><Activity size={21} /><h2>Нагрузка в реальном времени</h2><span>Нет данных</span></div><div className="chart-placeholder" aria-label="График будет доступен после подключения мониторинга"><span>Мониторинг не подключён</span></div><div className="metric-row"><span><Cpu size={20} /> CPU <strong>—</strong></span><span><Monitor size={20} /> GPU <strong>—</strong></span><span><MemoryStick size={20} /> RAM <strong>—</strong></span></div></Surface></div><div className="feature-grid"><FeatureRow title="Быстрая оптимизация" detail="Появится после проверки обратимости операций" onClick={() => navigate('repair/recommendations')} /><FeatureRow title="Автозагрузка" detail="Управление запуском приложений" onClick={() => navigate('repair/startup')} /><FeatureRow title="Игровой режим" detail={capabilities?.gaming_priority ? 'Фоновые задачи приостановлены' : 'Настройка для игровых сценариев'} onClick={() => navigate('network/gaming')} /></div></> : <EmptyState icon={<Wrench />} title="Изменения системы пока недоступны" description="На этом этапе нет подтверждённых проблем, рецептов ремонта и механизма отката. Интерфейс не запускает системные команды." />}
  </div>;
}

function Apps({ route, navigate }: Common) {
  const drivers = route === 'apps/drivers';
  return <div className="page apps-page"><PageHeader eyebrow="Приложения и драйверы" title={drivers ? 'Обновление драйверов' : route === 'apps' ? 'Управление приложениями' : findRouteLabel(route)} description={drivers ? 'Только совместимые пакеты из проверенных официальных источников.' : 'Установка, обновление и диагностика программ в одном месте.'} />
    <div className="apps-layout"><div className="apps-sidebar"><button className={route === 'apps' ? 'selected' : ''} type="button" onClick={() => navigate('apps')}><AppWindow size={19} /> Установленные</button><button className={drivers ? 'selected' : ''} type="button" onClick={() => navigate('apps/drivers')}><Cpu size={19} /> Драйверы</button><button type="button" onClick={() => navigate('apps/updates')}><Download size={19} /> Обновления</button><button type="button" onClick={() => navigate('apps/dependencies')}><Layers3 size={19} /> Зависимости</button></div>
      <Surface className="apps-panel"><div className="panel-heading"><div><h2>{drivers ? 'Доступные обновления' : 'Установленные приложения'}</h2><p>{drivers ? 'Проверка ещё не выполнялась' : 'Список пока не получен'}</p></div><label className="search-field"><Search size={18} /><input aria-label={drivers ? 'Поиск драйверов' : 'Поиск приложений'} placeholder="Поиск" disabled /></label></div><EmptyState compact icon={drivers ? <Cpu /> : <AppWindow />} title={drivers ? 'Список драйверов не получен' : 'Каталог приложений не получен'} description={drivers ? 'В фазе App Doctor появятся поиск официальных пакетов, проверка подписи и совместимости.' : 'Инвентаризация установленных программ будет доступна после подключения App Doctor.'} /></Surface></div>
  </div>;
}

function NetworkPage({ route, capabilities }: Common) {
  const gaming = route.startsWith('network/gam');
  return <div className="page network-page"><PageHeader eyebrow="Сеть и игры" title={gaming ? 'Игровой режим' : route === 'network' ? 'Подключение к интернету' : findRouteLabel(route)} description={gaming ? 'Нагрузка фоновых задач учитывается без вмешательства в сторонние процессы.' : 'Состояние сети, скорость и задержка появятся после измерений.'} />
    <div className="network-hero"><div className="network-copy"><StatusIndicator>{gaming ? 'Данные игры недоступны' : 'Сеть не проверялась'}</StatusIndicator><h2>{gaming ? 'Готово к будущей игровой диагностике' : 'Проверьте соединение'}</h2><p>{gaming ? 'Режим в ядре предусмотрен, но управление им из интерфейса будет подключено после проверки безопасности и совместимости.' : 'Сетевой движок ещё не подключён. Мы не показываем неподтверждённые скорость, доступность интернета и состояние маршрутизатора.'}</p><div className="network-stats"><span><Wifi size={19} /> Тип подключения <strong>—</strong></span><span><Download size={19} /> Скорость <strong>—</strong></span><span><Activity size={19} /> Задержка <strong>—</strong></span></div>{gaming && capabilities && <p className="profile-note">Фоновые задачи ядра: {capabilities.gaming_priority ? 'приостановлены' : capabilities.power_saving ? 'приостановлены из-за питания от аккумулятора' : 'работают по профилю'}.</p>}</div><div className={`network-orb ${gaming ? 'network-orb--game' : ''}`} aria-hidden="true">{gaming ? <Gamepad2 size={118} strokeWidth={0.9} /> : <div className="network-orb__sphere"><span /></div>}</div></div>
  </div>;
}

function Assistant({ route }: Common) {
  return <div className="page assistant-page"><div className="assistant-mark" aria-hidden="true"><Sparkles size={72} strokeWidth={1.1} /></div><p className="eyebrow">ИИ-помощник · {route === 'assistant' ? 'Обзор' : findRouteLabel(route)}</p><h1>ILSTA Ассистент</h1><p className="assistant-intro">Диагностика, объяснение проблем и безопасные шаги для вашего ПК.</p><div className="assistant-composer"><textarea aria-label="Сообщение ассистенту" placeholder="Опишите задачу или проблему…" disabled /><div><span>ИИ-помощник появится в фазе AI Intelligence</span><button type="button" disabled aria-label="Отправить сообщение"><ArrowRight size={19} /></button></div></div><div className="assistant-suggestions"><span><Activity size={18} /> Проверить систему</span><span><Wrench size={18} /> Исправить проблему</span><span><Info size={18} /> Объяснить результат</span></div><p className="assistant-disclaimer">Пока нет подключения к модели и диагностическим инструментам. Запросы не отправляются.</p></div>;
}

function Recovery({ route }: Common) {
  const cloud = route.startsWith('recovery/cloud') || route === 'recovery/storage';
  return <div className="page recovery-page"><PageHeader eyebrow={cloud ? 'ILSTA Cloud' : 'Восстановление'} title={cloud ? 'Ваше облачное хранилище' : route === 'recovery' ? 'Восстановление системы' : findRouteLabel(route)} description={cloud ? 'Резервные копии и доступ к ним появятся после подключения облачного сервиса.' : 'Откат, локальные копии и защита данных будут доступны после безопасной проверки.'} /><div className="recovery-hero"><div className="recovery-copy"><StatusIndicator>Функция ещё не подключена</StatusIndicator><h2>{cloud ? 'Облако без вымышленных копий' : 'Сначала сохранность данных'}</h2><p>{cloud ? 'Подписка, объём хранилища и синхронизация не активны. Локальное ядро продолжает работать без интернета.' : 'Точки восстановления и резервные копии будут показаны после чтения фактического состояния. Перед опасным действием потребуется отдельный план и подтверждение.'}</p></div><div className="recovery-object" aria-hidden="true">{cloud ? <Cloud size={160} strokeWidth={0.75} /> : <FolderClock size={160} strokeWidth={0.75} />}</div></div><div className="recovery-bottom"><Surface><h3>{cloud ? 'Хранилище' : 'Точки восстановления'}</h3><p>Нет данных</p></Surface><Surface><h3>{cloud ? 'Последние копии' : 'Локальное резервирование'}</h3><p>Нет данных</p></Surface></div></div>;
}

function PrivacySettings({ crashCollection, onCrashCollection, preferencesAvailable, crashReports, crashReportsError, deletingCrashReport, onDeleteCrashReport, onExportCrashReport, crashExportPath }: SettingsProps) {
  return <div className="page settings-page">
    <PageHeader eyebrow="Настройки" title="Конфиденциальность" description="Сбор сведений о сбоях контролируете только вы." />
    <Surface className="settings-panel">
      <h2>Локальные отчёты о сбоях</h2>
      <div className="setting-row"><span><strong>Сохранять коды аварийного завершения</strong><small>По умолчанию выключено. Записываются только версия приложения, код завершения и время. Без снимков памяти, путей и личных данных. Ничего не отправляется в сеть.</small></span><button className="toggle" type="button" role="switch" aria-checked={crashCollection} aria-label="Сохранять коды аварийного завершения" disabled={!preferencesAvailable} onClick={() => onCrashCollection(!crashCollection)}><span /></button></div>
      <p>{preferencesAvailable ? 'Отзыв согласия останавливает наблюдение; ранее сохранённые локальные отчёты не отправляются.' : 'Локальное хранилище недоступно: сбор отключён.'}</p>
    </Surface>
    <Surface className="settings-panel"><h2>Сохранённые отчёты</h2>
      {crashReportsError && <p role="alert">Не удалось прочитать или удалить отчёт. Повторите после открытия этого раздела.</p>}
      {!crashReportsError && crashReports.length === 0 && <p>Локальных отчётов нет.</p>}
      {crashReports.map((report) => <div className="setting-row" key={report.id}><span><strong>Код {report.exit_code_hex}</strong><small>Версия {report.application_version} · {new Date(report.observed_at_unix_ms).toLocaleString('ru-RU')}</small></span><div className="setting-actions"><button type="button" onClick={() => void onExportCrashReport(report.id)}>Экспортировать</button><button type="button" disabled={deletingCrashReport} onClick={() => { if (window.confirm('Удалить локальный отчёт о сбое? Это действие нельзя отменить.')) void onDeleteCrashReport(report.id); }}>Удалить</button></div></div>)}
      {crashExportPath && <p role="status">Сохранено локально: {crashExportPath}. Отправка не выполнялась.</p>}
    </Surface>
  </div>;
}

function SettingsPage({ route, status, capabilities, theme, onTheme, reducedMotion, onMotion, ...privacy }: SettingsProps) {
  if (route === 'settings/privacy') return <PrivacySettings {...privacy} route={route} status={status} capabilities={capabilities} theme={theme} onTheme={onTheme} reducedMotion={reducedMotion} onMotion={onMotion} />;
  if (route !== 'settings' && route !== 'settings/appearance') {
    const pending: Record<string, string> = {
      'settings/performance': 'Автоматический профиль определяется локальным ядром. Ручная настройка появится после проверки бюджетов ресурсов.',
      'settings/notifications': 'Системные уведомления ещё не подключены. Никакие фоновые уведомления не отправляются.',
      'settings/security': 'Системные изменения требуют плана, отдельного согласия и проверки результата. Сейчас интерфейс только читает состояние ядра.',
      'settings/ai': 'Выбор локальной или облачной модели появится после подключения безопасного AI Gateway.',
      'settings/connectivity': 'Основные функции ядра доступны локально; выбор внешних сервисов появится после проверки региональной доступности.',
    };
    return <div className="page settings-page"><PageHeader eyebrow="Настройки" title={findRouteLabel(route)} description="Параметры будут доступны после подключения соответствующего модуля." /><Surface className="settings-panel"><h2>{findRouteLabel(route)}</h2><p>{pending[route] ?? 'Функция пока недоступна.'}</p>{route === 'settings/performance' && <p>Текущий профиль: {profileName(capabilities?.profile)}.</p>}</Surface></div>;
  }
  return <div className="page settings-page"><PageHeader eyebrow="Настройки" title={route === 'settings' ? 'Общие настройки' : findRouteLabel(route)} description="Настройте внешний вид и посмотрите доступные сведения о приложении." /><Surface className="settings-panel"><h2>Внешний вид</h2><div className="setting-row"><span><strong>Тема интерфейса</strong><small>Графитовая или светлая</small></span><div className="setting-actions"><button type="button" aria-pressed={theme === 'dark'} onClick={() => onTheme('dark')}>Графит</button><button type="button" aria-pressed={theme === 'light'} onClick={() => onTheme('light')}>Светлая</button></div></div><div className="setting-row"><span><strong>Уменьшить анимацию</strong><small>Отключает декоративные переходы</small></span><button className="toggle" type="button" role="switch" aria-checked={reducedMotion} aria-label="Уменьшить анимацию" onClick={() => onMotion(!reducedMotion)}><span /></button></div></Surface><Surface className="settings-panel"><h2>Локальное ядро</h2><div className="setting-row"><span><strong>Версия</strong><small>Версия установленного приложения</small></span><span>{status?.version ?? __APP_VERSION__}</span></div><div className="setting-row"><span><strong>Состояние</strong><small>Ответ локального Core Runtime</small></span><StatusIndicator tone={status?.state === 'ready' ? 'success' : 'neutral'}>{status?.state === 'ready' ? 'Работает' : status?.state === 'degraded' ? 'Ограничено' : 'Нет ответа'}</StatusIndicator></div><div className="setting-row"><span><strong>Профиль производительности</strong><small>Автоматически выбран ядром</small></span><span>{profileName(capabilities?.profile)}</span></div><div className="setting-row"><span><strong>Питание</strong><small>Данные Windows, если доступны</small></span><span>{capabilities ? (capabilities.power_saving ? <><BatteryCharging size={17} /> Экономия</> : 'Обычный режим') : 'Нет данных'}</span></div></Surface><Surface className="settings-panel settings-panel--notice"><LockKeyhole size={22} /><p>Системные изменения и отправка данных не выполняются этим интерфейсом. Для будущих операций потребуются отдельные проверки и согласие.</p></Surface></div>;
}

function AboutPage({ status }: Common) {
  return <div className="page settings-page">
    <PageHeader eyebrow="Настройки" title="О программе" description="Версия приложения и условия использования визуальных компонентов." />
    <Surface className="settings-panel"><h2>ILSTA Care</h2><p>Версия: {status?.version ?? __APP_VERSION__}. Основные функции работают локально.</p></Surface>
    <Surface className="settings-panel"><h2>Уведомления о сторонних компонентах</h2><p>ILSTA Care включает React, Tauri API и иконки Lucide. Уведомления также доступны в исходном пакете приложения.</p><h3>React и React DOM · MIT</h3><pre className="license-text">{reactLicense}</pre><h3>Tauri · MIT или Apache 2.0</h3><pre className="license-text">{tauriMitLicense}</pre><pre className="license-text">{tauriApacheLicense}</pre><h3>Lucide · ISC, производные Feather · MIT</h3><pre className="license-text">{lucideLicense}</pre></Surface>
  </div>;
}

export function PageContent(props: SettingsProps) {
  if (props.route === 'settings/history') return <AuditPage />;
  if (props.route === 'settings/feedback') return <FeedbackPage />;
  const section = findSection(props.route).id;
  if (props.route === 'dashboard/computer') return <Computer {...props} />;
  if (section === 'dashboard') return <Dashboard {...props} />;
  if (section === 'diagnostics') return <Diagnostics {...props} />;
  if (section === 'repair') return <Repair {...props} />;
  if (section === 'apps') return <Apps {...props} />;
  if (section === 'network') return <NetworkPage {...props} />;
  if (section === 'assistant') return <Assistant {...props} />;
  if (section === 'recovery') return <Recovery {...props} />;
  if (props.route === 'settings/about') return <AboutPage {...props} />;
  return <SettingsPage {...props} />;
}
