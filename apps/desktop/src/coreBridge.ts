import type { CoreStatus, RuntimeCapabilities, UserPreferences, CrashReport } from '@ilsta/contracts';
import { isCoreStatus, isRuntimeCapabilities, isPreferencesResponse, isUserPreferences, isCrashReportsResponse } from '@ilsta/contracts';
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
