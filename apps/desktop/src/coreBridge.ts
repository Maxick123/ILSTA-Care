import type { CoreStatus, RuntimeCapabilities, UserPreferences, CrashReport, FeedbackDraft, FeedbackPreview, FeedbackReport, AuditRecord } from '@ilsta/contracts';
import { isCoreStatus, isRuntimeCapabilities, isPreferencesResponse, isUserPreferences, isCrashReportsResponse, isFeedbackDraft, isFeedbackPreviewResponse, isFeedbackResponse, isFeedbackReport, isAuditResponse } from '@ilsta/contracts';
import { invoke } from '@tauri-apps/api/core';

const DEFAULT_TIMEOUT_MS = 5_000;

function configuredTimeout(): number {
  const parsed = Number(import.meta.env.VITE_ILSTA_CORE_TIMEOUT_MS);
  return Number.isFinite(parsed) && parsed >= 1_000 && parsed <= 30_000
    ? parsed
    : DEFAULT_TIMEOUT_MS;
}

export async function readCoreStatus(): Promise<CoreStatus> {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    const result = await Promise.race([
      invoke<unknown>('core_status'),
      new Promise<never>((_resolve, reject) => {
        timeout = setTimeout(() => reject(new Error('Превышено время ожидания ядра.')), configuredTimeout());
      }),
    ]);
    if (!isCoreStatus(result)) throw new Error('Ядро вернуло несовместимый ответ.');
    return result;
  } finally {
    if (timeout) clearTimeout(timeout);
  }
}

export async function readRuntimeCapabilities(): Promise<RuntimeCapabilities> {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    const result = await Promise.race([
      invoke<unknown>('runtime_capabilities'),
      new Promise<never>((_resolve, reject) => {
        timeout = setTimeout(() => reject(new Error('Превышено время ожидания сведений о ПК.')), configuredTimeout());
      }),
    ]);
    if (!isRuntimeCapabilities(result)) throw new Error('Ядро вернуло несовместимые сведения о ПК.');
    return result;
  } finally {
    if (timeout) clearTimeout(timeout);
  }
}

async function preferencesCommand(command: 'read_preferences' | 'write_preferences', preferences?: UserPreferences): Promise<UserPreferences> {
  if (preferences && !isUserPreferences(preferences)) throw new Error('Недопустимые настройки интерфейса.');
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    const result = await Promise.race([
      invoke<unknown>(command, preferences ? { preferences } : undefined),
      new Promise<never>((_resolve, reject) => {
        timeout = setTimeout(() => reject(new Error('Превышено время ожидания настроек.')), configuredTimeout());
      }),
    ]);
    if (!isPreferencesResponse(result)) throw new Error('Несовместимый ответ хранилища настроек.');
    return result.preferences;
  } finally {
    if (timeout) clearTimeout(timeout);
  }
}

export function readPreferences(): Promise<UserPreferences> {
  return preferencesCommand('read_preferences');
}
export function writePreferences(preferences: UserPreferences): Promise<UserPreferences> {
  return preferencesCommand('write_preferences', preferences);
}

export async function setRuntimeProfile(profile: 'auto' | RuntimeCapabilities['profile']): Promise<RuntimeCapabilities> {
  if (!['auto', 'lite', 'balanced', 'performance'].includes(profile)) throw new Error('Недопустимый профиль.');
  const response = await boundedInvoke('set_runtime_profile', { profile, confirmed: true });
  if (!isRuntimeCapabilities(response)) throw new Error('Несовместимый ответ Core Runtime.');
  return response;
}

export async function readCrashReports(): Promise<CrashReport[]> {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    const result = await Promise.race([
      invoke<unknown>('read_crash_reports'),
      new Promise<never>((_resolve, reject) => {
        timeout = setTimeout(() => reject(new Error('Превышено время ожидания журнала сбоев.')), configuredTimeout());
      }),
    ]);
    if (!isCrashReportsResponse(result)) throw new Error('Несовместимый ответ журнала сбоев.');
    return result.reports;
  } finally { if (timeout) clearTimeout(timeout); }
}

