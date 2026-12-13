import { useCallback, useEffect, useRef, useState } from 'react';
import type { CoreStatus, RuntimeCapabilities, UserPreferences, CrashReport } from '@ilsta/contracts';
import { Bell, ChevronLeft, ChevronRight, Menu, Settings2, UserRound, X } from 'lucide-react';
import { readCoreStatus, readRuntimeCapabilities, readPreferences, writePreferences, setRuntimeProfile, readCrashReports, deleteCrashReport, exportCrashReport } from './coreBridge';
import { PageContent } from './Pages';
import { findSection, isKnownRoute, sections, type SectionDefinition } from './navigation';
import './design/tokens.css';
import './styles.css';
import './responsive.css';
import './design/materials.css';
import './design/recovery-network.css';
import './design/layout.css';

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

function preferencesFailure(cause: unknown): string {
  const reason = cause instanceof Error ? cause.message : String(cause);
  if (reason.includes('in use by another')) return 'Другое окно ILSTA Care использует хранилище. Закройте его и повторите попытку.';
  if (reason.includes('directory is unavailable')) return 'Каталог локальных данных недоступен. Проверьте права пользователя и повторите попытку.';
  if (reason.includes('opened safely')) return 'Не удалось безопасно прочитать файлы настроек. Существующие данные не изменены.';
  return 'Не удалось получить настройки от локального ядра. Повторите попытку.';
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

function SectionNavigation({ active, route, navigate }: { active: SectionDefinition; route: string; navigate: (route: string) => void }) {
  const navRef = useRef<HTMLElement>(null);
  const [edges, setEdges] = useState({ overflow: false, left: false, right: false });
  const measure = useCallback(() => {
    const nav = navRef.current;
    if (!nav) return;
    setEdges({
      overflow: nav.scrollWidth > nav.clientWidth + 2,
      left: nav.scrollLeft > 2,
      right: nav.scrollLeft + nav.clientWidth < nav.scrollWidth - 2,
    });
  }, []);
  useEffect(() => {
    const nav = navRef.current;
    if (!nav) return;
    const selected = nav.querySelector<HTMLElement>('[aria-current="page"]');
    if (selected) {
      const bounds = nav.getBoundingClientRect();
      const item = selected.getBoundingClientRect();
      if (item.left < bounds.left) nav.scrollLeft += item.left - bounds.left;
      if (item.right > bounds.right) nav.scrollLeft += item.right - bounds.right;
    }
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);
    observer?.observe(nav);
    window.addEventListener('resize', measure);
    measure();
    return () => { observer?.disconnect(); window.removeEventListener('resize', measure); };
  }, [route, active, measure]);
  const move = (direction: -1 | 1) => {
    if (navRef.current) navRef.current.scrollLeft += direction * Math.max(140, navRef.current.clientWidth * .7);
  };
  return <div className="subnav-layout">
    {edges.overflow && <button className="subnav-layout__arrow" type="button" aria-label="Предыдущие подразделы" disabled={!edges.left} onClick={() => move(-1)}><ChevronLeft size={17} /></button>}
    <nav ref={navRef} className="subnav" aria-label={`Подразделы: ${active.title}`} onScroll={measure}>
      {active.routes.map((item) => <button type="button" key={item.id} onClick={() => navigate(item.id)} aria-current={route === item.id ? 'page' : undefined} className={route === item.id ? 'subnav__active' : ''}>{item.label}</button>)}
    </nav>
    {edges.overflow && <button className="subnav-layout__arrow" type="button" aria-label="Следующие подразделы" disabled={!edges.right} onClick={() => move(1)}><ChevronRight size={17} /></button>}
  </div>;
}

