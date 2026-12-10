# Архитектура ILSTA Care 0.0.2

**Статус:** проектное решение фазы 01 без реализации. Источники: [Master Development Plan](source/ILSTA_Care_Master_Development_Plan.docx) §1–29, [79 требований](REQUIREMENTS.md), [риски](RISKS_AND_DECISIONS.md). Альтернативы и мотивы — в [ADR](ADR.md), семь диаграмм — в [ARCHITECTURE_DIAGRAMS](ARCHITECTURE_DIAGRAMS.md), поимённая трассировка — в [ARCHITECTURE_TRACEABILITY](ARCHITECTURE_TRACEABILITY.md). Библиотеки и измеряемые свойства допускаются к реализации лишь после лицензионной и совместимостной проверки.

## 1. Аудит 0.0.1 и архитектурные инварианты

Сверены 29 разделов и три подраздела §29 плана, копия источника, 79 уникальных ID, дорожная карта, риски и предметные документы. Ни один ID не удалён. §25–27 плана остаются в `AGENTS.md`, `ROADMAP.md` и плане будущей структуры. Аудит документов не подменяет испытания кода.

Инварианты: локальные диагностика, правила, проверенный ремонт, оптимизация и локальная копия работают без сети, аккаунта и LLM; изменяющие операции проходят Policy и отдельный исполнитель; ИИ не исполняет произвольные команды; падение необязательного модуля даёт `Degraded/Unknown`, не останавливает клиент; операция имеет отмену либо документированную точку невозврата; облачная копия без ключа не обещает восстановления; региональный fallback не ослабляет согласие и проверку подписи.

## 2. Модульный монолит и границы компонентов

Клиент — модульный монолит доменных Rust-модулей с одним пользовательским Core Runtime. Отдельный процесс вводится только ради границы прав, сбоя, стороннего рантайма или длительной тяжёлой задачи. Experience зависит от Application API, домен — от версионированных контрактов и портов, Windows/провайдеры реализуют порты. Security Policy обязателен для команд изменения, но не зависит от Repair/AI. Пакеты из плана §20 создаются по мере реализации, без пустых crates/services.

| ID | Компонент и ответственность | Зависимости по направлению |
|---|---|---|
| C-01 | Experience: desktop UI, режимы, чат, Digital PC 2D/3D, экранный guide | C-02, read-only projections |
| C-02 | Application/Core: команды, task journal, Module Manager, Event Bus, workflow | C-03–C-21 через порты |
| C-03 | Safety Policy: права, согласие, allowlist, решение о риске, аудит | C-04 и platform identity/crypto ports |
| C-04 | Local Data: ограниченные локальные файлы, версии схем, evidence/event journal, кэш, очередь; серверный PostgreSQL | Windows storage/crypto ports; ADR-0014 |
| C-05 | Adaptive Runtime: scheduler, профили, лимиты CPU/RAM/GPU/I/O, игра/аккумулятор | C-04, системные сигналы |
| C-06 | Hardware/Sensors: discovery, CPU/GPU/RAM/storage/board/battery/peripherals | Windows API и sensor adapters |
| C-07 | Windows Diagnostics/Security: службы, файлы, update, события/BSOD, Defender/Firewall/Secure Boot | Windows API, контекст C-06 |
| C-08 | Diagnostic Intelligence: evidence, rules, correlation, confidence, `Problem` | нормализованные evidence C-06, C-07, C-09, C-12, C-13 |
| C-09 | App Doctor/Software: процессы, дампы, зависимости, профили приложений, установка ПО | Windows/официальные adapters, C-03 при изменении |
| C-10 | Repair/Optimize: рецепт, preflight, выполнение, проверка, rollback, измерение эффекта | C-08, C-03, C-19 |
| C-11 | Drivers: hardware ID, совместимость, источник/подпись, установка/откат | C-06, C-03, C-19; C-17 optional download port |
| C-12 | Network/Router: диагностика, модель/прошивка, guided/API настройка | Windows network ports, C-03; C-17 optional external test |
| C-13 | Gaming: frame metrics, bottleneck, вылеты, Gaming Priority Mode | C-06, C-09, C-05; без инъекций |
| C-14 | Guide/Screen: знания, видео, UIA/OCR/capture, пошаговая помощь | C-03; C-17 optional external source; UI получает только проекцию |
| C-15 | Backup/Restore: локальная копия, манифест, контроль целостности, cloud upload port | C-03, C-04; C-17/C-20 optional cloud port |
| C-16 | Recovery: метод, preflight, WinRE/Setup, post-install resume | C-15, C-10, C-11, C-03, C-19 |
| C-17 | Regional/Connectivity: каталог capabilities, health/fallback, cache, retry/download | C-04, C-03 для отправки данных |
| C-18 | AI/Knowledge: local rules/RAG, local/cloud router, typed tools, объяснение | C-08, C-14, C-03; C-17 optional cloud route |
| C-19 | Privileged Executor: узкие Windows mutations, receipt и проверка caller | authenticated IPC; независим от AI/UI |
| C-20 | Cloud Client: account, encrypted backup, feedback, updates, payment API | C-17, C-03, C-04 |
| C-21 | Crash/Feedback: independent spool, manual report, redaction, очередь | local spool; C-20 только с consent |

