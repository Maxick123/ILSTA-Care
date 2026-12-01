# Независимый QA 0.0.6 — как читать материалы

Проверяемый коммит: `c0fa1a18ffcc0e8e314a13f2a87264f2589491d8` (ветка
`feature/0.0.6-design-system`). Аудит выполнен в отдельной ветке `qa/0.0.6-performance`;
production-код, `VERSION`, ядро, IPC и Security Layer не изменялись.

| Файл | Содержание |
|---|---|
| [REPORT_0.0.6_INDEPENDENT_QA.md](REPORT_0.0.6_INDEPENDENT_QA.md) | Итоговый отчёт: что проверено, что подтверждено, что осталось открытым |
| [PERFORMANCE_ANALYSIS.md](PERFORMANCE_ANALYSIS.md) | Разбор роста памяти: по процессам WebView2, GPU-счётчики, изоляция CSS-эффектов |
| [ASSET_LICENSES.md](ASSET_LICENSES.md) | Происхождение и права на графические ресурсы, лицензии зависимостей |
| [DEFECTS.md](DEFECTS.md) | Дефекты и риски с файлами, строками и доказательствами |
| [HANDOFF_TO_CODEX.md](HANDOFF_TO_CODEX.md) | Компактная передача исправлений основному агенту Codex с точными участками кода |
| [METHODOLOGY.md](METHODOLOGY.md) | Условия, стенд, протокол замеров и границы достоверности |
| `measurements/` | Исходные CSV/JSON: серии по процессам, GPU-счётчики, профили, DPI, офлайн, аудит вёрстки |
| `screenshots/` | Реальные снимки всех ключевых экранов, светлой темы, Lite, поповера и масштабов 125–200 % |

Инструменты воспроизведения: `scripts/measure-process-tree.ps1` (исходный),
`scripts/qa/measure-qa.ps1` (добавлены GPU-счётчики, окно, живость процесса),
`scripts/qa/run-perf-matrix.ps1`, `scripts/qa/test-nsis.ps1`,
`scripts/qa/gpu-experiment.mjs`, `apps/desktop/visual/qa-*.spec.ts`.
