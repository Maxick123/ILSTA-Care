# Модель диагностических доказательств (предложение)

**Статус: PROPOSED.** Это предложение Research Lab для Phase 02. Оно не меняет существующие
контракты `Evidence`/`DeviceRef` из [ARCHITECTURE.md](../../../docs/ARCHITECTURE.md) §5 и
[DIAGNOSTICS_SPEC.md](../../../docs/DIAGNOSTICS_SPEC.md), а описывает минимальный набор полей, без
которых доказательная диагностика превращается в догадки. Принятие требует решения владельца и
отдельного этапа 0.1.4 (схема + миграция журнала).

## 1. Зачем отдельная модель

Измерения Phase 02 показали три ситуации, которые текущие формулировки не различают:

1. Датчик есть, значение получено (`ok`).
2. Датчика нет физически или прошивка его не публикует (`unavailable`).
3. Датчик есть, но у процесса нет прав (`denied`) — например, NVMe SMART без администратора.

Если все три схлопываются в «нет значения», правило не может отличить «нечего измерять» от «не хватило
прав», а интерфейс не может честно объяснить пользователю, почему показателя нет. Кроме того, значение
без источника и времени нельзя перепроверить, а без единицы измерения — сравнить с порогом.

## 2. Инварианты

| Инвариант | Следствие для реализации |
|---|---|
| Отсутствие доказательства не является доказательством нормы | `unavailable`/`denied` никогда не превращаются в `Healthy` |
| У каждого значения есть источник и время | поля `provenance` и `observed_at` обязательны |
| Единица измерения обязательна для числовых значений | `unit` из закрытого реестра |
| Причина недоступности видима пользователю | `status` + `limitation` + `rights_context` попадают в объяснение |
| Одно значение — один смысл | запрещены поля «health» без правила, рассчитавшего их |
| Производные значения помечаются | `confidence = derived` и `derivation.parent_ids` |
| Версия правил и адаптеров фиксируется | старый диагноз воспроизводим после обновления |

## 3. Схема записи

```json
{
  "schema_version": "ild.evidence/1",
  "evidence_id": "ev_01JQ8Z...",
  "run_id": "run_01JQ8Y...",
  "metric": "storage.smart.nvme.percentage_used",
  "unit": "percent",
  "value": 3,
  "value_kind": "number",
  "status": "ok",
  "confidence": "measured",
  "subject": {
    "kind": "storage",
    "device_id": "storage:nvme:511BS0512HB:SN_REDACTED",
    "display_name": "511BS0512HB",
    "identity_source": "ioctl.StorageDeviceProperty"
  },
  "observed_at_utc": "2026-11-29T19:47:10.597Z",
  "window": { "kind": "instant", "duration_ms": 0 },
  "provenance": {
    "adapter_id": "win.storage.nvme_smart",
    "adapter_version": "0.1.0-proto",
    "api": "IOCTL_STORAGE_QUERY_PROPERTY",
    "locator": "\\\\?\\PhysicalDrive0 log page 02h offset 5",
    "rights_context": "standard_user"
  },
  "privacy_class": "local_only",
  "limitation": "percentage_used is a vendor estimate, not a measurement",
  "error": null
}
```

### 3.1 Обязательные поля

| Поле | Тип | Правило |
|---|---|---|
| `schema_version` | string | `ild.evidence/1`; несовместимое изменение — только с новым major |
| `evidence_id` | string | уникальный в пределах прогона; стабильный хеш от (adapter_id, subject.device_id, metric, window) полезен для дедупликации |
| `run_id` | string | связывает записи одного запуска диагностики |
| `metric` | string | `домен.поддомен.показатель`, только `[a-z0-9_.]` |
| `unit` | string | для чисел обязательна; `"none"` для счётчиков-флагов, `"bool"` для булевых |
| `status` | enum | `ok`, `unavailable`, `denied`, `error`, `stale`, `unsupported` |
| `confidence` | enum | `measured`, `derived`, `inferred`, `none` |
| `subject` | object | `kind` + `device_id` + `identity_source` |
| `observed_at_utc` | RFC 3339 UTC | момент измерения, а не момент записи |
| `provenance` | object | `adapter_id`, `adapter_version`, `api`, `locator`, `rights_context` |
| `limitation` | string | пустая строка допустима, но поле присутствует всегда |