`C-08` принимает `Evidence` DTO, не импортирует движки источников. `C-10` не вызывает `C-15` изнутри транзакции: Application workflow сначала завершает копию, затем запускает ремонт. Это исключает циклы Repair↔Backup и AI↔Repair. Состояние `Unknown` не превращается в `Healthy` при отсутствии источника.

Связи `optional` являются вызовами через отключаемый порт, а не условием запуска компонента. В частности локальная копия C-15, локальная инструкция C-14 и локальные правила C-18 не ждут C-17/C-20. Композиционный C-02 регистрирует модуль при наличии capability, а не требует запуска C-03–C-21 одновременно.

## 3. Границы процессов и жизненный цикл

| Процесс | Условие запуска и граница отказа |
|---|---|
| `ilsta-care` | Tauri/WebView2 UI по запуску пользователем, без admin; падение UI не отменяет уже зафиксированную безопасную задачу Core. |
| `ilsta-core` | Пользовательский Rust host монолита по требованию UI/агента; один экземпляр на logon SID и один writer локального хранилища. После краша незавершённая mutation становится `interrupted`, без автоповтора. |
| `ilsta-agent` | Малый supervisor/таймер только при включённом мониторинге; будит Core для короткой задачи, не дублирует постоянное сканирование. |
| `ilsta-privileged` | Demand-start Windows service для разрешённой операции; узкий IPC и allowlist, без внешнего network endpoint; отказ оставляет guided/read-only. |
| `ilsta-worker` | Тяжёлые/изолированные проверки по запросу, job object, лимиты, тайм-аут; авария не валит Core. |
| `ilsta-sensors` | Опциональный отдельный .NET сенсорный адаптер; авария даёт Unknown, базовые Windows API остаются. |
| `ilsta-backup` | Длительная копия/restore с checkpoint; работа без UI — лишь по выбору пользователя. |
| `ilsta-ai-runtime` | Локальная модель по запросу; лимит RAM/GPU, выгрузка в простое и при Gaming Priority. |
| `ilsta-updater` | Проверка/установка подписанного staged update; атомарный переход и rollback, независимо от UI/AI. |
| `ilsta-recovery` | Минимальная среда WinRE/специальный режим, только при поддержанном методе. |
| `ilsta-crash-reporter` | Независимый от Core/UI локальный spool и отправка только по consent. |
| `ilsta-consent` | Подписанное native подтверждение вне WebView на конкретный план. Защищённый запуск и невозможность подделки — security spike версии 0.0.5. |

На Lite optional процессы не живут без нужной функции. `ilsta-core` и `ilsta-agent` не являются двумя постоянными сканерами. Требуемый пользователем Crash Reporter добавлен к списку процессов плана, но не меняет его функциональный объём.

## 4. Core Runtime, Event Bus и Module Manager

`Core Runtime` владеет task journal, Module Manager, Event Bus, состоянием профиля, согласиями и локальным хранилищем. Manifest встроенного/подписанного модуля: `module_id`, `api_version`, `capabilities`, `permissions`, `resource_class`, `dependencies`, `startup_mode`, `health_check`. Module Manager строит DAG, отклоняет цикл и несовместимую версию, лениво запускает модуль. Optional модуль получает `unavailable`; при остановке встроенного Rust-модуля освобождаются задачи/кэши, а не динамически выгружается библиотека. Расширяемый SDK после 1.0 требует отдельного обзора sandbox.

Событие `EventEnvelope{event_id,schema_version,kind,producer,occurred_at_utc,correlation_id,causation_id,subject_ref,privacy_class,payload}` неизменно. Команды с ответом идут через `CommandRouter`, не через broadcast. Для телеметрии bounded queue и счётчик потерь; события, состояние и durable outbox, если они относятся к одной операции, должны сохраняться в одном атомарно заменяемом локальном snapshot. Доставка at-least-once, потребитель идемпотентен по `event_id`. Локальный журнал — будущий источник истины после реализации этих типов; сохранение только настроек и bounded audit в начале 0.0.7 не означает готовность транзакций ремонта. Replay после падения не исполняет необратимое действие автоматически: сначала сверяет состояние, затем при необходимости просит новое согласие.

