# Digital PC 0.0.7 — замена изображения

Дата: 09.12.2026. Ветка: `feature/0.0.7-storage-infrastructure`. `VERSION=0.0.7` не менялся. Основной источник требований: `docs/source/ILSTA_Care_Master_Development_Plan.docx`, редакция 28.11.2026, SHA-256 `1F2B044EA657306B4F820D2A8D73BE42EC1943E4D08F9CD6FB04F8D9EB97DB1A`. Уточнение владельца от 09.12.2026 зарегистрировано как `UX-013`; связанная доработка восстановления и сети — `UX-014`.

## Результат

- Balanced и Performance используют **один и тот же точный файл**, предоставленный владельцем: `apps/desktop/public/images/digital-pc-reference.png`, 1312×1199, SHA-256 `06EE2ADC793776921FB19AA242ECD2A4595ACB34138AB60BE25E4B1291EFA0B5`. Последнее вложение `codex-clipboard-8bf7c4d5-5327-4558-83ec-332d8cd50150.png` имеет тот же SHA-256. Контрольная сумма файла в production `dist` совпадает.
- На изображении доступны восемь областей комплектующих. Наведение, фокус клавиатуры и нажатие открывают карточку. Для неизвестных модели, температуры, нагрузки и других характеристик показано «Нет данных»; параметры оборудования не вымышлены.
- Lite сохраняет существующую SVG-схему и не загружает PNG. Прежняя экспериментальная 3D-сцена и Three.js не входят в код и зависимости сборки.
- Дополнительно завершена ранее запрошенная композиция разделов «Восстановление системы» и «Подключение к интернету»; механизмы восстановления и сетевой диагностики не добавлялись.

## Визуальные материалы

Снимки и видео созданы рендером Edge/Playwright с тестовым IPC fixture, а не камерой реального ПК:

| Профиль | Главная | Карточка видеокарты | Видео |
|---|---|---|---|
| Lite | [Снимок](../docs/design/screenshots/digital-pc-profiles/lite-home.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/lite-hover.png) | [Видео](../docs/design/videos/digital-pc-profiles/lite-dashboard.webm) |
| Balanced | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-home.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-hover.png) | [Видео](../docs/design/videos/digital-pc-profiles/balanced-dashboard.webm) |
| Performance | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-home.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-hover.png) | [Видео](../docs/design/videos/digital-pc-profiles/performance-dashboard.webm) |

Снимки двух других разделов: [восстановление](../docs/design/screenshots/0.0.7-recovery-network/performance-recovery-1440.png), [интернет](../docs/design/screenshots/0.0.7-recovery-network/performance-network-1440.png).

## Проверки и сборка

- `pnpm check` — код 0: синхронизация версии, Cargo fmt/check/test/Clippy, 51 тест ядра и 1 тест desktop, TypeScript, ESLint, 14 Vitest, Vite production build, проверка исключённых визуальных ресурсов.
- Playwright: 20/20 по затронутым маршрутам — 7 для Digital PC, 3 записи взаимодействия, 10 для сети и восстановления. Проверены переключение профиля и сохранение выбора после перезагрузки страницы, восемь областей при **реальном наведении**, клавиатура, уменьшение движения, светлая тема, окно 720×480 и отсутствие горизонтального переполнения в проверенных сценариях.
- `pnpm build` — код 0: `target/release/ilsta-care.exe` SHA-256 `BF3C13780C78AB8B0DBDA2F7FD77532EDCC5F4C34909E3F8E996AF261BE605EB`; `target/release/bundle/nsis/ILSTA Care_0.0.7_x64-setup.exe` SHA-256 `56F2D0E7B43562742569299CA0C87356FF39B394663BC550EC11964913EBD9B2`. Эта запись относится к локальной сборке до коммита и не утверждает, что установщик прошёл установку/удаление.
- В текущем прогоне отдельный замер CPU/RAM/GPU новой сборки и визуальная проверка нативного окна Tauri не проводились; исторические замеры SVG-кандидата в `DIGITAL_PC_ADAPTIVE_0.0.7.md` не переносятся на PNG-кандидат.

## Ограничение распространения

Владелец предоставил изображение для внутренней сборки, однако документальное подтверждение авторства и права коммерческого распространения не получено. Публичный релиз с этим PNG закрыт до подтверждения прав либо замены ресурса. Исторические скриншоты и прежние отчёты описывают более ранние реализации и не являются доказательством текущего состава сборки.
