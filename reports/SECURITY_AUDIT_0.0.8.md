# Security Audit 0.0.8

Предыдущий статический аудит 0.7 (`baf32fff-7a5f-49f0-a4f8-e82518ce002e`) не выявил подтверждённого attacker-impact дефекта. В 0.0.8 повторно проверены изменённые области.

## Dependency advisories

- `pnpm audit --json`: 0 advisories после exact overrides `cross-spawn@7.1.1` и `minimatch@11.0.12`.
- `cargo audit --json`: 0 vulnerabilities после `serde_json` 1.0.157. Остались informational warnings: unmaintained `chrono` и yanked registry packages; они не скрыты и требуют отдельного решения обновления.
- Raw evidence: `reports/measurements/0.0.8/npm-audit-final.json`, `cargo-audit-final.json`.

## Runtime/security controls

Новая зависимость `reqwest 0.13.5` (локальный Cargo.toml: MIT OR Apache-2.0) использует TLS с проверкой сертификатов, запрещает redirect в transport; manual proxy URL с userinfo отвергается, секреты прокси не сохраняются и не логируются. `cargo audit` после добавления показал 0 известных vulnerabilities. Перед подключением к IPC требуется доверенный allowlist адресатов и безопасная модель хранения credentials; произвольный URL/путь в IPC не открыт.

PASS: typed nullable resource-pressure field, read-only Windows memory notification with RAII handle, cache file lock and atomic same-directory rename, input validation and existing consent/CSP/capability boundaries. NOT VERIFIED: physical power-loss/disk-full/ACL fault injection, real desktop crash, and public distribution signing/license gate.

Дополнение 14.12: checkpoint загрузки сохраняет SHA-256 URL вместо URL с возможными query-токенами; URL с userinfo/fragment отклоняется. Запись `.part` защищена lock, симлинки конечного файла, `.part`, checkpoint и lock отклоняются, redirect запрещён, TLS verification не отключена. Ошибки scheduler записываются только статическим кодом без URL или тела ответа. Произвольные сетевые адреса/пути через IPC намеренно не разрешены: утверждённый allowlist источников отсутствует. Это блокирует полный FR-086, а не считается PASS безопасности всего сетевого пути. Системный прокси с авторизацией и физический ENOSPC остаются NOT VERIFIED.

Advisory sources: [cross-spawn GHSA-w3gc-668g-rf8f](https://github.com/advisories/GHSA-w3gc-668g-rf8f), [minimatch GHSA-3924-r96c-gp9w](https://github.com/advisories/GHSA-3924-r96c-gp9w), [RustSec RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), [RustSec RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html).
