# Трассировка требований к архитектуре 0.0.2

Распределение всех 79 ID по новой восьмифазной дорожной карте см. в [ROADMAP_TRACEABILITY.md](ROADMAP_TRACEABILITY.md). Приведённые ниже архитектурные компоненты и gates сохраняются; номера прежних выпусков в исходных ADR и исторических отчётах описывают контекст принятия решения, актуальные сроки определяет дорожная карта.

Источник ID и критериев — [REQUIREMENTS](REQUIREMENTS.md). Здесь не повторяются формулировки требований. `C-*` определены в [ARCHITECTURE](ARCHITECTURE.md); указанный компонент отвечает за интеграцию, остальные участвуют через порты. `Gate` указывает архитектурную проверку, не результат реализованного теста. Порядок реализации остаётся в [ROADMAP](../ROADMAP.md). Сквозные функции crash/feedback/developer до beta требуют точной привязки к версии (Q-10).

| ID | Ответственный компонент | Архитектурный контракт / gate |
|---|---|---|
| FR-001 | C-01, C-02 | Единый shell и module manifest |
| FR-002 | C-02, C-08, C-10 | Workflow с шестью состояниями и journal |
| FR-003 | C-01 | Три проекции одного ViewModel |
| FR-004 | C-01, C-04 | Навигация, история и объяснимая оценка |
| FR-005 | C-01 | Тема, клавиатура, reduced motion, текстовый статус |
| FR-006 | C-01, C-06 | Canonical component graph и SVG 2D |
| FR-007 | C-01, C-05, C-06 | Lazy 3D и общая телеметрия/overlays |
| FR-008 | C-01, C-08, C-10 | ComponentViewModel → контекстная команда |
| FR-009 | C-01, C-08 | Восемь статусов, Unknown не Healthy |
| FR-010 | C-06, C-07 | Read-only discovery с provenance |
| FR-011 | C-06 | CPU/GPU sensor adapter и качество источника |
| FR-012 | C-06 | RAM inventory/evidence |
| FR-013 | C-06 | SMART/storage adapter, Unknown при отсутствии |
| FR-014 | C-06 | Board/BIOS/cooling/battery, косвенный PSU |
| FR-015 | C-06, C-07 | Peripherals/Windows device ports |
| FR-016 | C-07 | Windows Event/Update/File/BSOD ports |
| FR-017 | C-07, C-09 | Named checks для прав/реестра/процессов |
| FR-018 | C-07 | Security status read-only ports |
| FR-019 | C-02, C-05, C-06–C-07 | Mode manifest, budget и consent |
| FR-020 | C-08 | Evidence → rule → confidence; model не источник истины |
| FR-021 | C-08, C-04 | Versioned Problem schema и verification gate |
| FR-022 | C-05, C-06 | Opt-in agent и bounded polling |
| FR-030 | C-10, C-14 | Четыре уровня помощи |
| FR-031 | C-10, C-03, C-19 | Versioned recipe, plan hash, post-check |
| FR-032 | C-10, C-07 | Windows recipe catalog и platform allowlist |
| FR-033 | C-08, C-14, C-15 | Физический риск → backup/professional route |
| FR-034 | C-10, C-05 | Reversible optimization и before/after |
| FR-035 | C-13, C-05 | Frame evidence и Gaming Priority signal |
| FR-036 | C-09, C-08 | Universal app evidence adapter |
| FR-037 | C-09 | Версионированные профили 12 групп приложений |
| FR-038 | C-09, C-03 | Sandbox/signed adapter SDK после 1.0 |
| FR-039 | C-11, C-06, C-17 | Hardware ID, source/signature compatibility |
| FR-040 | C-11, C-10, C-19 | Driver install/rollback recipe |
| FR-041 | C-09, C-10, C-17 | Official installer/dependency recipe |
| FR-050 | C-12 | Локальная/внешняя network evidence |
| FR-051 | C-12 | Router version/profile adapter |
| FR-052 | C-12, C-03, C-14 | API-only mutation либо guided шаги |
| FR-053 | C-14, C-17 | Проверка источника/даты/версии, текстовый fallback |
| FR-054 | C-14, C-03 | Screen capture consent, local redaction/UIA |
| FR-060 | C-16 | Method selector и impact preview |
| FR-061 | C-15 | Separate physical device + restore verification |
| FR-062 | C-15 | Versioned selection/manifest, secret exclusion |
| FR-063 | C-15, C-04 | Checkpoints, checksums, selective restore |
| FR-064 | C-16, C-15, C-03 | Preflight barrier: image/disk/key/copy |
| FR-065 | C-16, C-15, C-11 | Post-install manifest resume и отчёт |
| FR-066 | C-20 | ILSTA account / auth server module |
| FR-067 | C-15, C-20 | Client AEAD, recovery key, cloud upload |
| FR-068 | C-20 | Quotas, retention, isolation, multi-domain objects |
| FR-069 | C-15, C-20, C-17 | Resume/idempotent cloud restore |
| FR-070 | C-20 | Payment adapter и entitlement, local free |
| FR-080 | C-18, C-03 | Tool Broker с typed schema и policy |
| FR-081 | C-18, C-17 | Provider capability router + local runtime |
| FR-082 | C-18 | AI eval gate до допуска модели |
| FR-083 | C-18, C-08 | Evidence-linked explanation/report |
| FR-084 | C-08, C-10, C-15, C-17 | Offline-first acceptance suite |
| FR-085 | C-17, C-20 | Regional provider catalog и consent scope |
| FR-086 | C-17 | Timeout/cancel/backoff/circuit/resume |
| FR-087 | C-17, C-14 | Signed fallback manifest/cache |
| FR-088 | C-21, C-03 | Independent reporter, consented queue |
| FR-089 | C-21, C-01 | Manual report preview/idempotency |
| FR-090 | C-21, C-20, C-01 | Feedback status и tenant scoping |
| FR-091 | C-21, C-20 | Developer Center/Admin API RBAC/MFA/audit |
| NFR-001 | C-05 | Профили background RAM/CPU; измерительный gate |
| NFR-002 | C-05, C-06 | Polling 60/15/5 c и bounded parallelism |
| NFR-003 | C-05, C-01, C-15 | Lazy load, pause render, streaming, rotation |
| NFR-004 | C-02, C-17 | Non-blocking queues и cancel/deadline |
| NFR-005 | C-05, C-06, C-01 | Шесть классов ПК и edge-условия матрицы |
| NFR-006 | C-02, C-03, C-15, C-18, C-20 | План тестовых слоёв и fault injection |
| NFR-007 | C-03, C-20 | Signed release gate, critical defects = 0 |
| NFR-010 | C-01, C-19 | Unprivileged UI, scoped service |
| NFR-011 | C-03, C-10, C-19 | Allowlist/consent/audit/rollback/stop |
| NFR-012 | C-03, C-11, C-17, C-19 | Signature/TLS/IPC verification |
| NFR-013 | C-03, C-14, C-21 | Consent, minimization, redaction, deletion |
| NFR-014 | C-15, C-16 | Power-loss tests, integrity, no source corruption |
| NFR-015 | C-20 | Auth/RBAC/tenant isolation/rate/audit |
| NFR-016 | C-18, C-03 | Prompt-injection and tool policy gate |
| NFR-017 | C-02, C-20 | SBOM/licensing gate per integration |
| NFR-018 | C-17, C-20 | RU network/legal/payment gate |
| NFR-019 | C-08, C-04 | Rule/version/evidence audit trail |

Трассировка покрывает все 79 исходных ID 0.0.1. Дополнительных нормативных ID в 0.0.2 не вводилось. Для 0.0.6 добавлены следующие обязанности Experience; они не меняют маршрутизацию привилегированных операций:

| ID | Компоненты | Срез |
|---|---|---|
| UX-001 | C-01 | App Shell и реестр маршрутов |
| UX-002 | C-01, C-05 | Темы, токены, reduced motion и Lite |
| UX-003 | C-01, C-05; будущий C-06 | Типовой Digital PC, 2D fallback; реальная инвентаризация позднее |
| UX-004 | C-01, C-02, C-03 | Честные проекции и отсутствие mutation IPC |
| UX-005 | C-01, C-02 | Клавиатура, адаптивная навигация и состояние ошибки IPC |
| UX-006 | C-01, C-05 | Визуальные, DPI и performance gate |

Новая пользовательская обязанность получает новый ID по `AGENTS.md`.