export async function deleteCrashReport(id: string): Promise<void> {
  if (!/^report-\d+-\d+\.json$/.test(id)) throw new Error('Недопустимый идентификатор отчёта.');
  let timeout: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      invoke<void>('delete_crash_report', { id }),
      new Promise<never>((_resolve, reject) => {
        timeout = setTimeout(() => reject(new Error('Превышено время удаления отчёта.')), configuredTimeout());
      }),
    ]);
  } finally { if (timeout) clearTimeout(timeout); }
}

async function boundedInvoke(command: string, args?: Record<string, unknown>): Promise<unknown> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      invoke<unknown>(command, args),
      new Promise<never>((_resolve, reject) => {
        timer = setTimeout(() => reject(new Error('Превышено время ожидания локальной операции.')), configuredTimeout());
      }),
    ]);
  } finally { if (timer) clearTimeout(timer); }
}

export async function previewFeedback(draft: FeedbackDraft): Promise<FeedbackPreview> {
  if (!isFeedbackDraft(draft)) throw new Error('Проверьте длину текста и вложение.');
  const response = await boundedInvoke('preview_feedback', { draft });
  if (!isFeedbackPreviewResponse(response)) throw new Error('Несовместимый ответ предпросмотра.');
  return response.preview;
}
export async function saveFeedback(draft: FeedbackDraft): Promise<FeedbackReport> {
  if (!isFeedbackDraft(draft)) throw new Error('Проверьте данные отчёта.');
  const response = await boundedInvoke('save_feedback', { draft, reviewed: true });
  if (!response || typeof response !== 'object') throw new Error('Несовместимый ответ сохранения.');
  const data = response as Record<string, unknown>;
  if (data.contract_version !== 1 || !isFeedbackReport(data.report)) throw new Error('Несовместимый ответ сохранения.');
  return data.report;
}
export async function readFeedback(): Promise<{ reports: FeedbackReport[]; queuedIds: string[] }> {
  const response = await boundedInvoke('read_feedback');
  if (!isFeedbackResponse(response)) throw new Error('Несовместимый ответ хранилища.');
  return { reports: response.reports, queuedIds: response.queued_ids };
}
export async function queueFeedback(id: string): Promise<void> {
  if (!/^[a-f0-9-]{36}$/i.test(id)) throw new Error('Недопустимый ID отчёта.');
  await boundedInvoke('queue_feedback', { id, confirmed: true });
}
export async function exportFeedback(id: string): Promise<string> {
  if (!/^[a-f0-9-]{36}$/i.test(id)) throw new Error('Недопустимый ID отчёта.');
  const response = await boundedInvoke('export_feedback', { id });
  if (!response || typeof response !== 'object') throw new Error('Несовместимый ответ экспорта.');
  const data = response as Record<string, unknown>;
  if (data.contract_version !== 1 || typeof data.path !== 'string' || data.path.length > 1024) throw new Error('Несовместимый ответ экспорта.');
  return data.path;
}
export async function deleteFeedback(id: string): Promise<void> {
  if (!/^[a-f0-9-]{36}$/i.test(id)) throw new Error('Недопустимый ID отчёта.');
  await boundedInvoke('delete_feedback', { id });
}
export async function readAudit(): Promise<AuditRecord[]> {
  const response = await boundedInvoke('read_audit');
  if (!isAuditResponse(response)) throw new Error('Несовместимый ответ журнала.');
  return response.entries;
}

export async function exportCrashReport(id: string): Promise<string> {
  if (!/^report-\d+-\d+\.json$/.test(id)) throw new Error('Недопустимый ID отчёта.');
  const response = await boundedInvoke('export_crash_report', { id });
  if (!response || typeof response !== 'object') throw new Error('Несовместимый ответ экспорта.');
  const data = response as Record<string, unknown>;
  if (data.contract_version !== 1 || typeof data.path !== 'string' || data.path.length > 1024) throw new Error('Несовместимый ответ экспорта.');
  return data.path;
}
