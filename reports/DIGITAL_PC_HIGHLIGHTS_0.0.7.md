# Digital PC 0.0.7 — уточнение подсветки комплектующих

Дата: 09.12.2026. Ветка: `feature/0.0.7-storage-infrastructure`. Версия: `0.0.7`. Источник: запрос владельца `UX-020` и пять приложенных визуальных референсов; трассировка к `UX-013/015` и Master Development Plan §7. Основной документ: `docs/source/ILSTA_Care_Master_Development_Plan.docx`, редакция 28.11.2026, SHA-256 `1F2B044EA657306B4F820D2A8D73BE42EC1943E4D08F9CD6FB04F8D9EB97DB1A`.

## Изменения

- Для CPU, охлаждения, платы, фронтальных вентиляторов и M.2 накопителя невидимая область наведения отделена от видимого SVG-контура. Синяя заливка не накладывается на фотографию; GPU, RAM, блок питания, исходный PNG и Lite не менялись.
- CPU показан тонкими боковыми дугами как **расположение под кулером**, без многоугольника на вентиляторе. Охлаждение обведено по видимым краям радиатора, рамки кулера и тепловых трубок. Для платы применены раздельные отрезки видимого края, не закрашивающие соседние детали. Для M.2 обведена видимая часть радиатора. Для трёх фронтальных вентиляторов голубые эллипсы лежат на существующих светодиодных кольцах, сохраняя текстуру лопастей и сетки.
- Карточки соединяются с выбранными областями тонкой линией. Линия и контуры масштабируются по фактическому положению изображения и карточки; пересчёт происходит при взаимодействии и изменении размера, в простое постоянного цикла нет. Контур появляется за 200 мс. По дополнительному замечанию владельца свечение и яркость увеличены; Balanced остаётся сдержаннее Performance. Уменьшение движения отключает переход.

## Скриншоты для приёмки

Реальные снимки Edge/Playwright после загрузки локального изображения с тестовым IPC fixture. Это не снимки нативного WebView2 и не замер оборудования.

| Компонент | Performance · Обзор | Performance · Мой компьютер | Balanced · Обзор | Balanced · Мой компьютер |
|---|---|---|---|---|
| CPU | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-overview-cpu-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-computer-cpu-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-overview-cpu-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-computer-cpu-refined.png) |
| Охлаждение | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-overview-cooling-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-computer-cooling-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-overview-cooling-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-computer-cooling-refined.png) |
| Материнская плата | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-overview-motherboard-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-computer-motherboard-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-overview-motherboard-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-computer-motherboard-refined.png) |
| Вентиляторы | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-overview-fans-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-computer-fans-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-overview-fans-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-computer-fans-refined.png) |
| Накопитель | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-overview-storage-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/performance-computer-storage-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-overview-storage-refined.png) | [Снимок](../docs/design/screenshots/digital-pc-profiles/balanced-computer-storage-refined.png) |

## Проверки и ограничения

- `pnpm check`: код 0; 51 тест Core, 1 тест desktop, 14 Vitest, Cargo fmt/check/Clippy, TypeScript, ESLint, Vite production frontend build и проверка состава визуальных ресурсов.
- `digital-pc-profiles.spec.ts`: 13/13. Проверены обе вкладки, три профиля, обе темы, клавиатура, Escape, reduced motion, ширины 1440/1024/720, отсутствие горизонтального переполнения и прозрачность интерактивной подложки при активной подсветке.
- Проверка расположения контуров сделана по исходному PNG 1312×1199 и скриншотам. Карточка не выдаёт концептуальную иллюстрацию за реально обнаруженное оборудование. Право публичного распространения исходного PNG остаётся неподтверждённым, как записано в `DIGITAL_PC_IMAGE_0.0.7.md`; публичный релиз блокирован до решения владельца.
