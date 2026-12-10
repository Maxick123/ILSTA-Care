# Frontend architecture 0.0.6

## 0.0.7 responsive layout and profile selection

The App Shell owns one vertical content scroll region. `src/responsive.css` uses
the available workspace width as a CSS container and lets page grids shrink
with `minmax(0, 1fr)` and `min-width: 0`. Headings and padding scale with the
workspace, while the Digital PC vector and decorative objects retain intrinsic
proportions. The fixed `app-shell::after` line was removed: it painted over
scrolling content. Navigation and section borders remain in their normal flow.

The performance settings route exposes Auto, Lite, Balanced and Performance.
`coreBridge.ts` validates the typed `set_runtime_profile` response. The backend
authorizes this command separately from ordinary preference writes, applies
runtime scheduling and resource admission limits immediately, then persists
the selected mode in the local file store. The response carries the *active*
profile, which can remain Lite on battery power or constrained hardware. Old
version 3 preference files default to Auto. Theme, motion and profile apply
without reloading the window; Lite uses reduced animation and simpler surfaces.

The visual test matrix is in `visual/responsive-layout.spec.ts`. It exercises
all registered routes at seven screen resolutions and five simulated DPI
scales, plus sidebar expansion, live resize, theme and profile switching. A
browser viewport/device scale simulation is not a physical Windows DPI test.

**Статус:** условно принятая для внутренней разработки версия 0.0.6. Источники: [ARCHITECTURE.md](ARCHITECTURE.md) `C-01`, [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md), `FR-004/005`, `UX-001`–`UX-006`. Core Runtime и Security Layer 0.0.5 не изменялись.

| Слой | Файлы | Ответственность |
|---|---|---|
| IPC boundary | `src/coreBridge.ts`, `packages/contracts` | Только `core_status` и `runtime_capabilities` с тайм-аутом и валидацией версии/формы. |
| App Shell | `src/App.tsx` | Непрерывная навигация, тема, состояние ядра, ошибки, асинхронная загрузка. |
| Route registry | `src/navigation.ts` | Восемь направлений и вложенные hash routes, без сервера и router dependency. |
| Page compositions | `src/Pages.tsx` | Представления с честными пустыми состояниями; будущие engine actions не вызываются. |
| Digital PC | `src/DigitalPC.tsx`, `src/DigitalPCVector.tsx` | Оригинальная SVG-схема и доступные интерактивные компоненты; изоляция от диагностики. |
| Design primitives | `src/design/`, `src/styles.css` | Семантические токены, адаптивная сетка, компоненты и состояния. |

`App` запрашивает IPC после монтирования, не блокируя навигацию. Ошибки чтения отображаются с повтором. Смена маршрута не делает системного вызова. Данные возможностей ОС показываются с единицами только при наличии значения; `null` означает отсутствие сведений, а не ноль. Компонент `DigitalPC` показывает собственную статичную SVG-схему во всех профилях; фото с неподтверждёнными правами удалено из runtime. Комплектующие являются фокусируемыми интерактивными областями без наложенных кнопок. На Lite дополнительные эффекты отключаются. `prefers-reduced-motion` и пользовательская настройка отключают декоративные переходы. Сохранение темы/движения в `localStorage` не передаёт данные наружу и при ошибке хранения уступает текущему сеансу.

Маршрут раздела равен его первому экрану (`dashboard`, `diagnostics` и т. д.), вложенный маршрут — `section/name`. Неизвестный hash возвращает Dashboard. Это локальная навигация Experience; не является security boundary. Backend policy и Tauri capabilities остаются единственной границей операций. После появления реального потока диагностики его состояние должно быть отдельным типизированным контрактом, а не выводом из декоративного UI.

Визуальные Playwright тесты используют установленный Edge и изолированный IPC fixture; они пишут [browser screenshots](design/screenshots/0.0.6/README.md). Desktop smoke выполняется отдельно на Tauri с реальным ядром. Снимки не являются доказательством фактической диагностики или аппаратной совместимости.
