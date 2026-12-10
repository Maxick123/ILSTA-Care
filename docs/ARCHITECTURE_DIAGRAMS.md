# Архитектурные диаграммы 0.0.2

Диаграммы описывают проект, а не запущенную систему. Имена `C-*` соответствуют [компонентам](ARCHITECTURE.md). Стрелки показывают разрешённое направление вызова/данных; согласие и Policy остаются обязательными даже там, где ради читаемости линия не проведена.

## 1. C4 Context

```mermaid
C4Context
title ILSTA Care — системный контекст
Person(user, "Пользователь", "Новичок, геймер или специалист")
Person(dev, "Команда ILSTA", "Разбор ошибок и поддержка")
System(ilsta, "ILSTA Care", "Локальная диагностика, безопасный ремонт, копии и помощь")
System_Ext(windows, "Windows и оборудование", "API, устройства, WinRE")
System_Ext(providers, "Внешние источники", "ИИ, OEM, видео, обновления")
System_Ext(payments, "Платёжный провайдер", "Оплата облака")
Rel(user, ilsta, "Диагностирует, подтверждает действия, восстанавливает")
Rel(ilsta, windows, "Читает показатели; меняет только с согласием")
Rel(ilsta, providers, "Запросы с выбором и проверкой источника", "HTTPS")
Rel(ilsta, payments, "Платёжный токен/статус", "HTTPS")
Rel(dev, ilsta, "Разбирает обезличенные обращения", "Admin API")
```

## 2. C4 Container

```mermaid
C4Container
title ILSTA Care — контейнеры
Person(user, "Пользователь")
System_Boundary(care, "ILSTA Care") {
  Container(ui, "Desktop UI", "Tauri/React", "2D/3D, задачи и согласия")
  Container(core, "Core Runtime", "Rust", "Модульный монолит и локальные правила")
  Container(priv, "Privileged Executor", "Windows service", "Разрешённые изменения")
  Container(crash, "Crash Reporter", "Independent process", "Локальный spool")
  ContainerDb(local, "Local Store", "Versioned local files", "Журнал, кэш, очередь")
  Container(api, "Cloud API", "NestJS", "Account, backup, AI, feedback, payments")
  ContainerDb(pg, "Metadata", "PostgreSQL", "Аккаунты, квоты, аудит")
  ContainerDb(obj, "Encrypted objects", "S3-compatible", "Блоки копий")
  Container(admin, "Developer Center", "Web", "Triage и аналитика")
}
Rel(user, ui, "Использует")
Rel(ui, core, "Команды и проекции", "Local IPC")
Rel(core, priv, "Одобренный план", "Protected IPC")
Rel(core, local, "Read/write")
Rel(crash, local, "Очередь/спул")
Rel(core, api, "Опциональные облачные запросы", "HTTPS")
Rel(api, pg, "Метаданные")
Rel(api, obj, "Шифротекст")
Rel(admin, api, "Admin API")
```

## 3. C4 Component — Core Runtime

```mermaid
C4Component
title Core Runtime — основные компоненты
Container_Boundary(core, "ilsta-core") {
  Component(router, "Command Router", "Rust", "Валидирует команды и версии")
  Component(modules, "Module Manager", "Rust", "DAG и жизненный цикл")
  Component(tasks, "Task Scheduler", "Rust/Tokio", "Очереди, отмена, бюджеты")
  Component(bus, "Event Bus", "Rust", "Доставка событий")
  Component(policy, "Safety Policy", "Rust", "Права и согласия")
  Component(diag, "Diagnostic Intelligence", "Rust", "Evidence и правила")
  Component(repair, "Repair Workflow", "Rust", "План и проверка")
  Component(data, "Repository/Outbox", "Bounded snapshot", "Истина и replay")
}
Rel(router, policy, "Проверяет")
Rel(router, tasks, "Ставит задачу")
Rel(modules, tasks, "Лимиты/запуск")
Rel(tasks, diag, "Выполняет проверки")
Rel(tasks, repair, "Выполняет workflow")
Rel(diag, bus, "Evidence/Problem")
Rel(repair, policy, "Проверяет план")
Rel(bus, data, "Durable outbox")
Rel(tasks, data, "Checkpoint")
```

