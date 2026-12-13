# Performance Benchmark 0.0.8

Измерительный скрипт: `scripts/qa/measure-foundation.ps1`. Он измеряет дерево дочерних процессов, Private Bytes, Working Set, CPU и доступные GPU counters; Working Set может учитывать shared pages повторно, GPU `null` означает отсутствие счётчика.

Production 0.0.8, 60 секунд, обычный не изолированный рабочий стол:

- first HWND: зафиксирован в `production-default-60s-metadata.json`;
- в конце: 8 процессов, Private Bytes 326.91 MiB;
- артефакты: `reports/measurements/0.0.8/production-default-60s-*`;
- GPU counters записаны отдельно и не интерпретируются как общая загрузка GPU.

Историческая точка 0.0.7 сохранена в `baseline-007-performance-*`. Сопоставление не является лабораторным A/B: desktop не изолирован и в baseline параллельно выполнялись проверки. Обязательные 15/30/60-минутные изолированные прогоны QA-004, сравнительная матрица слабого ПК и реальный VRAM остаются NOT VERIFIED/BLOCKED, поэтому Foundation не объявляется закрытой.

## Продолжительный production-прогон 13.12.2026

Запущен стандартный EXE SHA-256 `8F82B538BD9E5B4D74504DCEBD797B3FDB7A27BBA72DD8A18E17F00802E6F6A0`. Измерение присоединено к уже работающему PID 29264 и продолжалось 3600 секунд, с шагом 60 секунд. Это одна непрерывная сессия с точками 15/30/60 минут, не три независимых прогона. Другие приложения присутствовали на рабочем столе.

| Время | Private Bytes, MiB | Working Set, MiB | GPU dedicated, MiB | CPU, % машины | Процессов |
|---|---:|---:|---:|---:|---:|
| 0 мин | 328.81 | 421.66 | 150.34 | не определён на первой выборке | 8 |
| 15 мин | 329.01 | 365.85 | 150.34 | 0 на интервале | 8 |
| 30 мин | 331.10 | 360.02 | 150.34 | 0 на интервале | 8 |
| 60 мин | 299.80 | 415.93 | 107.89 | 0 на интервале | 8 |

На 60-й минуте дерево включало host, crash watcher, GPU и renderer WebView2 и четыре дополнительных `msedgewebview2.exe`; подробные значения по PID находятся в `production-60min-attached-processes.csv`. Падение Private Bytes в последние минуты и сохранение восьми процессов не показывают неконтролируемого роста за этот час. Это idle-наблюдение на одном ПК: активное переключение разделов, холодный старт и изолированное QA-004 не доказаны им. `GpuMaxEnginePercent` — максимальный отдельный engine counter, а не суммарная нагрузка GPU.

Сырые файлы: `production-60min-attached-metadata.json`, `production-60min-attached-summary.csv`, `production-60min-attached-processes.csv` в `reports/measurements/0.0.8/`.