### 3.2 Значения `status`

| Статус | Значение | Пример из измерений |
|---|---|---|
| `ok` | получено от источника | SMBIOS type 17: 8 589 934 592 байт |
| `unavailable` | источника нет на этой платформе | `Get-StorageReliabilityCounter` без счётчиков для NVMe |
| `denied` | источник есть, прав недостаточно | NVMe SMART без администратора: `ERROR_INVALID_FUNCTION` / `ERROR_ACCESS_DENIED` |
| `error` | источник ответил ошибкой | сбой провайдера WMI |
| `stale` | данные есть, но старше допустимого окна | последняя температура измерена 10 минут назад при профиле 5 с |
| `unsupported` | показатель не определён для этого класса устройств | температура пакета CPU на платформе без доступа к MSR |

**Правила:**

- `denied` обязательно сопровождается `provenance.rights_context` и попадает в пользовательский отчёт
  как «требуются дополнительные права», а не как неисправность.
- `unavailable` и `unsupported` различаются: первое — платформа не предоставляет, второе — модель
  показателя не применима.
- `error` требует `error.message` и не повторяется автоматически без backoff.

### 3.3 Значения `confidence`

| Значение | Когда | Пример |
|---|---|---|
| `measured` | прямое измерение | `PDH \Processor Information(_Total)\% Processor Performance = 102.1` |
| `derived` | вычислено из измеренных по документированной формуле | износ батареи = 1 − full/design |
| `inferred` | выведено по эвристике, требует подтверждения | VM по двум косвенным строкам SMBIOS |
| `none` | значения нет (для `denied`/`unavailable`) | — |

Числовая «уверенность» в процентах **не** хранится в evidence: она принадлежит `Problem` и
рассчитывается правилом из набора доказательств (это соответствует ADR-0006 и
`DIAGNOSTICS_SPEC.md`).

### 3.4 Окно измерения

```json
"window": { "kind": "instant" | "interval" | "window", "duration_ms": 60000, "sample_count": 12 }
```

Для серии (`% Processor Performance` под нагрузкой) обязателен `sample_count` и правило агрегации
(`p50`/`p95`/`min`), зафиксированное в `provenance.locator` или отдельном поле `aggregation`.

### 3.5 Производные записи

```json
{
  "metric": "battery.capacity.degradation_ratio",
  "value": 0.238,
  "unit": "ratio",
  "status": "ok",
  "confidence": "derived",
  "derivation": {
    "rule_id": "bat.capacity_ratio",
    "rule_version": "1",
    "parent_ids": ["ev_…design", "ev_…full"],
    "formula": "1 - full_charge_mwh / design_mwh"
  }
}
```

`derivation.parent_ids` — обязательное поле для `derived`: без него расчёт нельзя перепроверить, а
история не воспроизводима (NFR-019).

### 3.6 `subject` и идентичность устройства

| `kind` | `device_id` | Источник идентичности |
|---|---|---|
| `cpu` | `cpu:<vendor_id>:<family_model_stepping>` | CPUID + SMBIOS type 4 |
| `gpu` | `gpu:<vendor_id>:<device_id>:<luid>` | DXGI; LUID обязателен, иначе дубликаты неразличимы (**VERIFIED**) |
| `memory_module` | `ram:<locator>:<part_number>:<serial_or_zeros>` | SMBIOS type 17 |
| `storage` | `storage:<bus>:<model>:<serial>` | IOCTL `StorageDeviceProperty` |
| `battery` | `battery:<name>:<serial>` | CIM `Win32_Battery` + `powercfg` |
| `os` | `os:<build>:<edition>` | реестр `CurrentBuild`/`EditionID` |
| `pnp_device` | `pnp:<instance_id>` | CfgMgr32 |

Правило: если поле-идентификатор содержит заглушку (`00000000`, «To be filled by O.E.M.»), оно
**не** используется в `device_id`; вместо него — индекс/локатор с пометкой `identity_quality = weak`.

## 4. Запись прогона

