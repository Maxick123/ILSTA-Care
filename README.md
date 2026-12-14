# ILSTA Care

Текущая ветка Foundation QA использует версию `0.0.8`; описание принятых ограничений приведено в `reports/FINAL_FOUNDATION_GATE_0.0.8.md`.

ILSTA Care — помощник по диагностике и безопасному обслуживанию ПК. Цель продукта — экономить время пользователя при сохранении безопасности данных и стабильности компьютера.

**Текущая версия:** `0.0.8 — Foundation Validation`, внутренний кандидат фазы `01 Foundation`. Непривилегированное ядро использует разрешения для доступных IPC-команд, одноразовое подтверждение внутренних операций, обезличенный аудит и адаптивные профили Lite/Balanced/Performance. Данные о CPU и RAM читаются из системы; GPU до аппаратной диагностики помечен неизвестным. Диагностика, ремонт, ИИ, резервирование и облачные сервисы остаются запланированными в [дорожной карте](ROADMAP.md).

Проверки 0.0.5 описаны в [отчёте Security & Adaptive Runtime](reports/REPORT_0.0.5.md). Версия 0.0.6 описана в [дизайн-системе](docs/DESIGN_SYSTEM.md), [архитектуре интерфейса](docs/FRONTEND_ARCHITECTURE.md) и [отчёте](reports/REPORT_0.0.6.md). Изображения с неподтверждёнными правами исключены из распространяемой сборки. Публичный релиз не выполнялся; оставшиеся аппаратные проверки перенесены в 0.0.8.

## Требования к среде

- Windows 10/11 x64, установленный [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Для машин без интернета после установки нужен официальный автономный установщик WebView2.
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) с компонентами **Desktop development with C++**, MSVC и Windows SDK.
- [Rustup](https://rustup.rs/) с MSVC toolchain; версия Rust `1.100.0` закреплена в `rust-toolchain.toml`.
- [Node.js](https://nodejs.org/) `26.13.0` и [pnpm](https://pnpm.io/installation) `11.25.0`. В CI эти версии фиксированы; локально требуется совместимая Node `>=24`.
- Git. Приложение не требует локального сервера для production-запуска.

Инструменты и исходные пакеты должны быть установлены до автономной сборки. `pnpm-lock.yaml` и `Cargo.lock` фиксируют разрешённые версии; загрузка отсутствующих пакетов из npm/crates.io при первой сборке требует доступа к этим источникам. Наличие доступа из каждого региона, включая Россию, следует проверять в фактической сети разработчика. Произвольные зеркала не используются.

## Начало работы

```powershell
pnpm install --frozen-lockfile
pnpm dev
```

`pnpm dev` запускает Vite и Tauri. В окне ожидается «Ядро работает · версия 0.0.7» и доступные возможности компьютера с профилем. Статус поступает из Rust через команды Tauri `core_status` и `runtime_capabilities`; при ошибке или тайм-ауте показывается сообщение и кнопка повтора. Эти команды только читают данные и не выполняют системных действий. Игровой режим пока не переключается через интерфейс.

```powershell
pnpm check
pnpm build
```

`pnpm check` проверяет синхронизацию версии, Cargo Fmt/Check/Test/Clippy, TypeScript, ESLint, Vitest и frontend production build. `pnpm build` создаёт production EXE и NSIS-пакет. Исполняемый файл: `target/release/ilsta-care.exe`; установщик: `target/release/bundle/nsis/` (точное имя зависит от сборки). Возможна потребность в сети при первом скачивании инструментов упаковки; это отдельно указано в [отчёте 0.0.3](reports/REPORT_0.0.3.md).

Для проверки экранов кандидата 0.0.6 запустите `pnpm --filter @ilsta/desktop test:visual`. Команда использует установленный Microsoft Edge и сохраняет снимки в `docs/design/screenshots/0.0.6/`; IPC подменён тестовыми ответами, поэтому снимки проверяют интерфейс, а не диагностику компьютера. Реальный Tauri запуск проверяется отдельно.

Если порт 5173 занят другим приложением, задайте для визуальных тестов `ILSTA_VISUAL_PORT` (например, `$env:ILSTA_VISUAL_PORT='15173'`). Тесты запускают собственный Vite-сервер. Снимки Digital PC и результаты проверки описаны в [отчёте 0.0.7](reports/DIGITAL_PC_ADAPTIVE_0.0.7.md).

Для сборки NSIS без доступа командной среды к GitHub скачайте официальные [NSIS 3.13](https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip) и [Tauri NSIS plugin 0.6.1](https://github.com/tauri-apps/nsis-tauri-utils/releases/download/nsis_tauri_utils-v0.6.1/nsis_tauri_utils.zip) в локальную папку `tools/`, затем запустите `./scripts/prepare-nsis-offline.ps1`. Скрипт проверяет SHA-256 архивов и DLL, распаковывает их в игнорируемый Git кэш `target/.tauri/`. В конфигурации Tauri включён `bundle.useLocalToolsDir`. Не добавляйте бинарные инструменты в коммит. В PowerShell с запретом неподписанных `.ps1` вызывайте `pnpm.cmd build` вместо `pnpm build`; политику выполнения менять не требуется.

Если `pnpm` отсутствует, установите его из официального источника. На Windows рабочую среду MSVC можно проверить через `where.exe cl` в **Developer PowerShell** либо по установленным компонентам Visual Studio; обычный PowerShell может не содержать `cl.exe` в `PATH`.

## Структура

| Путь | Назначение |
|---|---|
| `apps/desktop/` | React/TypeScript/Vite UI и Tauri host |
| `apps/server/` | Документированная граница будущего backend без исполняемого кода |
| `crates/ilsta-core/` | Минимальное непривилегированное ядро и статус запуска |
| `crates/ilsta-contracts/` | Сериализуемый Rust-контракт статуса |
| `packages/contracts/` | Типизированный frontend-контракт и проверка ответа |
| `scripts/` | Единые локальные проверки и контроль версии |
| `.github/workflows/` | Windows CI для workspace |
| `docs/` | Спецификация, архитектура, 12 ADR, семь диаграмм и реестр 79 требований |
| `reports/` | Итоговые отчёты версий |

Будущие desktop, Rust и серверные компоненты добавляются по архитектуре по мере реализации; пустые пакеты для них не создаются.

## Документы

Основной источник — [ILSTA Care Master Development Plan](docs/source/ILSTA_Care_Master_Development_Plan.docx), редакция 28.11.2026, SHA-256 `1F2B044EA657306B4F820D2A8D73BE42EC1943E4D08F9CD6FB04F8D9EB97DB1A`. [PRODUCT_SPEC](docs/PRODUCT_SPEC.md) и [REQUIREMENTS](docs/REQUIREMENTS.md) сохраняют продуктовые требования; [ARCHITECTURE](docs/ARCHITECTURE.md), [TECH_STACK](docs/TECH_STACK.md), [ADR](docs/ADR.md), [ARCHITECTURE_DIAGRAMS](docs/ARCHITECTURE_DIAGRAMS.md) и [ARCHITECTURE_TRACEABILITY](docs/ARCHITECTURE_TRACEABILITY.md) задают архитектурный baseline. [RISKS_AND_DECISIONS](docs/RISKS_AND_DECISIONS.md) содержит открытые риски; [AGENTS](AGENTS.md) — правила работы.

Формулировки требований имеют источники `M` (Master Plan), `U` (запрос владельца) или `P` (проектное уточнение). Изменения требований требуют уникального ID и отражения в `CHANGELOG.md`.
