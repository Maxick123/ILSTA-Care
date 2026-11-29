import type { CoreStatus } from '@ilsta/contracts';
import { isCoreStatus } from '@ilsta/contracts';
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
