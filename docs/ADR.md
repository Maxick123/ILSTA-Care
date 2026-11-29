# Architecture Decision Records — 0.0.2

Статус `Accepted` означает принятый архитектурный принцип; реализация и качества не доказаны без прототипов. `Conditional` требует указанного gate до интеграции. Дата решений: 28.11.2026. Источник: Master Development Plan §3–4, §17–18, §23, §28–29 и [реестр требований](REQUIREMENTS.md). Изменение ADR требует новой записи с ссылкой на заменённую, а не тихого переписывания истории.

## ADR-0001 — Modular Monolith First для клиента

**Статус:** Accepted. **Решение:** доменные Rust-модули в `ilsta-core`; процессы выделяются только для privilege, crash isolation, тяжёлой задачи, .NET sensors и LLM. **Альтернативы:** (а) микросервисы/процесс на каждый модуль — хорошая изоляция и независимая доставка, но память/IPC/обслуживание недопустимы для Lite; (б) один процесс с UI и всем кодом — проще и меньше IPC, но UI crash и сторонний сенсор могут остановить ремонт/копию. **Мотив:** соответствует плану, минимизирует фон и сохраняет необходимые границы. **Цена:** дисциплина модульных портов и контрактов; проверка DAG в `0.0.3`.

## ADR-0002 — Процессы по границам доверия и отказа

**Статус:** Accepted/Conditional. **Решение:** UI, core, demand-start privileged service, independent crash reporter; optional worker/sensors/backup/local AI/updater/recovery/consent. **Альтернативы:** постоянные службы — быстрый старт, но фоновый расход; все задачи внутри core — меньше процессов, но сбои и тяжёлые операции блокируют. **Мотив:** требование отказоустойчивости и минимального фона. **Цена:** жизненный цикл/IPC сложнее. **Gate:** измерить суммарный idle cost и невозможность подделки consent broker до unsafe функций.

## ADR-0003 — Named Pipes и версии контрактов

**Статус:** Accepted/Conditional. **Решение:** local-only Named Pipes, явные DACL, peer identity, max frame/deadline/idempotency, отдельный endpoint privilege. **Альтернативы:** localhost HTTP — проще tooling, но лишний network listener и firewall; shared memory — низкая задержка, но сложная синхронизация/безопасность; Windows RPC — сильная системная модель, но выше начальная сложность. **Мотив:** Windows-only 1.0 и контроль прав. **Цена:** нужен security review native ACL; [Windows предупреждает о default ACL](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights). **Gate:** тесты multi-user/session, remote denial, spoofed peer, malformed frames.

## ADR-0004 — Tauri/React UI с обязательным 2D fallback

**Статус:** Conditional. **Решение:** Tauri 2/React/TypeScript для UI, SVG 2D всегда, Three.js/R3F только lazy для 3D. **Альтернативы:** Qt/native Rust UI — меньше зависимости от WebView, но больше стоимость разработки 3D/чат/локализации; Electron — общая web stack, но собственный Chromium и риск фоновой памяти. **Мотив:** ускорить UX при сохранении Rust core. **Цена:** WebView2 dependency и нужда в строгих capabilities; [WebView2 можно поставлять офлайн](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution). **Gate:** замер на 2–4 ГБ/HDD, DPI/accessibility, WebView2 offline bootstrap. Не обещать бюджет UI до измерения.

## ADR-0005 — SQLite как локальный источник истины

**Статус:** Accepted. **Решение:** один writer core, WAL, schema migrations, journal+outbox, FTS5; большие вложения отдельно. **Альтернативы:** файлы JSON — проще, но транзакции/миграции/поиск хуже; локальный сервер PostgreSQL — избыточен для ПК и фона. **Мотив:** офлайн, небольшой operational footprint, транзакционная связь задачи и события. **Цена:** дисциплина одного writer, checkpoint/backup и миграции. **Gate:** power-loss и upgrade/downgrade tests.

## ADR-0006 — Evidence-first диагностика и изолированный ИИ