## 4. Process Architecture

```mermaid
flowchart LR
  UI[ilsta-care\nUI без admin] -->|local IPC| CORE[ilsta-core\nuser session]
  AGENT[ilsta-agent\nopt-in timer] -->|wake| CORE
  CORE -->|bounded job| WORKER[ilsta-worker]
  CORE -->|optional| SENSORS[ilsta-sensors]
  CORE -->|long task| BACKUP[ilsta-backup]
  CORE -->|on demand| AI[ilsta-ai-runtime]
  CORE -->|approved plan| PRIV[ilsta-privileged\ndemand-start service]
  CONSENT[ilsta-consent\nnative confirmation] -->|one-time approval| PRIV
  CORE -->|local spool| CRASH[ilsta-crash-reporter]
  UI -->|crash envelope| CRASH
  UPDATER[ilsta-updater] -->|signed staged update| CORE
  RECOVERY[ilsta-recovery\nWinRE if supported] -.->|verified manifest| BACKUP
```

## 5. Data Flow — диагностика и ремонт

```mermaid
flowchart LR
  OS[Windows/датчики] -->|raw readings| NORM[Sensor Broker\nnormalize/provenance]
  NORM --> EVID[Evidence Collector]
  EVID --> RULES[Rule/Correlation Engine]
  RULES --> PROBLEM[Problem + confidence]
  PROBLEM --> UI[UI / Digital PC]
  PROBLEM --> PLAN[Repair Plan]
  PLAN --> PREF[Preflight + backup verification]
  PREF --> POLICY[Policy + native consent]
  POLICY -->|approved hash| EXEC[Privileged Executor]
  EXEC --> VERIFY[Post-check]
  VERIFY -->|success| HIST[Audit/History]
  VERIFY -->|failure| ROLLBACK[Rollback or escalation]
  ROLLBACK --> HIST
```

## 6. Security Boundaries

```mermaid
flowchart LR
  subgraph B1[User session — unprivileged]
    UI[WebView UI]
    CORE[Core + Policy]
    AI[AI and untrusted RAG]
    STORE[(User files / spool)]
  end
  subgraph B2[Elevated boundary]
    CONSENT[Native consent]
    PRIV[Privileged service + allowlist]
  end
  subgraph B3[Network / cloud boundary]
    API[API Gateway + Auth]
    DATA[(Metadata + encrypted objects)]
    ADMIN[Developer Center + MFA]
  end
  UI -->|scoped local IPC| CORE
  AI -->|typed proposals only| CORE
  CORE --> STORE
  CORE -->|plan hash / ACL / peer check| PRIV
  CONSENT -->|one-time bound approval| PRIV
  CORE -->|minimal consented HTTPS| API
  API --> DATA
  ADMIN -->|RBAC + audit| API
```

## 7. Deployment

```mermaid
flowchart TB
  subgraph PC[Windows 10/11 PC]
    CLIENT[Desktop + Core + optional helpers]
    DB[(Versioned local snapshot / backup)]
    PRIV[Demand-start privileged service]
    CLIENT --> DB
    CLIENT --> PRIV
  end
  subgraph REGION[Chosen compliant region — two failure domains]
    EDGE[HTTPS edge / rate limit]
    API[Modular ilsta-api]
    JOBS[ilsta-jobs]
    PG[(PostgreSQL + backup)]
    OBJ1[(S3-compatible object A)]
    OBJ2[(Independent object copy B)]
    ADMIN[Developer Center]
    EDGE --> API
    API --> PG
    API --> OBJ1
    JOBS --> PG
    JOBS --> OBJ2
    ADMIN --> EDGE
  end
  EXT[AI/OEM/video/payment providers] <-->|adapter + TLS| API
  CLIENT <-->|optional HTTPS; resumable| EDGE
  OBJ1 -->|verified replication| OBJ2
```

Отказ одной зоны не должен уничтожать единственную облачную копию; конкретная схема репликации, RPO/RTO и местоположение выбираются после юридической и эксплуатационной проверки.
