import { useEffect, useState } from 'react';
import type { AuditRecord, FeedbackDraft, FeedbackPreview, FeedbackReport } from '@ilsta/contracts';
import { deleteFeedback, exportFeedback, previewFeedback, queueFeedback, readAudit, readFeedback, saveFeedback } from './coreBridge';
import { PageHeader, Surface } from './design/components';
import './infrastructure.css';

const emptyDraft = (): FeedbackDraft => ({ summary: '', description: '', attachment: null });
const desktop = () => '__TAURI_INTERNALS__' in window;

export function FeedbackPage() {
  const [draft, setDraft] = useState<FeedbackDraft>(emptyDraft);
  const [preview, setPreview] = useState<FeedbackPreview | null>(null);
  const [reports, setReports] = useState<FeedbackReport[]>([]);
  const [queuedIds, setQueuedIds] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  useEffect(() => {
    if (!desktop()) return;
    let active = true;
    void readFeedback().then(items => { if (active) { setReports(items.reports); setQueuedIds(items.queuedIds); } })
      .catch(() => { if (active) setMessage('Локальные отчёты сейчас недоступны.'); });
    return () => { active = false; };
  }, []);
  const update = (patch: Partial<FeedbackDraft>) => {
    setDraft(current => ({ ...current, ...patch }));
    setPreview(null);
    setMessage('');
  };
  const attach = async (file?: File) => {
    if (!file) { update({ attachment: null }); return; }
    if (!/\.(txt|log)$/.test(file.name) || file.size > 12 * 1024 || file.size === 0) {
      setMessage('Поддерживается один текстовый файл .txt или .log до 12 КБ.');
      return;
    }
    try { update({ attachment: { name: file.name, text: await file.text() } }); }
    catch { setMessage('Не удалось прочитать вложение.'); }
  };
  const review = async () => {
    setBusy(true);
    try { setPreview(await previewFeedback(draft)); setMessage('Проверьте текст ниже перед сохранением.'); }
    catch { setMessage('Проверьте текст, вложение и повторите предпросмотр.'); }
    finally { setBusy(false); }
  };
  const save = async () => {
    if (!preview) return;
    setBusy(true);
    try {
      const report = await saveFeedback(preview.draft);
      setReports(items => [report, ...items]);
      setDraft(emptyDraft());
      setPreview(null);
      setMessage(`Отчёт ${report.id} сохранён только на этом компьютере.`);
    } catch { setMessage('Не удалось сохранить отчёт. Проверьте локальное хранилище.'); }
    finally { setBusy(false); }
  };
  const exportReport = async (id: string) => {
    setBusy(true);
    try { setMessage(`Файл создан: ${await exportFeedback(id)}. Отправка не выполнялась.`); }
    catch { setMessage('Экспорт не выполнен. Возможно, файл уже существует в папке exports.'); }
    finally { setBusy(false); }
  };
  const enqueueReport = async (id: string) => {
    if (!window.confirm('Разрешить передачу очищенного отчёта, когда появится проверенный сервер? Сейчас он останется на компьютере.')) return;
    setBusy(true);
    try { await queueFeedback(id); setQueuedIds(items => [...items, id]); setMessage('Отчёт добавлен в локальную очередь. Серверная отправка ещё не подключена.'); }
    catch { setMessage('Не удалось добавить отчёт в очередь или он уже ожидает передачи.'); }
    finally { setBusy(false); }
  };
  const removeReport = async (id: string) => {
    if (!window.confirm('Удалить локальный отчёт и отменить его постановку в очередь? Экспортированная копия, если она есть, останется в папке exports.')) return;
    setBusy(true);
    try {
      await deleteFeedback(id);
      setReports(items => items.filter(item => item.id !== id));
      setQueuedIds(items => items.filter(item => item !== id));
      setMessage('Локальный отчёт удалён, согласие на доставку отозвано.');
    } catch { setMessage('Не удалось удалить отчёт. Проверьте локальное хранилище.'); }
    finally { setBusy(false); }
  };
  return <div className="page settings-page"><PageHeader eyebrow="Обратная связь" title="Сообщить о проблеме" description="Подготовьте отчёт локально. Отправка на сервер пока недоступна." />
    <Surface className="settings-panel"><h2>Ручной отчёт</h2><p>Введите только необходимые сведения. Адреса, локальные пути, IP и распространённые обозначения секретов скрываются автоматически; просмотрите результат сами.</p>
      <div className="infra-form">
        <label>Краткое описание<input value={draft.summary} maxLength={120} disabled={!desktop() || busy} onChange={event => update({ summary: event.target.value })} /></label>
        <label>Подробности<textarea value={draft.description} maxLength={4000} rows={5} disabled={!desktop() || busy} onChange={event => update({ description: event.target.value })} /></label>
        <label>Текстовое вложение (необязательно, .txt/.log до 12 КБ)<input type="file" accept=".txt,.log,text/plain" disabled={!desktop() || busy} onChange={event => { void attach(event.target.files?.[0]); }} /></label>
        {draft.attachment && <p>Выбрано вложение: {draft.attachment.name}</p>}
        <button type="button" disabled={!desktop() || busy || !draft.summary.trim() || !draft.description.trim()} onClick={() => void review()}>Показать очищенный текст</button>
      </div>
      {!desktop() && <p>Форма доступна в установленном Windows-приложении.</p>}
      {preview && <section className="infra-preview" aria-label="Предпросмотр отчёта"><h3>Перед сохранением</h3>
        {preview.redacted && <p role="status">Часть личных данных скрыта. Проверьте всё содержимое вручную.</p>}
        <strong>{preview.draft.summary}</strong><pre>{preview.draft.description}</pre>
        {preview.draft.attachment && <><p>Вложение: {preview.draft.attachment.name}</p><pre>{preview.draft.attachment.text}</pre></>}
        <button type="button" disabled={busy} onClick={() => void save()}>Сохранить локально</button>
      </section>}
      {message && <p role="status">{message}</p>}
    </Surface>
    <Surface className="settings-panel"><h2>Сохранённые локально</h2>
      {reports.length === 0 && <p>Отчётов пока нет.</p>}
      {reports.map(report => <div className="setting-row" key={report.id}><span><strong>{report.summary}</strong><small>{new Date(report.created_at_unix_ms).toLocaleString('ru-RU')} · {report.id} · {queuedIds.includes(report.id) ? 'локальная очередь, не отправлен' : 'не отправлен'}</small></span><div className="setting-actions"><button type="button" disabled={busy || queuedIds.includes(report.id)} onClick={() => void enqueueReport(report.id)}>В очередь</button><button type="button" disabled={busy} onClick={() => void exportReport(report.id)}>Экспортировать JSON</button><button type="button" disabled={busy} onClick={() => void removeReport(report.id)}>Удалить</button></div></div>)}
    </Surface>
  </div>;
}

export function AuditPage() {
  const [entries, setEntries] = useState<AuditRecord[]>([]);
  const [error, setError] = useState(false);
  useEffect(() => {
    if (!desktop()) return;
    let active = true;
    void readAudit().then(items => { if (active) setEntries(items); })
      .catch(() => { if (active) setError(true); });
    return () => { active = false; };
  }, []);
  return <div className="page settings-page"><PageHeader eyebrow="Настройки" title="История действий" description="Локальные записи сохраняются без содержимого отчётов и конфиденциальных данных." />
    <Surface className="settings-panel"><h2>Журнал приложения</h2>
      {error && <p role="alert">Журнал недоступен.</p>}
      {!error && entries.length === 0 && <p>Записей пока нет.</p>}
      {entries.slice().reverse().map(entry => <div className="setting-row" key={entry.sequence}><span><strong>{entry.action.replaceAll('_', ' ')}</strong><small>{entry.occurred_at_unix_ms ? new Date(entry.occurred_at_unix_ms).toLocaleString('ru-RU') : 'Время не сохранялось в старой версии'}</small></span><span>{entry.outcome}</span></div>)}
      <p>Хранятся последние 512 записей. Ранние записи автоматически удаляются.</p>
    </Surface>
  </div>;
}
