# Отчёт ILSTA Care 0.0.3 — Workspace

**Дата завершения:** 29.11.2026. **Фаза:** 01 Foundation. **Версия:** `0.0.3`. Основной источник — [Master Development Plan](../docs/source/ILSTA_Care_Master_Development_Plan.docx), SHA-256 `1F2B044EA657306B4F820D2A8D73BE42EC1943E4D08F9CD6FB04F8D9EB97DB1A`; исходный файл повторно проверен по хешу. Использованы [спецификация 0.0.1](../docs/PRODUCT_SPEC.md), [архитектура 0.0.2](../docs/ARCHITECTURE.md), [12 ADR](../docs/ADR.md), [семь диаграмм](../docs/ARCHITECTURE_DIAGRAMS.md), [79 требований](../docs/REQUIREMENTS.md) и [реестр рисков](../docs/RISKS_AND_DECISIONS.md).

## Проверка входного baseline

До реализации подтверждено решение ADR-0004 об условном применении Tauri 2 + React/TypeScript/Vite, ADR-0001 о модульном монолите клиента и разделение непривилегированного UI/Rust Core. Новых требований и изменений утверждённых формулировок не сделано. В `REQUIREMENTS.md` осталось 79 строк с уникальными ID; в `ARCHITECTURE_TRACEABILITY.md` — 79 строк, множества ID совпадают. Требования к диагностике, ремонту, ИИ, Digital PC, данным, региону и облаку остаются в документации и дорожной карте. Ни один функциональный engine или сервер в 0.0.3 не реализован.

## Структура и назначение

```text
ILSTA CARE/
├── apps/desktop/
│   ├── src/                 React UI, bridge, тесты
│   └── src-tauri/           Tauri host, команда core_status, capabilities, иконки
├── apps/server/README.md   граница будущего backend без кода и зависимостей
├── crates/
│   ├── ilsta-contracts/     сериализуемый CoreStatus
│   └── ilsta-core/          статус ядра и тест
├── packages/contracts/     TypeScript CoreStatus и проверка входного ответа
├── scripts/                check.ps1 и check-version.ps1
├── .github/workflows/ci.yml Windows CI (настроен, удалённый запуск не проводился)
├── docs/                   действующие спецификации и архитектура
├── reports/                отчёты версий
├── Cargo.toml, Cargo.lock, rust-toolchain.toml
├── package.json, pnpm-workspace.yaml, pnpm-lock.yaml
└── VERSION, README.md, ROADMAP.md, CHANGELOG.md, AGENTS.md
```

Cargo Workspace содержит `ilsta-contracts`, `ilsta-core`, `ilsta-desktop`; pnpm Workspace содержит desktop и контрактный пакет. Граница будущего backend описана в `apps/server/README.md`; серверы, дополнительные Rust-модули и frontend-пакеты предусмотрены архитектурой, но пустые crates и исполняемые заглушки не добавлены. Контракт `CoreStatus` реализован с двух сторон; frontend проверяет форму ответа до показа статуса. Rust-команда `core_status` разрешает только окно `main`, не принимает произвольных аргументов и не выполняет системных операций. Tauri capabilities не предоставляют дополнительных плагиновых прав. Интерфейс асинхронно запрашивает статус с ограничением ожидания и кнопкой повтора. При ошибке создания webview нативное окно сообщения выводит причину запуска.

## Инструменты и зависимости

| Компонент среды | Установленная версия / результат |
|---|---|
| ОС измерительного хоста | Windows 11 Pro, build 26200, x64; Windows 10 на этом этапе не испытана |
| Rust / Cargo | 1.100.0 / 1.100.0; MSVC target `x86_64-pc-windows-msvc`; pin в `rust-toolchain.toml` |
| Node.js / pnpm | 26.13.0 / 11.25.0; `.node-version` и `packageManager` |
| Git | 2.56.0.windows.4; репозиторий уже был инициализирован |
| Visual Studio Build Tools / MSVC | Build Tools 2026 18.11.3 / MSVC 14.51.36231, обнаружены при проверке среды |
| Windows SDK | 10.0.26100.0, обнаружен |
| WebView2 Runtime | 158.0.4370.45, установлен; его процессы наблюдались в дереве приложения |

