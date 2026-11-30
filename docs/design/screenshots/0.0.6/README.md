# Визуальные снимки 0.0.6

PNG в этом каталоге сделаны **реальным рендером React в установленном Microsoft Edge**, Playwright 1.65.1, viewport 1440×900, 30.11.2026. Команда: `pnpm --filter @ilsta/desktop test:visual`. Это браузерная проверка внешнего вида с изолированным IPC fixture (`core_status` ready 0.0.5, профиль Balanced, 8 логических CPU, неизвестные RAM/GPU). Fixture не относится к рабочей сборке; скриншоты **не** подтверждают наличие диагностики, драйверов, резервных копий, сети или ИИ. Отдельный desktop smoke проведён с реальным Core Runtime, но его снимки в этом каталоге пока не сохранены.

Снимки (20): `dashboard`, `digital-pc`, `component-hover`, `component-inspector`, `lite-digital-pc`, `diagnostics`, `diagnostic-results`, `performance`, `repair`, `applications`, `drivers`, `network`, `gaming`, `assistant`, `recovery`, `cloud`, `history`, `security`, `settings`, `light-theme`.

При изменении UI перезапустить тест и сравнить с [референсами](../../references/README.md). Production Tauri окно осмотрено через Computer Use с настоящим Rust Core, но экспорт его снимков в этот каталог пока не выполнен. Для технической приёмки дополнить матрицей DPI и сохранёнными снимками Tauri production.
