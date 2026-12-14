# Final Foundation Gate 0.0.8

## Result

**FAIL / NOT READY FOR MERGE.** FR-086 имеет приоритет P0 и не удовлетворяет критерию приёмки полностью. Аппаратные и изолированные эксплуатационные доказательства также отсутствуют. Владелец 14.12 подтвердил: IPC загрузок оставить закрытым до утверждения адресатов.

## Evidence

- `pnpm check`: PASS — version sync, fmt/check/test/clippy, TypeScript, ESLint, 14 Vitest tests, frontend build.
- Rust: 70 core PASS, 1 отдельный 64 MiB benchmark игнорируется штатным прогоном и запущен вручную (PASS); 3 desktop tests PASS.
- Playwright: 67/67 PASS, повторный прогон 14.12 после backend-изменений (5,5 мин).
- `pnpm build`: PASS — EXE and NSIS generated.
- Dependency audits: PASS for known vulnerabilities (see security report).
- Cache regression suite: PASS for atomic refresh, locked writers, ownership-safe expiry.
- GitHub Actions двух запусков для коммита `2b1eab6`: `49141818039` и `49141821420` завершились `success` (checks и postgres-migrations).
- Дополнение 14.12: `pnpm check` после изменений прошёл (70 core, 3 desktop, 14 frontend), production EXE и NSIS собраны. CI для ранее отправленного `50a7e92` прошёл в двух workflow; CI финального нового коммита ожидается после push. Артефакты текущей локальной сборки: EXE SHA-256 `12ED9E6B59F641EB9DF4335B7F87BAA70B01A6FE794D4E3184D04E860C68DDBB`, NSIS SHA-256 `04373CB76F109D54E7A889C024CFE0A7E9DA55036E155A057F73B4BEA6FCC53F`.
- Production EXE запущен непосредственно без dev-сервера (PID 6744, процесс работал через 5 секунд, Private Bytes 5,14 MiB для host PID); штатное закрытие завершилось кодом 0. Это smoke процесса, не проверка UI-загрузок.
- Непрерывный production-прогон 60 минут: приложение работало, число процессов оставалось 8, Private Bytes 328.81 → 299.80 MiB; подробные 15/30/60-минутные точки и WebView2 PID — в `PERFORMANCE_BENCHMARK_0.0.8.md`.

## Open gates

Дополнительные ручные процедуры QA-001–QA-004 и оставшиеся FR-086 сценарии: `MANUAL_FOUNDATION_CHECKS_0.0.8.md`. Внутренний `download.rs` проходит 14 реальных HTTP/прокси тестов: streaming/SHA-256, Range после перезапуска, обрыв с возобновлением, игнорирование и 416 Range, смена ETag, отсутствие валидатора, DNS, read timeout, недоступный proxy, отмена ответа и backoff, межпроцессная блокировка, scheduler cancellation/LocalStore. Отдельный 64 MiB прогон пройден. Отсутствуют production IPC/UI, проверка системного прокси с авторизацией и физический disk-full; поэтому FR-086 остаётся FAIL.

QA-001 weak hardware: **NOT VERIFIED**. QA-002 physical DPI 125/150/200%: **NOT VERIFIED**; текущий desktop показывает 96 DPI (100%). QA-003 physical offline: **NOT VERIFIED**, отключение активного Ethernet/Tailscale/tun0 затронет рабочие соединения. QA-004 isolated 60-minute production run: **BLOCKED** из-за занятого рабочего стола; не изолированный часовой прогон завершился и задокументирован отдельно. FR-086 real proxy/resumable transport: **FAIL**. Public asset rights/signing and yanked/unmaintained dependency decisions remain release risks.

FR-086: `connectivity.rs` ограничивает повторы, тайм-ауты и отмену; `download.rs` открывает HTTP/HTTPS-сокет, сохраняет `.part`, продолжает через Range и возвращает типизированную причину отказа. Circuit breaker сохраняется по endpoint между задачами. Core Runtime scheduler и каталог LocalStore подключены через Rust API; Security Layer не открывает произвольный URL/путь в IPC. Не проверены connect timeout на контролируемом blackhole, физический ENOSPC, аутентификация системного proxy, production WebView UI при зависшем канале и полный lifecycle через Tauri IPC. Поэтому P0 остаётся FAIL. Исторический 60-минутный production-прогон не повторялся.

No merge to `main` is performed. The branch is suitable for owner review and targeted follow-up, not Foundation closure.