**Статус:** Accepted. **Решение:** правила и корреляция формируют `Problem` с доказательствами; LLM объясняет/предлагает typed tools, но не исполняет произвольную команду. Локальные правила обязательны; LLM optional. **Альтернативы:** LLM-first — гибкость, но недоказанные диагнозы/нестабильность/offline зависимость; только правила — детерминированность, но слабее диалог и нетиповые случаи. **Мотив:** точность и безопасность при сохранении помощи. **Цена:** поддержка правил, набор оценок и model routing. **Gate:** adversarial/diagnosis/tool eval до cloud mutation.

## ADR-0007 — Policy и отдельный Privileged Executor

**Статус:** Accepted/Conditional. **Решение:** подписанный recipe → preflight/backup → план с хешем → native consent → service allowlist → receipt/post-check/rollback. **Альтернативы:** elevated UI/core — проще, но шире атака и фоновые права; запуск произвольного PowerShell — гибко, но неограниченный риск; только инструкции — безопаснее, но не выполняет заявленный автоматический ремонт. **Мотив:** безопасность без отказа от функции. **Цена:** больше контрактов, защитный consent broker. **Gate:** threat model, независимый audit, UAC/identity/rollback PoC в `0.0.5/0.4.0`.

## ADR-0008 — Adaptive Runtime как единый планировщик ресурсов

**Статус:** Accepted. **Решение:** бюджеты профиля для agent/сенсоров/worker/UI/LLM; текущая игра, батарея, нагрузка и thermal throttling динамически снижают фон. **Альтернативы:** постоянный polling — прост, но вреден слабому ПК/игре; отдельный scheduler на модуль — модульная автономия, но суммарные лимиты не соблюдаются. **Мотив:** главный продуктовый приоритет времени и стабильности. **Цена:** единая телеметрия и fairness; gate — матрица производительности.

## ADR-0009 — Версионированный manifest и клиентское шифрование копий

**Статус:** Accepted/Conditional. **Решение:** отдельный физический носитель для бесплатной копии; cloud blocks с authenticated encryption на клиенте, контрольные суммы, checkpoint, read-back/restore verification; сервер не имеет plaintext key. **Альтернативы:** server-side encryption only — проще восстановить аккаунт, но сервер видит данные; один архив без блоков — проще, но хуже возобновление; копия на тот же диск — недостаточная защита. **Мотив:** безопасность данных и региональная независимость. **Цена:** потерянный ключ невосстановим, сложный UX и metadata privacy. **Gate:** криптографический review, отказ/восстановление, юридическая проверка.

## ADR-0010 — Модульный backend и S3-compatible port

**Статус:** Accepted/Conditional. **Решение:** один deployable NestJS API + отдельный jobs worker при необходимости, PostgreSQL, S3-compatible provider interface с двумя доменами отказа. **Альтернативы:** ранние микросервисы — независимое масштабирование, но цена эксплуатации; один VPS/диск — дешевле, но single point of loss; жёсткая привязка к MinIO — быстро для dev, но [AGPLv3 и архивированный upstream](https://github.com/minio/minio). **Мотив:** функциональность без преждевременной инфраструктуры и vendor lock-in. **Цена:** границы backend-модулей и ответственность за репликацию. **Gate:** RPO/RTO, регион, лицензия, провайдер, нагрузка/стоимость.

## ADR-0011 — Региональный capability routing без ослабления политики

**Статус:** Accepted. **Решение:** signed provider catalog, health/circuit breaker, локальный fallback; переключение только внутри согласованной категории данных и с прежним уровнем TLS/подписи. **Альтернативы:** единственный глобальный поставщик — проще, но недоступность; автоматический неограниченный mirror — доступнее, но риск вредоносных пакетов/неправомерной передачи. **Мотив:** работа в России и офлайн без искусственных запретов. **Цена:** постоянный review условий поставщиков и региональные тесты. **Gate:** тесты из российских сетей и правовая оценка до релиза.

## ADR-0012 — Независимый Crash Reporter и opt-in очередь

**Статус:** Accepted/Conditional. **Решение:** отдельный процесс/spool переживает падение UI/Core, redaction+preview локально, отдельное согласие на отправку, серверный triage и RBAC Developer Center. **Альтернативы:** отправка из Core — проще, но не переживает его падение; всегда автоматическая отправка — легче аналитика, но противоречит privacy; сторонний SaaS без локальной очереди — быстро, но региональные/правовые риски. **Цена:** сложность crash handler и защита dump. **Gate:** точный объём данных, retention, согласия и security/privacy tests.
