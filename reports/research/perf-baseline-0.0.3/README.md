# Process-tree baseline artifacts (0.0.3 debug)

Preserved before switching to the independent QA of the 0.0.6 candidate.

| File | Origin |
|---|---|
| `v003-debug-summary.csv` | `scripts/measure-process-tree.ps1`, label `v003-debug`, 23 s checkpoint, 2026-11-30T18:55:21Z |
| `v003-debug-processes.csv` | Per-process detail for the same run |
| `lite-throttled-navigation.json` | Playwright CPU-throttled (4x) section navigation, Lite fixture |
| `web-route-memory.json` | 225 route transitions, DOM/heap counters, no external requests |

Host used for these runs: Ryzen 5 5600X, 16 GiB RAM, Windows host for the Lite fixture
(2 logical CPUs / 2 GiB reported). Values are raw captures, not normalised.