Task state: `queued → running → waiting_approval | paused → verifying → succeeded | partial | failed | canceled | interrupted`. Интерактивные команды, диагностика, сеть и I/O имеют отдельные bounded Tokio очереди; блокирующие Windows API уходят в контролируемый worker. Прогресс/отмена доступны до точки невозврата. `causation_id` и лимит глубины защищают от событийных петель; доменные события не используются как синхронный RPC.

## 5. IPC и версионированные контракты

UI/Core/workers обмениваются по локальному Named Pipe с явной DACL для logon SID/service SID, запретом `NETWORK`/anonymous, проверкой peer token и нужных свойств подписанного процесса. Привилегированный endpoint отдельный. Windows default ACL не используется. Управляющие сообщения: length-prefixed versioned JSON в первом выпуске, максимальный размер, deadline, cancellation, correlation ID, idempotency key и лимит параллельных запросов. Большие данные — защищённый временный файл с ACL/хешем, не unbounded pipe. Handshake согласует `protocol_version`, `schema_version`, capabilities/build; несовместимость закрывает mutations.

Базовые DTO: `DeviceRef`, `Evidence`, `Problem`, `DiagnosticRun`, `RepairPlan`, `Approval`, `OperationReceipt`, `BackupManifest`, `ProviderCapability`, `CrashEnvelope`. Каждое имеет версию схемы, stable ID, UTC time, provenance/privacy class, enum/length validation и правило backward compatibility. `Problem` сохраняет поля Master Plan. `Approval` привязано к `plan_hash`, SID, цели/физическому диску, expiry и одноразовому nonce. UI не может сам снизить уровень риска. Детали — [SECURITY](SECURITY.md).

## 6. Диагностика, действия и Digital PC

Windows WMI/CIM/SetupAPI/PDH/ETW/Event Log/SMBIOS/SMART/DXGI дают базовые read-only данные; vendor sensors идут через versioned adapter с provenance и quality. Sensor Broker нормализует единицы/время, Evidence Collector валидирует наблюдения, Rule Engine считает первопричину/confidence. LLM только объясняет результат. Нагрузочные тесты отдельны от пассивного мониторинга и требуют согласия.

Repair Engine использует подписанные версионированные рецепты: plan → preflight → policy → consent → privileged execution → verification → rollback/escalation. Optimization использует тот же путь и сравнение до/после. App Doctor имеет универсальный адаптер и версионные данные профилей перечисленных приложений; профили не содержат произвольный исполняемый код. Driver Manager сверяет hardware ID, ОС/архитектуру, официальный источник и подпись. Network Engine сначала локализует неисправность; router adapter меняет настройки только через документированный API модели/прошивки, иначе guide. Gaming Engine собирает frame metrics через разрешённые системные интерфейсы/PresentMon, без инъекции и обхода античита, и сообщает Adaptive Runtime о приоритете игры.

Digital PC: `Hardware Discovery → canonical component graph → template selector → 2D SVG / optional 3D scene → telemetry overlay`. Физическое расположение имеет provenance `inferred/manual/unknown`. 2D — полный доступный fallback; 3D asset лениво загружается после ресурсной оценки. Thermal/exploded/airflow/health/upgrade views используют один read-only `ComponentViewModel`; нажатие отправляет контекстную команду Application, не вызывает ремонт напрямую. Подробнее — [DIAGNOSTICS_SPEC](DIAGNOSTICS_SPEC.md), [REPAIR_SPEC](REPAIR_SPEC.md), [DESIGN_SYSTEM](DESIGN_SYSTEM.md).

## 7. ИИ, знания и регион

AI Orchestrator передаёт модели очищенный минимальный контекст и доказательства. Tool Broker публикует typed tools с read/write классом и валидацией аргументов; mutating tool возвращает план в Policy/consent, а не исполняет его. RAG должен индексировать версионированные подписанные правила и проверенные инструкции в локальном индексе; движок индекса и формат хранения подлежат отдельному решению до Phase 06, источник, дата, версия и цитата сохраняются. Логи, сайты, скриншоты и документы — недоверенный ввод. Provider Router выбирает локальный llama.cpp либо облачные API по capability, выбору пользователя, региону, качеству, задержке, стоимости и privacy. Connectivity Engine даёт bounded retry/circuit breaker/cancellation/resume. Смена поставщика не расширяет согласие. Локальные правила остаются доступными всегда.

