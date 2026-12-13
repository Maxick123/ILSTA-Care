# Performance Benchmark 0.0.8

Измерительный скрипт: `scripts/qa/measure-foundation.ps1`. Он измеряет дерево дочерних процессов, Private Bytes, Working Set, CPU и доступные GPU counters; Working Set может учитывать shared pages повторно, GPU `null` означает отсутствие счётчика.

Production 0.0.8, 60 секунд, обычный не изолированный рабочий стол:

- first HWND: зафиксирован в `production-default-60s-metadata.json`;
- в конце: 8 процессов, Private Bytes 326.91 MiB;
- артефакты: `reports/measurements/0.0.8/production-default-60s-*`;
- GPU counters записаны отдельно и не интерпретируются как общая загрузка GPU.

Историческая точка 0.0.7 сохранена в `baseline-007-performance-*`. Сопоставление не является лабораторным A/B: desktop не изолирован и в baseline параллельно выполнялись проверки. Обязательные 15/30/60-минутные изолированные прогоны QA-004, сравнительная матрица слабого ПК и реальный VRAM остаются NOT VERIFIED/BLOCKED, поэтому Foundation не объявляется закрытой.
