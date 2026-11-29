/// <reference types="vite/client" />

declare const __APP_VERSION__: string;

interface ImportMetaEnv {
  readonly VITE_ILSTA_CORE_TIMEOUT_MS?: string;
}