export default function App({ readStatus = readCoreStatus, readCapabilities = readRuntimeCapabilities }: AppProps) {
  const [route, setRoute] = useState(initialRoute);
  const [status, setStatus] = useState<CoreStatus | null>(null);
  const [capabilities, setCapabilities] = useState<RuntimeCapabilities | null>(null);
  const capabilitiesRevision = useRef(0);
  const profileMutation = useRef(false);
  const [error, setError] = useState<string | null>(null);
  const [capabilityError, setCapabilityError] = useState(false);
  const [loading, setLoading] = useState(true);
  const [expanded, setExpanded] = useState(false);
  const [theme, setTheme] = useState(initialTheme);
  const [reducedMotion, setReducedMotion] = useState(initialMotion);
  const [preferencesError, setPreferencesError] = useState<string | null>(null);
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
  const pendingPreferences = useRef<Partial<UserPreferences>>({});
  const preferencesRead = useRef<Promise<void> | null>(null);
  const writeQueue = useRef<Promise<void>>(Promise.resolve());
  const [popover, setPopover] = useState<'notifications' | 'profile' | null>(null);
  const popoverCloseRef = useRef<HTMLButtonElement>(null);
  const popoverTriggerRef = useRef<HTMLButtonElement | null>(null);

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
    let active = true;
    let inFlight = false;
    const synchronize = async () => {
      if (!active || inFlight || profileMutation.current || document.visibilityState !== 'visible') return;
      inFlight = true;
      const revision = capabilitiesRevision.current;
      try {
        const updated = await readCapabilities();
        if (active && !profileMutation.current && revision === capabilitiesRevision.current && document.visibilityState === 'visible') {
          setCapabilities(updated);
          setCapabilityError(false);
        }
      } catch { /* Keep the last response; ordinary refresh exposes connection failures. */ }
      finally { inFlight = false; }
    };
    const resume = () => { void synchronize(); };
    const timer = window.setInterval(resume, 15_000);
    window.addEventListener('focus', resume);
    document.addEventListener('visibilitychange', resume);
    return () => {
      active = false;
      window.clearInterval(timer);
      window.removeEventListener('focus', resume);
      document.removeEventListener('visibilitychange', resume);
    };
  }, [readCapabilities]);
  const loadPreferences = useCallback(() => {
    if (!('__TAURI_INTERNALS__' in window) || preferencesRead.current) return;
    const task = readPreferences().then(async (saved) => {
      const patch = pendingPreferences.current;
      const restored = Object.keys(patch).length ? await writePreferences({ ...saved, ...patch }) : saved;
      pendingPreferences.current = {};
      preferencesRef.current = restored;
      setPreferencesAvailable(true);
      setPreferencesError(null);
      setCrashCollection(restored.crash_collection);
      setProfileSelection(restored.performance_profile ?? 'auto');
      if (!preferencesTouched.current) {
        setTheme(restored.theme === 'light' ? 'light' : 'dark');
        setReducedMotion(!restored.animations);
      }
    }).catch((cause: unknown) => { setPreferencesError(preferencesFailure(cause)); })
      .finally(() => { preferencesRead.current = null; });
    preferencesRead.current = task;
  }, []);
  useEffect(() => { loadPreferences(); }, [loadPreferences]);
  useEffect(() => {
    if (!preferencesError) return;
    const retry = () => { if (document.visibilityState === 'visible') loadPreferences(); };
    window.addEventListener('focus', retry);
    const timer = window.setInterval(retry, 10_000);
    return () => { window.removeEventListener('focus', retry); window.clearInterval(timer); };
  }, [preferencesError, loadPreferences]);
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
      preferencesTouched.current = true;
      pendingPreferences.current = { ...pendingPreferences.current, ...patch };
      preferencesRef.current = { ...preferencesRef.current, ...patch };
      return;
    }
    preferencesTouched.current = true;
    writeQueue.current = writeQueue.current.then(async () => {
      const next = { ...preferencesRef.current, ...patch };
      await writePreferences(next);
      preferencesRef.current = next;
      setPreferencesError(null);
    }).catch((cause: unknown) => {
      pendingPreferences.current = { ...pendingPreferences.current, ...patch };
      setPreferencesError(preferencesFailure(cause));
    });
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
      setPreferencesError(null);
    }).catch((cause: unknown) => { setPreferencesError(preferencesFailure(cause)); });
  };
  const changeProfile = (next: NonNullable<UserPreferences['performance_profile']>) => {
    if (!preferencesAvailable || profilePending) return;
    profileMutation.current = true;
    capabilitiesRevision.current += 1;
    setProfilePending(true);
    setProfileError(false);
    writeQueue.current = writeQueue.current.then(async () => {
      const applied = await setRuntimeProfile(next);
      preferencesRef.current = { ...preferencesRef.current, performance_profile: next };
      setProfileSelection(next);
      setCapabilities(applied);
    }).catch(() => { setProfileError(true); }).finally(() => {
      capabilitiesRevision.current += 1;
      profileMutation.current = false;
      setProfilePending(false);
    });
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

  return <div className="app-shell" data-theme={theme} data-motion={reducedMotion || capabilities?.profile === 'lite' ? 'reduced' : 'normal'} data-user-motion={reducedMotion ? 'reduced' : 'normal'} data-profile={capabilities?.profile ?? 'unknown'}>
    <Sidebar active={active} expanded={expanded} onExpand={() => setExpanded(!expanded)} navigate={navigate} />
    <div className="workspace"><header className="app-topbar"><div className="app-topbar__identity"><span className="app-topbar__brand">ILSTA Care</span><span className="app-topbar__divider" /><span className="app-topbar__section">{active.title}</span></div><div className="app-topbar__right"><span className="app-topbar__version">Версия приложения {__APP_VERSION__}{status ? ` · ядро ${status.version}` : ''}</span><button className="topbar-icon" type="button" aria-label="Уведомления" aria-expanded={popover === 'notifications'} onClick={(event) => { popoverTriggerRef.current = event.currentTarget; setPopover(popover === 'notifications' ? null : 'notifications'); }}><Bell size={19} strokeWidth={1.7} /></button><button className="topbar-icon" type="button" aria-label="Профиль" aria-expanded={popover === 'profile'} onClick={(event) => { popoverTriggerRef.current = event.currentTarget; setPopover(popover === 'profile' ? null : 'profile'); }}><UserRound size={19} strokeWidth={1.7} /></button></div>
      {popover && <div className="topbar-popover" role="dialog" aria-modal="false" aria-label={popover === 'notifications' ? 'Уведомления' : 'Профиль'}><div className="topbar-popover__head"><strong>{popover === 'notifications' ? 'Уведомления' : 'Профиль'}</strong><button ref={popoverCloseRef} className="icon-button" type="button" aria-label="Закрыть" onClick={() => { setPopover(null); popoverTriggerRef.current?.focus(); }}><X size={15} /></button></div><p>{popover === 'notifications' ? 'Системных уведомлений пока нет.' : 'Учётная запись пока не подключена. Основные функции будут доступны локально.'}</p></div>}
    </header>
    <div className="content-scroll"><div className="content-inner">
      {active.routes.length > 1 && <SectionNavigation active={active} route={route} navigate={navigate} />}
      {error && <div role="alert" className="runtime-banner runtime-banner--error"><span>Не удалось получить ответ от ядра: {error}</span><button type="button" onClick={() => void refresh()}>Повторить</button></div>}
      {capabilityError && !error && <div role="status" className="runtime-banner"><span>Данные о профиле компьютера недоступны.</span><button type="button" onClick={() => void refresh()}>Повторить</button></div>}
      {preferencesError && <div role="status" className="runtime-banner"><span>{preferencesError}</span><button type="button" onClick={loadPreferences}>Повторить</button></div>}
      {loading && !status && !error && <p role="status" className="runtime-loading">Подключение к локальному ядру…</p>}
      {status && <span className="sr-only" role="status">{status.state === 'ready' ? `Ядро работает · версия ${status.version}` : status.state === 'degraded' ? `Ядро работает с ограничениями · версия ${status.version}` : 'Ядро запускается…'}</span>}
      <PageContent route={route} status={status} capabilities={capabilities} navigate={navigate} theme={theme} onTheme={changeTheme} reducedMotion={reducedMotion} onMotion={changeMotion} crashCollection={crashCollection} onCrashCollection={changeCrashCollection} preferencesAvailable={preferencesAvailable} profileSelection={profileSelection} profilePending={profilePending} profileError={profileError} onProfile={changeProfile} crashReports={crashReports} crashReportsError={crashReportsError} deletingCrashReport={deletingCrashReport} onDeleteCrashReport={removeCrashReport} onExportCrashReport={exportLocalCrashReport} crashExportPath={crashExportPath} />
    </div></div></div>
  </div>;
}
