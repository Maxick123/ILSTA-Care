import { useCallback, useEffect, useRef, useState } from 'react';
import type { CoreStatus, RuntimeCapabilities, UserPreferences, CrashReport } from '@ilsta/contracts';
import { Bell, ChevronLeft, Menu, Settings2, UserRound, X } from 'lucide-react';
import { readCoreStatus, readRuntimeCapabilities, readPreferences, writePreferences, setRuntimeProfile, readCrashReports, deleteCrashReport, exportCrashReport } from './coreBridge';
import { PageContent } from './Pages';
import { findSection, isKnownRoute, sections, type SectionDefinition } from './navigation';
import './design/tokens.css';
import './styles.css';
import './responsive.css';
import './design/materials.css';
import './design/recovery-network.css';

type AppProps = {
  readStatus?: () => Promise<CoreStatus>;
  readCapabilities?: () => Promise<RuntimeCapabilities>;
};

function initialRoute(): string {
  let route: string;
  try {
    route = decodeURIComponent(window.location.hash.replace(/^#\/?/, ''));
  } catch {
    route = '';
  }
  return isKnownRoute(route) ? route : 'dashboard';
}

function initialTheme(): 'dark' | 'light' {
  try { return window.localStorage.getItem('ilsta.theme') === 'light' ? 'light' : 'dark'; } catch { return 'dark'; }
}

function initialMotion(): boolean {
  try { return window.localStorage.getItem('ilsta.reduce-motion') === 'true'; } catch { return false; }
}

function Sidebar({ active, expanded, onExpand, navigate }: { active: SectionDefinition; expanded: boolean; onExpand: () => void; navigate: (route: string) => void }) {
  return <aside className={`sidebar ${expanded ? 'sidebar--expanded' : ''}`} aria-label="Основная навигация">
    <div className="sidebar__top"><button type="button" className="sidebar__brand" aria-label="ILSTA Care — главная" onClick={() => navigate('dashboard')}><span className="ilsta-mark" aria-hidden="true"><i /><i /></span>{expanded && <strong>ILSTA Care</strong>}</button><button type="button" className="sidebar__expand" onClick={onExpand} aria-label={expanded ? 'Свернуть навигацию' : 'Развернуть навигацию'} aria-expanded={expanded}>{expanded ? <ChevronLeft size={17} /> : <Menu size={17} />}</button></div>
    <nav className="sidebar__nav" aria-label="Разделы">
      {sections.filter((section) => section.id !== 'settings').map((section) => <button
        key={section.id} type="button" title={section.title} className={`nav-item ${active.id === section.id ? 'nav-item--active' : ''}`}
        aria-label={section.title} aria-current={active.id === section.id ? 'page' : undefined}
        onClick={() => navigate(section.id)}><section.icon size={22} strokeWidth={1.7} aria-hidden="true" />{expanded && <span>{section.title}</span>}</button>)}
    </nav>
    <div className="sidebar__bottom"><button type="button" title="Настройки" className={`nav-item ${active.id === 'settings' ? 'nav-item--active' : ''}`} aria-label="Настройки" aria-current={active.id === 'settings' ? 'page' : undefined} onClick={() => navigate('settings')}><Settings2 size={22} strokeWidth={1.7} aria-hidden="true" />{expanded && <span>Настройки</span>}</button></div>
  </aside>;
}

export default function App({ readStatus = readCoreStatus, readCapabilities = readRuntimeCapabilities }: AppProps) {
  const [route, setRoute] = useState(initialRoute);
  const [status, setStatus] = useState<CoreStatus | null>(null);
  const [capabilities, setCapabilities] = useState<RuntimeCapabilities | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [capabilityError, setCapabilityError] = useState(false);
  const [loading, setLoading] = useState(true);
  const [expanded, setExpanded] = useState(false);
  const [theme, setTheme] = useState(initialTheme);
  const [reducedMotion, setReducedMotion] = useState(initialMotion);
  const [preferencesError, setPreferencesError] = useState(false);
  const [preferencesAvailable, setPreferencesAvailable] = useState(false);
  const [crashCollection, setCrashCollection] = useState(false);
  const [profileSelection, setProfileSelection] = useState<NonNullable<UserPreferences['performance_profile']>>('auto');
  const [profilePending, setProfilePending] = useState(false);
  const [profileError, setProfileError] = useState(false);
  const [crashReports, setCrashReports] = useState<CrashReport[]>([]);
  const [crashReportsError, setCrashReportsError] = useState(false);
  const [deletingCrashReport, setDeletingCrashReport] = useState(false);
  const [crashExportPath, setCrashExportPath] = useState('');
  const preferencesRef = useRef<UserPreferences>({
    theme: initialTheme(), detail: 'simple', transparency: true,
    animations: !initialMotion(), scale_percent: 100, language: 'ru', crash_collection: false, performance_profile: 'auto',
  });
  const preferencesTouched = useRef(false);
  const writeQueue = useRef<Promise<void>>(Promise.resolve());
  const [popover, setPopover] = useState<'notifications' | 'profile' | null>(null);
  const popoverCloseRef = useRef<HTMLButtonElement>(null);
  const popoverTriggerRef = useRef<HTMLButtonElement | null>(null);
  const subnavRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (!popover) return;
    popoverCloseRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setPopover(null);
        popoverTriggerRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [popover]);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    setCapabilityError(false);
    try {
      const response = await readStatus();
      if (response.state === 'stopping' || response.state === 'stopped') throw new Error('Ядро завершает работу.');
      setStatus(response);
      try { setCapabilities(await readCapabilities()); } catch { setCapabilities(null); setCapabilityError(true); }
    } catch (cause) {
      setStatus(null);
      setCapabilities(null);
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally { setLoading(false); }
  }, [readStatus, readCapabilities]);

  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    if (!('__TAURI_INTERNALS__' in window)) return;
    let active = true;
    void readPreferences().then((saved) => {
      if (!active) return;
      setPreferencesAvailable(true);
      setCrashCollection(saved.crash_collection);
      setProfileSelection(saved.performance_profile ?? 'auto');
      if (preferencesTouched.current) return;
      preferencesRef.current = saved;
      setTheme(saved.theme === 'light' ? 'light' : 'dark');
      setReducedMotion(!saved.animations);
    }).catch(() => { if (active) setPreferencesError(true); });
    return () => { active = false; };
  }, []);
  useEffect(() => {
    const sync = () => setRoute(initialRoute());
    window.addEventListener('hashchange', sync);
    return () => window.removeEventListener('hashchange', sync);
  }, []);
  useEffect(() => {
    if (route !== 'settings/privacy' || !preferencesAvailable) return;
    let active = true;
    void readCrashReports().then((items) => {
      if (active) { setCrashReports(items); setCrashReportsError(false); }
    }).catch(() => { if (active) setCrashReportsError(true); });
    return () => { active = false; };
  }, [route, preferencesAvailable]);

  const navigate = (next: string) => {
    if (!isKnownRoute(next)) return;
    setRoute(next);
    setPopover(null);
    window.location.hash = `/${next}`;
    const scroller = document.querySelector<HTMLElement>('.content-scroll');
    if (typeof scroller?.scrollTo === 'function') scroller.scrollTo({ top: 0, behavior: 'auto' });
  };
  const persist = (patch: Partial<UserPreferences>) => {
    if (!('__TAURI_INTERNALS__' in window)) {
      preferencesTouched.current = true;
      preferencesRef.current = { ...preferencesRef.current, ...patch };
      return;
    }
    if (!preferencesAvailable) {
      setPreferencesError(true);
      return;
    }
    preferencesTouched.current = true;
    writeQueue.current = writeQueue.current.then(async () => {
      const next = { ...preferencesRef.current, ...patch };
      await writePreferences(next);
      preferencesRef.current = next;
      setPreferencesError(false);
    }).catch(() => { setPreferencesError(true); });
  };
  const changeTheme = (next: 'dark' | 'light') => {
    setTheme(next);
    try { window.localStorage.setItem('ilsta.theme', next); } catch { /* non-persistent fallback */ }
    persist({ theme: next });
  };
  const changeMotion = (next: boolean) => {
    setReducedMotion(next);
    try { window.localStorage.setItem('ilsta.reduce-motion', String(next)); } catch { /* non-persistent fallback */ }
    persist({ animations: !next });
  };
  const changeCrashCollection = (next: boolean) => {
    if (!preferencesAvailable) return;
    preferencesTouched.current = true;
    writeQueue.current = writeQueue.current.then(async () => {
      const updated = { ...preferencesRef.current, crash_collection: next };
      await writePreferences(updated);
      preferencesRef.current = updated;
      setCrashCollection(next);
      setPreferencesError(false);
    }).catch(() => { setPreferencesError(true); });
  };
  const changeProfile = (next: NonNullable<UserPreferences['performance_profile']>) => {
    if (!preferencesAvailable || profilePending) return;
    setProfilePending(true);
    setProfileError(false);
    writeQueue.current = writeQueue.current.then(async () => {
      const applied = await setRuntimeProfile(next);
      preferencesRef.current = { ...preferencesRef.current, performance_profile: next };
      setProfileSelection(next);
      setCapabilities(applied);
    }).catch(() => { setProfileError(true); }).finally(() => { setProfilePending(false); });
  };
  const removeCrashReport = async (id: string) => {
    if (deletingCrashReport) return;
    setDeletingCrashReport(true);
    try {
      await deleteCrashReport(id);
      setCrashReports((items) => items.filter((entry) => entry.id !== id));
      setCrashReportsError(false);
    } catch { setCrashReportsError(true); }
    finally { setDeletingCrashReport(false); }
  };
  const exportLocalCrashReport = async (id: string) => {
    setCrashExportPath('');
    try { setCrashExportPath(await exportCrashReport(id)); }
    catch { setCrashReportsError(true); }
  };
  const active = findSection(route);

  useEffect(() => {
    const nav = subnavRef.current;
    const selected = nav?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!nav || !selected) return;
    const navRect = nav.getBoundingClientRect();
    const selectedRect = selected.getBoundingClientRect();
    if (selectedRect.left < navRect.left) nav.scrollLeft += selectedRect.left - navRect.left;
    if (selectedRect.right > navRect.right) nav.scrollLeft += selectedRect.right - navRect.right;
  }, [route]);

  return <div className="app-shell" data-theme={theme} data-motion={reducedMotion || capabilities?.profile === 'lite' ? 'reduced' : 'normal'} data-user-motion={reducedMotion ? 'reduced' : 'normal'} data-profile={capabilities?.profile ?? 'unknown'}>
    <Sidebar active={active} expanded={expanded} onExpand={() => setExpanded(!expanded)} navigate={navigate} />
    <div className="workspace"><header className="app-topbar"><div className="app-topbar__identity"><span className="app-topbar__brand">ILSTA Care</span><span className="app-topbar__divider" /><span className="app-topbar__section">{active.title}</span></div><div className="app-topbar__right"><span className="app-topbar__version">Версия приложения {__APP_VERSION__}{status ? ` · ядро ${status.version}` : ''}</span><button className="topbar-icon" type="button" aria-label="Уведомления" aria-expanded={popover === 'notifications'} onClick={(event) => { popoverTriggerRef.current = event.currentTarget; setPopover(popover === 'notifications' ? null : 'notifications'); }}><Bell size={19} strokeWidth={1.7} /></button><button className="topbar-icon" type="button" aria-label="Профиль" aria-expanded={popover === 'profile'} onClick={(event) => { popoverTriggerRef.current = event.currentTarget; setPopover(popover === 'profile' ? null : 'profile'); }}><UserRound size={19} strokeWidth={1.7} /></button></div>
      {popover && <div className="topbar-popover" role="dialog" aria-modal="false" aria-label={popover === 'notifications' ? 'Уведомления' : 'Профиль'}><div className="topbar-popover__head"><strong>{popover === 'notifications' ? 'Уведомления' : 'Профиль'}</strong><button ref={popoverCloseRef} className="icon-button" type="button" aria-label="Закрыть" onClick={() => { setPopover(null); popoverTriggerRef.current?.focus(); }}><X size={15} /></button></div><p>{popover === 'notifications' ? 'Системных уведомлений пока нет.' : 'Учётная запись пока не подключена. Основные функции будут доступны локально.'}</p></div>}
    </header>
    <div className="content-scroll"><div className="content-inner">
      {active.routes.length > 1 && <nav ref={subnavRef} className="subnav" aria-label={`Подразделы: ${active.title}`}>{active.routes.map((item) => <button type="button" key={item.id} onClick={() => navigate(item.id)} aria-current={route === item.id ? 'page' : undefined} className={route === item.id ? 'subnav__active' : ''}>{item.label}</button>)}</nav>}
      {error && <div role="alert" className="runtime-banner runtime-banner--error"><span>Не удалось получить ответ от ядра: {error}</span><button type="button" onClick={() => void refresh()}>Повторить</button></div>}
      {capabilityError && !error && <div role="status" className="runtime-banner"><span>Данные о профиле компьютера недоступны.</span><button type="button" onClick={() => void refresh()}>Повторить</button></div>}
      {preferencesError && <div role="status" className="runtime-banner"><span>Локальное хранилище настроек недоступно. Изменения пока хранятся только в профиле окна.</span></div>}
      {loading && !status && !error && <p role="status" className="runtime-loading">Подключение к локальному ядру…</p>}
      {status && <span className="sr-only" role="status">{status.state === 'ready' ? `Ядро работает · версия ${status.version}` : status.state === 'degraded' ? `Ядро работает с ограничениями · версия ${status.version}` : 'Ядро запускается…'}</span>}
      <PageContent route={route} status={status} capabilities={capabilities} navigate={navigate} theme={theme} onTheme={changeTheme} reducedMotion={reducedMotion} onMotion={changeMotion} crashCollection={crashCollection} onCrashCollection={changeCrashCollection} preferencesAvailable={preferencesAvailable} profileSelection={profileSelection} profilePending={profilePending} profileError={profileError} onProfile={changeProfile} crashReports={crashReports} crashReportsError={crashReportsError} deletingCrashReport={deletingCrashReport} onDeleteCrashReport={removeCrashReport} onExportCrashReport={exportLocalCrashReport} crashExportPath={crashExportPath} />
    </div></div></div>
  </div>;
}
