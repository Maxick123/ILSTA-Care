# Дорожная карта ILSTA Care

Источник: [Master Development Plan](docs/source/ILSTA_Care_Master_Development_Plan.docx), разделы 21, 22, 26 и 29.2. Версии и состав сохранены; сроки — предварительные оценки плана, а не обещанные даты. Владелец подтвердил начало `0.0.3 — Workspace`. Переход к `0.0.4 — Core Runtime` требует отдельного подтверждения после ревью рабочего окружения.

| Фаза | Версии и результаты | Условие выхода |
|---|---|---|
| 01 Foundation | **0.0.1** Product Specification (готово); **0.0.2** Architecture (готово); **0.0.3** Workspace (текущий этап: монорепозиторий, сборка, первое окно); **0.0.4** Core Runtime (после подтверждения); **0.0.5** Security Foundation; **0.0.6** Adaptive Runtime; **0.0.7** Design System; **0.0.8** Storage & Logging; **0.0.9** Foundation QA; **0.0.10** Regional Adaptation Architecture | Стабильный запуск, минимальные права, управление задачами и ресурсами; обоснованный региональный проект. |
| 02 Diagnostics | **0.1.0** Hardware Discovery; **0.1.1** Sensor Integration; **0.1.2** Storage Diagnostics; **0.1.3** CPU & GPU; **0.1.4** RAM & Peripherals; **0.1.5** Hardware Health; **0.2.0** Windows Diagnostics; **0.2.1** Event Analysis; **0.2.2** Crash Analysis; **0.2.3** Diagnostic Intelligence; **0.2.4** Diagnostics QA | Различение подтверждённых проблем, гипотез и отсутствующих данных. |
| 03 Digital Experience | **0.3.0** Digital PC 2D; **0.3.1** Component Builder; **0.3.2** Digital PC 3D; **0.3.3** Live Telemetry; **0.3.4** UX & Rendering | Адаптивная модель и проверка нагрузки. |
| 04 Repair & Optimization | **0.4.0** Repair Framework; **0.4.1** Rollback Engine; **0.4.2** Windows Repair; **0.4.3** System Optimization; **0.4.4** Guided Repair; **0.4.5** Repair QA | Проверка результата, риска и доступного отката. |
| 05 Applications & Drivers | **0.5.0** App Doctor; **0.5.1** Dependency Manager; **0.5.2** Driver Manager; **0.5.3** Application Adapters; **0.5.4** Software Manager | Диагностика распространённых сбоев и установка совместимых зависимостей. |
| 06 Network & Gaming | **0.6.0** Network Diagnostics; **0.6.1** Router Discovery; **0.6.2** Router Assistant; **0.6.3** Gaming Engine; **0.6.4** Network & Gaming QA; **0.6.5** Connectivity Engine; **0.6.6** Fallback Download Sources | Стабильность сети, игровая диагностика и отказоустойчивые каналы. |
| 07 Intelligence | **0.7.0** Knowledge Base; **0.7.1** AI Gateway; **0.7.2** Tool Orchestration; **0.7.3** Contextual Assistant; **0.7.4** Video & Guide; **0.7.5** Screen Assistant; **0.7.6** AI Safety; **0.7.7** Multi-model AI Gateway; **0.7.8** Extended Offline Mode | ИИ основан на данных и не исполняет опасные шаги сам; сбои API переживаются. |
| 08 Backup & Recovery | **0.8.0** Local Backup; **0.8.1** Restore Engine; **0.8.2** Windows Recovery; **0.8.3** Windows Installer; **0.8.4** Recovery Environment | Подтверждённое восстановление тестовых данных после чистой установки. |
| 09 Cloud Platform | **0.9.0** Cloud Foundation; **0.9.1** ILSTA Account; **0.9.2** Cloud Backup; **0.9.3** Cloud Restore; **0.9.4** Billing; **0.9.5** Regional Cloud Infrastructure; **0.9.6** Russian Payment Systems | Восстановление после обрыва, отказа сервера и переустановки. |
| 10 Release Engineering | **0.10.x** Hardening и региональные/отказоустойчивые тесты; **1.0.0-alpha** Closed Alpha; **1.0.0-beta** Public Beta; **1.0.0-rc** Release Candidate; **1.0.0** Stable | Аудит, нагрузочные, восстановительные, региональные и пользовательские испытания; критерии [TESTING](docs/TESTING.md). |

**Параллельный сквозной поток:** краш-отчёты, ручные баг-репорты, Feedback Center и Developer Center из запроса владельца. Конкретные версии для них в Master Development Plan не названы; определить в `0.0.2` без исключения из 1.0. Предлагаемая зависимость: согласия и телеметрия после `0.0.5/0.0.8`, интерфейс обращений после основания облака, инструменты команды до публичной beta. Это предложение, не изменение исходных номеров версий.

## После 1.0

`1.1` база оборудования; `1.2` прогнозирование неисправностей; `1.3` расширение адаптеров приложений; `1.4` регулярное облачное резервирование; `1.5` голосовой помощник; `1.6` домашние сети; `1.7` SDK; `1.8` семейное управление; `1.9` корпоративные устройства; `2.0` мультиплатформенная архитектура; далее ILSTA Care Business. Сохранены также функции SDK/регулярного резервирования, упомянутые в ранних разделах плана: базовые контракты могут появиться до 1.0, а расширение — в указанных версиях.

## Планирование ресурсов

Оценки фаз из плана, мес.: фундамент 1,5; диагностика 3; Digital PC 2; ремонт 3; программы/драйверы 2,5; сеть/игры 2; ИИ/инструкции 3; Backup/Recovery 3; облако 2,5; стабилизация 3. Сумма не равна календарному сроку из-за возможного перекрытия. Ориентиры плана: один разработчик в свободное время 3–5+ лет, с активным ИИ 2–3+ года, команда 3–5 человек 12–24+ месяца, 8–12 человек 9–18+ месяцев. Эти оценки следует пересчитать после архитектуры, прототипов аппаратной совместимости, затрат облака и распределения команды.
