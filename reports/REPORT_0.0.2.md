# Отчёт ILSTA Care 0.0.2 — Architecture

**Дата:** 28.11.2026. **Фаза:** 01 Foundation. **Источник:** [Master Development Plan](../docs/source/ILSTA_Care_Master_Development_Plan.docx), редакция 28.11.2026, исходный SHA-256 `1F2B044EA657306B4F820D2A8D73BE42EC1943E4D08F9CD6FB04F8D9EB97DB1A`; [реестр 79 требований](../docs/REQUIREMENTS.md); [риски](../docs/RISKS_AND_DECISIONS.md). Версия проекта `0.0.2`. Функциональный код, серверы и зависимости не создавались.

## Проверка входного этапа

Перед проектированием прочитаны 29 разделов и три подпункта §29 плана, 0.0.1 спецификации, реестр, дорожная карта и риски. Исходный функциональный охват сохранён. В 0.0.1 обнаружен один цикл ссылок `FR-022 ↔ NFR-001`: целевой ресурсный норматив ошибочно зависел от мониторинга. Зависимость у `NFR-001` удалена; ID, текст, приоритет и критерий не менялись. Отчёт 0.0.1 остаётся историческим снимком и не утверждает отсутствие циклов. Других удалённых требований нет. Региональные версии плана сохранены в ROADMAP.

## Принятые решения

В [ARCHITECTURE](../docs/ARCHITECTURE.md) описаны 21 логический компонент, 12 процессов/режимов исполнения, границы доверия и сборки, Core Runtime, bounded Event Bus с SQLite outbox, Module Manager с DAG, локальный versioned IPC, Policy/Privileged Executor, доказательная диагностика, ремонт и проверка, Digital PC 2D/3D, AI Tool Broker/RAG/model router, Adaptive Runtime, локальные данные, копии/WinRE, Regional/Connectivity Engines, Crash Reporter и модульный backend/Developer Center. [TECH_STACK](../docs/TECH_STACK.md) закрепляет направление Rust/Tauri/React, SQLite, NestJS/PostgreSQL и S3-compatible port с условиями допуска. 12 [ADR](../docs/ADR.md) перечисляют альтернативы, плюсы, минусы и rationale. Принятие решения не подтверждает его фактическую производительность или доступность на каждом ПК.

Выделены ограничения сторонних компонентов: Windows 10 после обычного окончания поддержки требует отдельной матрицы риска; WebView2 требует офлайн-пути установки; LibreHardwareMonitor MPL-2.0 и отдельные лицензии его частей требуют учёта; smartmontools GPLv2 не включён в базовый комплект; MinIO AGPLv3 с архивированным upstream не выбран как серверное умолчание. Актуальность проверена по ссылкам на официальные страницы в `TECH_STACK.md`; окончательные условия распространения и конкретные версии проверяются перед интеграцией.

## Изменённые и новые файлы

Изменены: `VERSION`, `README.md`, `AGENTS.md`, `CHANGELOG.md`, `ROADMAP.md`, `docs/ARCHITECTURE.md`, `docs/TECH_STACK.md`, `docs/REQUIREMENTS.md` (только одна ошибочная зависимость), `docs/RISKS_AND_DECISIONS.md`, `docs/SECURITY.md`, `docs/PERFORMANCE.md`, `docs/DIAGNOSTICS_SPEC.md`, `docs/REPAIR_SPEC.md`, `docs/DESIGN_SYSTEM.md`, `docs/AI_SPEC.md`, `docs/BACKUP_SPEC.md`, `docs/RECOVERY_SPEC.md`, `docs/CLOUD_SPEC.md`, `docs/FEEDBACK_SPEC.md`, `docs/TESTING.md`. Созданы: `docs/ADR.md`, `docs/ARCHITECTURE_DIAGRAMS.md`, `docs/ARCHITECTURE_TRACEABILITY.md`, `reports/REPORT_0.0.2.md`. Продуктовая спецификация и другие документы 0.0.1 остаются действующими.

## Диаграммы

В [ARCHITECTURE_DIAGRAMS](../docs/ARCHITECTURE_DIAGRAMS.md) приведены семь Mermaid-диаграмм: C4 Context, C4 Container, C4 Component, Process Architecture, Data Flow, Security Boundaries, Deployment. Они представляют проектные потоки и не подтверждают, что компоненты уже работают.

## Результат архитектурного ревью

| Проверка | Результат |
|---|---|
| Трассировка требований | 79 из 79 ID имеют строку в [матрице](../docs/ARCHITECTURE_TRACEABILITY.md); пропусков/лишних/дублей нет. |
| Зависимости требований | Цикл 0.0.1 исправлен; после исправления граф без циклов. |
| Зависимости компонентов | 21 компонент; направленный граф без циклов при принятой модели composition root/портов. `Guide/Screen → UI` заменено на проекцию в UI. |
| Безопасность | Все mutating пути на диаграмме/в тексте проходят Policy, отдельное подтверждение и privileged executor; доказательство защищённого consent broker ещё требуется. |
| Офлайн и отказ | Облако/LLM/видео не находятся на критическом пути локальных функций; optional модуль может стать unavailable без остановки Core. Это свойство проекта, не прошедший E2E тест. |
| Данные | Один writer SQLite, outbox, idempotency, checkpoint и проверка restore описаны; power-loss/миграции не испытаны. |
| Mermaid и ссылки | Проверены число/названия диаграмм, Markdown-ссылки и структура fence; визуальный рендер диаграмм не проводился. |
| Реальные тесты | Не проводились: в 0.0.2 нет функционального кода, серверов и стенда. |

## Открытые gates и вопросы

В [реестре](../docs/RISKS_AND_DECISIONS.md) открыты R-01–R-20 и Q-01–Q-19. До небезопасных операций нужны proof of concept защищённого consent broker, IPC/identity тесты и threat review; до поставки — SBOM и лицензии; до облака — ключи, RPO/RTO, два домена отказа, регион/персональные данные/платежи, стоимость и конкретные провайдеры; до публичных обещаний — измерения на слабом ПК, UX и точность диагностики/ИИ. Версионное размещение Crash/Feedback/Developer Center до beta остаётся Q-10, функционал не исключён.

## Готовность

**Архитектурный baseline 0.0.2 готов к ревью владельцем.** Документы достаточны для планирования workspace и технических spikes с сохранением 79 требований. Условные решения не являются гарантией результатов и требуют указанных gates на этапах реализации. `VERSION` установлен в `0.0.2`; `0.0.3 — Workspace` не начата и требует отдельного подтверждения владельца.