Недостающих обязательных системных компонентов при проверке не обнаружено. Rustup автоматически установил закреплённый Rust 1.100.0 после добавления `rust-toolchain.toml`. `pnpm install --ignore-scripts` установил frontend-зависимости из официального npm registry; Cargo получил crates из crates.io; Tauri при первой упаковке загрузил NSIS 3.13 и `nsis_tauri_utils` из официальных релизов с проверкой хеша. Рабочий сервер и привилегированный сервис не создавались.

| Прямая зависимость workspace | Версия | Причина включения |
|---|---|---|
| `tauri`, `tauri-build`, `@tauri-apps/api`, `@tauri-apps/cli` | 2.13.0, 2.8.0, 2.13.0, 2.13.0 | desktop host, сборка и безопасная команда |
| React / React DOM | 19.3.1 / 19.3.1 | первое окно |
| TypeScript / Vite / Vitest | 5.9.3 / 8.4.0 / 5.1.2 | типы, сборка, тесты |
| ESLint / typescript-eslint | 10.16.0 / 8.74.0 | статические проверки |
| `@eslint/js` / `@vitejs/plugin-react` | 10.0.1 / 6.3.0 | правила ESLint и React-преобразование |
| Serde | 1.0.229 | контракт Rust/JSON |
| Testing Library DOM / jest-dom / React | 10.4.2 / 8.0.0 / 16.3.3 | проверка состояния интерфейса |
| jsdom / `@types/node` / `@types/react` / `@types/react-dom` | 31.0.1 / 26.6.11 / 19.3.3 / 19.3.0 | тестовая DOM-среда и типы |

Версии разрешения зафиксированы в `Cargo.lock` (102 887 байт) и `pnpm-lock.yaml` (71 118 байт). Прямые версии закреплены в manifest-файлах. Проверка `pnpm licenses list --json` охватила установленный npm-набор: MIT 145, Apache-2.0 16, Apache-2.0 OR MIT 3, BlueOak 3, BSD-2 8, BSD-3 3, ISC 7, MPL-2.0 2. `cargo metadata --locked --offline --filter-platform x86_64-pc-windows-msvc` вернул 247 пакетов, включая три локальных crates без указанной лицензии; среди внешних Windows-зависимостей есть MIT, Apache, BSD, MPL, Unicode, Zlib, Unlicense и их сочетания, GPL/AGPL не выявлены. Это инвентаризация метаданных, не юридическое заключение и не проверка артефакта распространения; лицензия ILSTA Care и NOTICE/SBOM остаются открытыми.

## Реальные проверки

| Проверка | Результат 29.11.2026 | Основание |
|---|---|---|
| Синхронизация `VERSION` | Пройдена | `check-version.ps1`: `Version synchronized: 0.0.3` |
| Cargo Fmt Check | Пройдена | `pnpm check` |
| Cargo Check | Пройдена | `pnpm check`, дополнительно `cargo check --workspace --locked --offline` |
| Cargo Test | Пройдена | `pnpm check`: 1 тест Core прошёл, остальные crates без unit tests |
| Cargo Clippy | Пройдена | `pnpm check`, `-D warnings` |
| TypeScript Type Check | Пройдена | `pnpm check` |
| ESLint | Пройдена | `pnpm check` |
| Frontend Tests | Пройдена | 2/2 Vitest: успешный статус и обработка ошибки |
| Frontend Production Build | Пройдена | Vite: 20 модулей, JS 221,83 КБ / gzip 69,86 КБ |
| Tauri Development Launch | Пройдена частично автоматически | `pnpm dev`: Vite ready за 1298 мс, Cargo запустил dev host, окно `ILSTA Care` обнаружено. Текст dev-окна автоматически не считан. |
| Tauri Production Build | Пройдена | `pnpm build`: release EXE и один NSIS bundle |
| Smoke frontend ↔ Rust | Подтверждён вручную владельцем | В production-окне виден «Ядро работает · версия 0.0.3»; автоматический инструмент просмотра окна отклонил доступ. |
| Запуск без интернета | Подтверждён вручную владельцем | После отключения интернета повторный запуск EXE показал тот же статус. Дополнительно `pnpm install --offline --frozen-lockfile --ignore-scripts` и Cargo Check `--offline` прошли из локального кэша. |
| Git exclusions | Пройдена | `git check-ignore` подтвердил исключение EXE, dist, node_modules и `.env.local` |
| CI | Не проводилась | Workflow настроен, но удалённый GitHub Actions run не запускался |

