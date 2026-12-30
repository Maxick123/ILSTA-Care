# Прототипы диагностики ILSTA Care (research)

Изолированные, **только читающие** прототипы для Phase 02. Они не входят в workspace приложения, не
используются в сборке продукта и не содержат продуктовой логики. Цель — проверить, какие данные
реально доступны на Windows 10/11 без прав администратора и без сторонних драйверов, и зафиксировать
точный формат доказательств.

**Статус:** исследовательский код, не production. Нет retry, отмены, UI-потока, тестов и ограничения
ресурсов. Копировать в `crates/` нельзя — см. [IMPLEMENTATION_HANDOFF.md](../../docs/research/diagnostics/IMPLEMENTATION_HANDOFF.md).

## Что здесь есть

```
powershell/
  IldEvidence.ps1          # общая модель доказательств + классификация ошибок + обезличивание
  Invoke-IldInventory.ps1  # инвентаризация: ОС, плата, CPU, RAM, GPU, диски, сеть, батарея, TPM, Secure Boot
  Invoke-IldHealth.ps1     # здоровье: память, SMART, thermal, журналы событий, устройства, защита, обновления
rust/ild-proto/
  src/smbios.rs            # разбор сырой SMBIOS через GetSystemFirmwareTable('RSMB')
  src/cpu.rs               # CPUID: бренд, фичи, кэш, гипервизор
  src/gpu.rs               # DXGI: адаптеры, LUID, бюджет VRAM
  src/pdh.rs               # PDH через PdhAddEnglishCounter, включая thermal zone и GPU Engine
  src/storage.rs           # IOCTL StorageDeviceProperty, NVMe SMART log 02h, ATA SMART
results/                   # фактические прогоны на тестовом ноутбуке (обезличены)
```

## Требования

- Windows 10/11.
- PowerShell 5.1 (входит в Windows). PowerShell 7 не требуется.
- Rust stable + MSVC для `ild-proto` (сборка проверена на 1.100.0).
- Права администратора **не нужны**; часть показателей намеренно останется `denied`.

## Запуск

```powershell
# инвентаризация (~13 с на тестовом ноутбуке)
powershell -NoProfile -ExecutionPolicy Bypass -File .\powershell\Invoke-IldInventory.ps1 -OutFile .\results\inventory.json

# здоровье, окно 30 дней (~19 с)
powershell -NoProfile -ExecutionPolicy Bypass -File .\powershell\Invoke-IldHealth.ps1 -Days 30 -OutFile .\results\health.json

# прямые Win32-пробы
cargo run --release --manifest-path .\rust\ild-proto\Cargo.toml -- all
```

Выход — UTF-8 JSON: `ild.diagnostic-run/1` с массивом записей `ild.evidence/1` и списком `gaps`.
Идентификаторы оборудования по умолчанию обезличиваются (`<redacted>`); для приватного локального
исследования обезличивание можно отключить (`Write-IldReport -Redact $false`).

## Фактические результаты (29.11.2026, Windows 11 26H2, build 26300, без администратора)

| Проверка | Результат | Файл |
|---|---|---|
| Инвентаризация, 18 записей | 16 `ok`, 2 `denied` (TPM, Secure Boot), ~13 с | `results/inventory.json` |
| Health, 24 записи | 18 `ok`, 4 `denied`, 2 `unavailable`, ~19 с | `results/health.json` |
| SMBIOS raw | 2560 байт, AMD64-таблица разобрана, 2 × 8 ГБ DDR4-3200 | `results/all.json` → `smbios` |
| CPUID | i5-1135G7, кэш L1D 48 КБ / L1I 32 КБ, бит гипервизора отсутствует | `all.json` → `cpu` |
| DXGI | 3 адаптера (2 дубликата Intel Iris Xe, разные LUID), VRAM-бюджет 7,79 ГБ | `all.json` → `gpu` |
| PDH | 7/7 счётчиков через English API; thermal zone `\_TZ.TZ01` = 361 K | `all.json` → `pdh` |
| Хранилище | `StorageDeviceProperty` получен; NVMe SMART — `denied` | `all.json` → `storage` |
| События | Kernel-Power 41 ×7, `disk` 51 ×5, `Application Error` ×1, WHEA 0, BugCheck 0 | `results/health.json` |
| Батарея | design 41 428 mWh, full 31 584 mWh, 730 циклов (23,8 % потери, производное) | `results/inventory.json` |

## Что прототипы сознательно не делают

- не устанавливают драйверы и не повышают права;
- не запускают стресс-тесты, `chkdsk /f`, `sfc /scannow`, `mdsched`;
- не пишут в журнал, реестр, настройки или файлы пользователя;
- не отправляют данные в сеть;
- не читают дампы BSOD и не загружают сторонние SDK.

## Ограничения

- Один ноутбук, один NVMe, только Intel iGPU: выводы о NVIDIA/AMD GPU, HDD и десктопных платах —
  гипотезы до испытаний на матрице (`docs/research/diagnostics/TEST_MATRIX.md`).
- SMART с правами администратора, температура пакета CPU, обороты вентиляторов — **NOT RUN/BLOCKED**.
- ATA SMART реализован, но не выполнялся (нет ATA-накопителя в среде).
- `results/*.json` содержат значения одной машины; серийные номера, MAC и UUID заменены на `<redacted>`.