Regional Adaptation Engine хранит подписанный каталог разрешённых источников ИИ, видео, обновлений, драйверов, платежей и облака; health checks не требуют скрытой геолокации. Официальные/лицензированные зеркала проверяются по подписи/хешу. Недоступное видео заменяется доступным источником или текстом, все внешние источники недоступны — локальный кэш и объяснение. Конкретные поставщики и юрисдикции — deployment gate, а не неизменное свойство продукта.

## 8. Данные, копии, recovery и сервер

Локальные файлы с одним writer (`ilsta-core`) должны хранить ограниченное состояние, журнал, durable outbox, consent, provider metadata, кэш и очередь. Версии схем, checksum, атомарная замена и резервный snapshot заменяют WAL и таблицы локальной БД; перед несовместимой миграцией требуется валидная копия и тесты восстановимости. Большие dump/ETW/backup chunks лежат отдельно с ACL/retention; журнал хранит путь/хеш. Токены — в Windows Credential Manager/DPAPI, не в открытом файле. Кэш имеет `source,fetched_at,valid_until,signature/hash,locale,compatibility,stale`. Многофайловые операции не считаются атомарными и до отдельного gate не могут обеспечивать безопасный ремонт.

Backup: discovery → выбор и проверка отдельного физического носителя → VSS/snapshot где применимо → потоковые blocks/compression → облачное per-chunk authenticated encryption → manifest/checkpoint → запись → read-back/restore verification. Локальная бесплатная копия может шифроваться по выбору; облачная шифруется всегда на клиенте. Nonce/ключ уникален на блок/версию; межпользовательская дедупликация по умолчанию запрещена. Пароли/токены не копируются автоматически. Recovery не допускает destructive шаг без проверенной копии, диска, образа, драйверов и BitLocker key. После установки manifest обеспечивает выборочное восстановление и отчёт о пропусках.

Backend — один развёртываемый **модульный сервис** `ilsta-api`: Account/Auth, Backup Metadata/Upload, Payment Adapter, AI Gateway, Knowledge/Update Catalog, Feedback/Crash, Notifications, Admin API. `ilsta-jobs` отдельно только для длительных задач. PostgreSQL хранит метаданные, транзакции, outbox, idempotency, RBAC/audit; S3-compatible storage — ciphertext chunks и очищенные вложения. Карточные данные не проходят через ILSTA, платёжный провайдер — adapter. Деление на микросервисы возможно лишь после доказанной нагрузки/границы доверия. Копии — минимум два независимых домена отказа; RPO/RTO и поставщики — открытый gate. Developer Center — отдельный web frontend к Admin API с RBAC/MFA/аудитом; пользовательский Feedback Center — UI собственных обращений.

Crash Reporter пишет минимальный envelope в собственный ACL spool независимо от Core. Отдельная очередь переживает сбой сети; redaction/preview до upload. Без consent остаётся локальный отчёт с удалением. Сервер дедуплицирует сигнатуры, связывает версии/окружения, ведёт triage и ролевой доступ. Подробнее — [BACKUP_SPEC](BACKUP_SPEC.md), [RECOVERY_SPEC](RECOVERY_SPEC.md), [CLOUD_SPEC](CLOUD_SPEC.md), [FEEDBACK_SPEC](FEEDBACK_SPEC.md).

Реализация 0.0.7 пока ограничена: `LocalStore` хранит настройки, allowlist-аудит, структурный event journal и согласованные с ним записи outbox в одном snapshot (схема 3). Миграция 1/2→3 сохраняет резервное состояние; неизвестная будущая схема блокирует запуск хранилища. Запись события в очередь возможна только явным вызовом, данные пользователя и дампы в snapshot не принимаются. Подтверждение доставленного события требует отдельного доверенного транспорта; сейчас отправка отсутствует. `ConnectivityEngine` реализует ограниченные тайм-аут, повторы, отмену и circuit breaker для явно разрешённого endpoint, но не открывает сетевые соединения и не выбирает поставщика. PostgreSQL-структура `server/postgres/0001_infrastructure.sql` предназначена только для будущего сервера и не развёрнута. Вторая копия desktop EXE может наблюдать код завершения только после локального согласия; в локальный spool попадают только версия, код и время, 16 последних записей. Сетевой отправки отчётов нет. Надёжность при внезапном отключении питания и реальная desktop-проверка требуют отдельного gate.

## 9. Проверяемость

Методики — [TESTING](TESTING.md), ресурсы — [PERFORMANCE](PERFORMANCE.md), угрозы — [SECURITY](SECURITY.md). Контракты проверяются документально: трассировка ID, DAG модулей, версии схем, сценарии отказов, направления потоков и границы прав. CPU/RAM/GPU, точность диагностики, работа WinRE/датчиков и доступность конкретных региональных поставщиков **не подтверждены** прототипом; это gates следующих версий. Любой внешний провайдер заменяем через порт.