```json
{
  "schema_version": "ild.diagnostic-run/1",
  "run_id": "run_…",
  "mode": "quick",
  "started_at_utc": "2026-11-29T19:50:22.000Z",
  "finished_at_utc": "2026-11-29T19:50:41.000Z",
  "host": { "build": "26300", "display_version": "26H2", "edition": "CoreSingleLanguage" },
  "rights": "standard_user",
  "items": [],
  "gaps": [
    { "metric": "storage.smart.nvme", "status": "denied", "reason": "requires_elevation" }
  ],
  "budget": { "cpu_ms": 1200, "wall_ms": 19000, "cancelled": false }
}
```

`gaps` — сводка всего недоступного. Именно она формирует честный ответ пользователю: «не проверено,
потому что…», и именно её отсутствие в текущей спецификации делает невозможным требование
«отсутствие датчика не может означать Healthy».

## 5. Соответствие существующим документам

| Существующая сущность | Что добавляет модель | Риск совместимости |
|---|---|---|
| `Evidence` (ARCHITECTURE §5) | поля `status`, `unit`, `confidence`, `window`, `derivation`, `rights_context` | аддитивно; версия схемы повышается |
| `DeviceRef` | требование `identity_source` и `identity_quality` | аддитивно |
| `Sensor Broker` | правило «одно значение — один смысл», реестр единиц | уточнение поведения |
| `Problem` | не меняется; `confidence` остаётся у проблемы | нет |
| Журнал/SQLite | `evidence_id`, `run_id`, `adapter_version`, `rule_version` для воспроизводимости | требует индексов, миграции |

**Не предлагается** менять IPC-формат, добавлять поля в `Problem` или менять версии продукта в этом
этапе.

## 6. Реестр единиц (минимум)

`celsius`, `kelvin`, `mhz`, `mts`, `percent`, `ratio`, `bytes`, `mebibytes`, `hours`, `count`, `seconds`,
`milliseconds`, `watts`, `rpm`, `bitmask`, `bool`, `none`.

Правила: температура хранится в `celsius` (Kelvin конвертируется в адаптере, а не в правиле);
скорость памяти — `mts` (не `mhz`); проценты — 0…100, отношения — 0…1; `bitmask` сопровождается
`value_kind = "object"` с расшифровкой битов.

## 7. Проверка схемы

