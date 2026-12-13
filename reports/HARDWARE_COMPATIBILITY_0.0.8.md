# Hardware Compatibility 0.0.8

Реально доступный стенд: Windows 11 Pro x64 build 10.0.26300, 12 logical CPU, 16 GiB RAM, NVIDIA RTX 3060 Ti driver 32.0.16.2101. Production запускается и browser/desktop checks проходят на этом стенде.

| Сценарий | Статус |
|---|---|
| Дискретная GPU (текущий RTX 3060 Ti) | PASS, ограниченный стенд |
| 2–4 GiB / iGPU / ноутбук / батарея | NOT VERIFIED |
| Windows DPI 100/125/150/200 на физических дисплеях | NOT VERIFIED; browser simulation passed |
| Физическое отключение сети | NOT VERIFIED; browser offline fixture passed |
| Ограниченные ресурсы и VRAM | NOT VERIFIED |

Нельзя выдавать текущий стенд или Playwright-эмуляцию за полную матрицу совместимости.
