# ILSTA Care 0.0.7 — Responsive UI and performance profiles

## Changes

- Removed the fixed `.app-shell::after` line which crossed scrolling content. Local navigation and card separators remain.
- Centralized responsive layout in `apps/desktop/src/responsive.css`: flexible page grids, wrapping controls, proportional PC and recovery art, bounded rings and charts, compact vertical rhythm and one page scroll region. The Tauri minimum window is 480 by 360 logical pixels.
- Added Auto, Lite, Balanced and Performance selection in Settings. Typed IPC checks the main window and distinct scheduling permission, applies bounded Core Runtime resource, CPU and task concurrency limits, then commits the choice to the atomic local file store. Battery or weak hardware can cap the active mode to Lite. Existing storage snapshots default to Auto.
- Kept version 0.0.7, dependencies and visual identity unchanged.

## Verification

- `pnpm check` with Node 24.22.3 returned `PNPM_CHECK_EXIT_CODE=0` on 06.12.2026. Core tests: 51 passed; desktop test: 1 passed. The storage tests include persistence, migration default and admission limits. Cargo fmt/check/Clippy, TypeScript, ESLint, 14 Vitest tests and Vite production build passed.
- Final Tauri production EXE built with `TAURI_BUILD_EXIT_CODE=0` after removing the temporary diagnostic display. `target/release/ilsta-care.exe` is 12,084,736 bytes, SHA-256 `2EED3888B715197D9D601717E04B9B0061987E9832638194FD110DBAF4BA5B26`.
- On 06.12.2026, the final EXE launched from Windows Explorer and displayed version/core 0.0.7, an active local kernel and the neutral Dashboard. The lower fixed line was absent on the observed Dashboard. Static search found no remaining `.app-shell::after` or the former fixed-line gradient in frontend source. This does not prove the absence of every local separator collision across all routes.
- A production Tauri EXE displayed version 0.0.7, neutral Dashboard and PC model without the former line. In Windows Explorer, selecting Performance persisted after closing and reopening this EXE. The battery constrained the active runtime to Lite and the screen explained that constraint. Auto was restored after the test.
- Launching the same EXE from the isolated command shell could not save the selection: the shell is denied writes to the real per-user AppData directory. This was an environment restriction, confirmed by a separate write probe. The temporary raw error display used to identify it was removed from source.
- Playwright discovered the three visual tests, but Edge closed before opening a page in the isolated environment. The 7-resolution, 5-scale test matrix is prepared, not passed. Simulated browser scale is not a physical Windows DPI test.

## Outstanding gates

- Final NSIS and install/uninstall. The isolated `makensis.exe` failed with Windows error 623 on 06.12.2026; the installed NSIS binary failed even for `/VERSION` in the same environment. The previous installer was moved to a `.unverified` sibling; no current 0.0.7 installer is verified or available. Sandbox escalation was rejected by the environment's granular approval policy despite the owner's authorization.
- Playwright Edge again closed before a test page opened in the isolated environment on 06.12.2026. The test matrix was not executed successfully. The earlier smoke covered the UI before the final generic error display was restored; a command-shell launch of the final EXE exited without a visible window, so final desktop smoke is not confirmed.
- Edge was launched from `C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe` but the Playwright browser process exited with code 0 before opening a page. Crashpad logged a closed named pipe. The Edge executable has a valid Microsoft signature. The Windows Application event log could not be read from the isolated shell (`unauthorized operation`), so the exact OS cause is not confirmed.
- Both the Tauri bundled NSIS compiler and installed `C:\Program Files (x86)\NSIS\makensis.exe` fail to start in the isolated shell with Windows error 623, even for the installed binary's `/VERSION` request. This points to process startup restrictions in the environment rather than a particular NSIS script, but the offending DLL was not identified. No Windows security setting was changed.
- `scripts/qa/finalize-0.0.7.ps1` checks the existing EXE hash, runs the remaining Playwright matrix, opens and reopens the production app for visual profile and layout inspection, bundles the verified EXE, tests isolated install/uninstall and pushes the feature branch. It preserves any stale installer as `.unverified`, writes a result JSON under `target` and fails the final acceptance marker if a gate remains open. The external run is pending.
- Full route and DPI smoke, complete overlap matrix and saved real screenshots at multiple resolutions. The Tauri desktop check above covers only the observed Dashboard and profile settings states.

This work remains on the feature branch for review. No merge or release publication is implied.