Прилагается минимальный JSON Schema (Draft 2020-12). Он проверяется в CI на фикстурах и на реальных
записях прототипов.

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://ilsta.care/schemas/ild.evidence/1.json",
  "type": "object",
  "required": ["schema_version", "evidence_id", "run_id", "metric", "unit", "status", "confidence",
               "subject", "observed_at_utc", "provenance", "limitation"],
  "properties": {
    "schema_version": { "const": "ild.evidence/1" },
    "evidence_id": { "type": "string", "minLength": 6 },
    "run_id": { "type": "string" },
    "metric": { "type": "string", "pattern": "^[a-z0-9_]+(\\.[a-z0-9_]+)+$" },
    "unit": { "enum": ["celsius", "kelvin", "mhz", "mts", "percent", "ratio", "bytes", "mebibytes",
                       "hours", "count", "seconds", "milliseconds", "watts", "rpm", "bitmask", "bool",
                       "none"] },
    "status": { "enum": ["ok", "unavailable", "denied", "error", "stale", "unsupported"] },
    "confidence": { "enum": ["measured", "derived", "inferred", "none"] },
    "subject": {
      "type": "object",
      "required": ["kind", "device_id", "identity_source"],
      "properties": {
        "kind": { "type": "string" },
        "device_id": { "type": "string" },
        "identity_source": { "type": "string" },
        "display_name": { "type": ["string", "null"] },
        "identity_quality": { "enum": ["strong", "weak", "unknown"] }
      }
    },
    "observed_at_utc": { "type": "string", "format": "date-time" },
    "provenance": {
      "type": "object",
      "required": ["adapter_id", "adapter_version", "api", "rights_context"],
      "properties": {
        "adapter_id": { "type": "string" },
        "adapter_version": { "type": "string" },
        "api": { "type": "string" },
        "api_version": { "type": ["string", "null"] },
        "locator": { "type": ["string", "null"] },
        "rights_context": { "enum": ["standard_user", "elevated", "service", "unknown"] }
      }
    },
    "limitation": { "type": "string" },
    "privacy_class": { "enum": ["public", "local_only", "personal", "sensitive"] }
  },
  "allOf": [
    {
      "if": { "properties": { "status": { "enum": ["denied", "unavailable", "unsupported"] } } },
      "then": { "properties": { "confidence": { "const": "none" } } }
    },
    {
      "if": { "properties": { "confidence": { "const": "derived" } }, "required": ["confidence"] },
      "then": { "required": ["derivation"] }
    },
    {
      "if": { "properties": { "status": { "const": "ok" } }, "required": ["status"] },
      "then": { "required": ["value"] }
    }
  ]
}
```

## 8. Примеры из реальных прогонов

**SMBIOS, модуль памяти (`ok`, `measured`):**

```json
{
  "schema_version": "ild.evidence/1",
  "metric": "ram.module.capacity",
  "unit": "bytes",
  "value": 8589934592,
  "status": "ok",
  "confidence": "measured",
  "subject": { "kind": "memory_module", "device_id": "ram:Controller0-ChannelA:8ATF2G64HZ-3G2E1:placeholder", "identity_source": "smbios.type17", "identity_quality": "weak" },
  "observed_at_utc": "2026-11-29T19:43:30.260Z",
  "provenance": { "adapter_id": "win.smbios.raw", "adapter_version": "0.1.0-proto", "api": "GetSystemFirmwareTable", "locator": "RSMB type 17 offset 0x0C", "rights_context": "standard_user" },
  "limitation": "serial is a firmware placeholder, so identity is weak",
  "privacy_class": "local_only"
}
```

**NVMe SMART без прав (`denied`, `none`):**

```json
{
  "schema_version": "ild.evidence/1",
  "metric": "storage.smart.nvme.percentage_used",
  "unit": "percent",
  "status": "denied",
  "confidence": "none",
  "subject": { "kind": "storage", "device_id": "storage:nvme:511BS0512HB:SN_REDACTED", "identity_source": "ioctl.StorageDeviceProperty" },
  "observed_at_utc": "2026-11-29T19:47:10.597Z",
  "provenance": { "adapter_id": "win.storage.nvme_smart", "adapter_version": "0.1.0-proto", "api": "IOCTL_STORAGE_QUERY_PROPERTY", "locator": "\\\\?\\PhysicalDrive0 log page 02h", "rights_context": "standard_user" },
  "limitation": "protocol-specific SMART queries need GENERIC_READ on the physical drive, which a standard user is refused (ERROR_ACCESS_DENIED 5 / ERROR_INVALID_FUNCTION 1)",
  "error": { "code": "ERROR_INVALID_FUNCTION", "win32": 1 },
  "privacy_class": "local_only"
}
```

**Thermal zone ACPI (`ok`, `measured`, с ограничением):**

```json
{
  "schema_version": "ild.evidence/1",
  "metric": "thermal.acpi_zone.temperature",
  "unit": "celsius",
  "value": 87.85,
  "status": "ok",
  "confidence": "measured",
  "subject": { "kind": "thermal_zone", "device_id": "acpi:\\_TZ.TZ01", "identity_source": "pdh.instance_name" },
  "observed_at_utc": "2026-11-29T19:45:12.000Z",
  "provenance": { "adapter_id": "win.pdh.english", "adapter_version": "0.1.0-proto", "api": "PdhAddEnglishCounterW", "locator": "\\Thermal Zone Information(*)\\Temperature", "rights_context": "standard_user" },
  "limitation": "ACPI thermal zone from firmware, not the CPU package sensor; the zone may be absent or offset by tens of degrees",
  "privacy_class": "local_only"
}
```

## 9. Антипаттерны, которые модель запрещает

| Антипаттерн | Почему плохо | Правильно |
|---|---|---|
| `"temperature": 0` при отсутствии датчика | 0 °C правдоподобно, но ложно | `status: unavailable`, `value` отсутствует |
| `"healthy": true` без правила | «здоров» становится значением по умолчанию | `Problem` со `status: Healthy` только при наличии доказательств |
| число без `unit` | нельзя сравнить с порогом | обязательная единица из реестра |
| локализованыне имена в `locator` | ломается на ru-RU | English counter path + `PdhAddEnglishCounter` |
| `confidence: 0.9` у измерения | смешивает измерение и оценку правила | категориальное `measured`; вероятность — у `Problem` |
| отсутствие `adapter_version` | старый диагноз нельзя воспроизвести | версия адаптера и правила обязательны |
| `status: ok` без `observed_at` | неизвестна актуальность | всегда UTC-время измерения |
