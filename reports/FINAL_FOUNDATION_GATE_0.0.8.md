# Final Foundation Gate 0.0.8

## Result

**FAIL / NOT READY FOR MERGE.** FR-086 имеет приоритет P0 и не удовлетворяет критерию приёмки полностью. Аппаратные и изолированные эксплуатационные доказательства также отсутствуют.

## Evidence

- `pnpm check`: PASS — version sync, fmt/check/test/clippy, TypeScript, ESLint, 14 Vitest tests, frontend build.
- Rust: 56 core + 3 desktop tests PASS.
- Playwright: 67/67 PASS.
- `pnpm build`: PASS — EXE and NSIS generated.
- Dependency audits: PASS for known vulnerabilities (see security report).
- Cache regression suite: PASS for atomic refresh, locked writers, ownership-safe expiry.
- GitHub Actions двух запусков для коммита `2b1eab6`: `49141818039` и `49141821420` завершились `success` (checks и postgres-migrations).
- Непрерывный production-прогон 60 минут: приложение работало, число процессов оставалось 8, Private Bytes 328.81 → 299.80 MiB; подробные 15/30/60-минутные точки и WebView2 PID — в `PERFORMANCE_BENCHMARK_0.0.8.md`.

## Open gates

Дополнительные ручные процедуры QA-001–QA-004: `MANUAL_FOUNDATION_CHECKS_0.0.8.md`. Внутренний `download.rs` теперь проходит четыре loopback integration tests для streaming, сохранённого Range, обрыва через прокси и игнорирования Range с несовпадением SHA-256. Полная матрица отказов и интеграция Runtime/IPC ещё не подтверждены, поэтому FR-086 остаётся FAIL.

QA-001 weak hardware: **NOT VERIFIED**. QA-002 physical DPI 125/150/200%: **NOT VERIFIED**; текущий desktop показывает 96 DPI (100%). QA-003 physical offline: **NOT VERIFIED**, отключение активного Ethernet/Tailscale/tun0 затронет рабочие соединения. QA-004 isolated 60-minute production run: **BLOCKED** из-за занятого рабочего стола; не изолированный часовой прогон завершился и задокументирован отдельно. FR-086 real proxy/resumable transport: **FAIL**. Public asset rights/signing and yanked/unmaintained dependency decisions remain release risks.

FR-086: `crates/ilsta-core/src/connectivity.rs` содержит абстрактный исполнитель `run(operation)`, который ограничивает повторы, тайм-ауты и отмену, но не открывает сокет, не настраивает proxy, не хранит checkpoint/range и не возобновляет загрузку после обрыва. Существующие unit tests проверяют только искусственную операцию. Поэтому UI freeze/отмена частично доказаны, а criterion «задача отменяется или продолжает загрузку» для реальной сети не доказан. Добавление HTTP-клиента и безопасного протокола resumable download требует утверждённого endpoint trust, consent и хранения частичных файлов; в рамках узкой Foundation QA оно было бы новой сетевой функцией без её требований безопасности. Дефект оставлен FAIL, а не скрыт за тестовой имитацией.

No merge to `main` is performed. The branch is suitable for owner review and targeted follow-up, not Foundation closure.