Автоматический инструмент Computer Use обнаружил production-окно, но автоматическая проверка отказала в чтении его содержимого. Поэтому результат smoke/offline основан на явном ручном ответе владельца, а не на автоматическом скриншоте. Ошибка запуска при отсутствующем WebView2 и нативный диалог ошибки ещё не испытаны в чистой VM.

## Потребление ресурсов

После запуска production EXE измерено дерево PID 36140: один `ilsta-care.exe` и шесть `msedgewebview2.exe`. На 10-секундном интервале простоя 29.11.2026 сумма **private bytes ≈166,4 МиБ**, сумма working set ≈370 МиБ; CPU delta 0,031 с, то есть ≈0,31% одного логического ядра или ≈0,03% всего 12-поточного хоста. Первый замер дал ≈167,8 МиБ private bytes / 365,6 МиБ working set, но CPU-методика в нём была неверной (счётчик начального снимка не был зафиксирован до ожидания); CPU первого замера не используется. Working set суммирует общие страницы дочерних процессов и не равен уникальной занятой RAM. Это один idle-снимок мощного ПК, не P95, не cold-start и не подтверждение целей для 2–4 ГБ/HDD.

## Команды и результаты сборки

```powershell
pnpm install --frozen-lockfile
pnpm dev
pnpm check
pnpm build
```

Исполняемый файл: `target/release/ilsta-care.exe`, 9 051 648 байт. NSIS: `target/release/bundle/nsis/ILSTA Care_0.0.3_x64-setup.exe`, 2 007 493 байта. Исполняемый файл и bundle исключены из Git; сборка воспроизводится из исходников и lock-файлов после установки инструментов. Установщик неподписан и не содержит отдельный WebView2 offline runtime.

SHA-256 собранных артефактов на этом хосте: EXE `0CE7CEBE18CE72D37DD3736CD55DFEE8E7B1C23944E64B115BE97EEE536D113F`; NSIS `DA9C31F5E32603C316E4C473694985471A11E105C57B2C8C74605EE226BCA0BC`. Эти хеши относятся к конкретной сборке и не являются доказательством битовой идентичности будущих сборок.

## Ошибки, исправления и ограничения

- Первое `cargo check` обнаружило несовместимый `tauri-build` 2.5.6 для Tauri 2.13.0; обновлено до совместимого 2.8.0, проверено повторной сборкой.
- Первый тест ошибки UI некорректно учитывал исключение мок-функции; компонент получил инъекцию функции чтения статуса для теста без изменения production-вызова, затем Vitest 2/2 прошёл.
- `cargo metadata --offline` без фильтра платформы пытался загрузить Android crate; аудит выполнен с фильтром целевой Windows-платформы. Это не ошибка Windows-сборки.
- В обычном сетевом sandbox npm registry не разрешался (`ENOTFOUND`); загрузка зависимостей выполнена из официального registry в разрешённом окружении. Доступность этих источников из российских сетей не проверена.
- У Windows release приложения нет консоли; для ошибки до появления webview добавлено нативное сообщение. Ветка ошибки требует испытания на чистой VM.
- NSIS и утилита Tauri были загружены при первой сборке; автономная сборка на новом ПК потребует заранее подготовленного проверенного кэша.

Остаются [R-01–R-23 и Q-01–Q-21](../docs/RISKS_AND_DECISIONS.md), особенно матрица Windows 10/11 и слабых ПК, региональная доступность, лицензия собственного приложения, подпись релиза и пакеты для автономной установки. `0.0.3` выполнена как workspace foundation на одном Windows 11-хосте; это не готовность к распространению конечным пользователям. Переход к `0.0.4 — Core Runtime` только после отдельного подтверждения владельца.

Git-репозиторий существовал до этапа; настроены `.gitignore`, `.gitattributes` и `.editorconfig`. Коммит и публикация не выполнялись: в окружении не задана авторская Git identity, а удалённый CI-запуск не входит в локальные результаты этого отчёта.
