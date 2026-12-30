<#
.SYNOPSIS
  Read-only health evidence collection for ILSTA Care diagnostics research.

.DESCRIPTION
  Collects observations only. Nothing here decides a diagnosis: the rule engine is out of scope for
  this phase. Each observation keeps its source, time, availability status and the limitation that
  applies, so a downstream rule can require two independent signals before claiming a fault.

  Groups covered:
    - uptime, memory pressure and commit charge
    - storage reliability counters and SMART predict status
    - thermal evidence available to a standard user
    - Windows event evidence (WHEA, BugCheck, Kernel-Power, disk, NTFS, service failures,
      application crashes, processor power throttling, resource exhaustion)
    - device problem codes
    - update, protection and crash-dump configuration

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\Invoke-IldHealth.ps1 -Days 30 -OutFile .\results\health.json
#>

[CmdletBinding()]
param(
    [int]$Days = 30,
    [string]$OutFile = (Join-Path $PSScriptRoot 'results\health.json')
)

. (Join-Path $PSScriptRoot 'IldEvidence.ps1')

$startTime = (Get-Date).AddDays(-$Days)
$cim = 'CIM Win32_* (root\cimv2)'

# ---------------------------------------------------------------- time and memory

Invoke-IldProbe -Metric 'uptime' -Source "$cim Win32_OperatingSystem" -Probe {
    $os = Get-CimInstance Win32_OperatingSystem
    $uptime = (Get-Date) - $os.LastBootUpTime
    New-IldEvidence -Metric 'uptime' -Source "$cim" -Value ([ordered]@{
        last_boot_utc     = Format-IldTime $os.LastBootUpTime
        uptime_hours      = [math]::Round($uptime.TotalHours, 2)
        uptime_days       = [math]::Round($uptime.TotalDays, 2)
    }) -Limitation 'Fast Startup can make uptime look long while the kernel was reinitialised'
}

Invoke-IldProbe -Metric 'memory_pressure' -Source "$cim Win32_OperatingSystem + Win32_PageFileUsage" -Probe {
    $os = Get-CimInstance Win32_OperatingSystem
    $totalMb = [math]::Round($os.TotalVisibleMemorySize / 1KB, 0)
    $freeMb = [math]::Round($os.FreePhysicalMemory / 1KB, 0)
    $committedMb = [math]::Round($os.TotalVirtualMemorySize / 1KB, 0)
    $pf = @(Get-CimInstance Win32_PageFileUsage -ErrorAction SilentlyContinue)
    New-IldEvidence -Metric 'memory_pressure' -Source "$cim" -Value ([ordered]@{
        total_visible_mb      = $totalMb
        free_physical_mb      = $freeMb
        used_percent          = if ($totalMb -gt 0) { [math]::Round(100 * ($totalMb - $freeMb) / $totalMb, 1) } else { $null }
        commit_limit_mb       = $committedMb
        pagefile_count        = $pf.Count
        pagefile_current_mb   = if ($pf.Count) { ($pf | Measure-Object -Property CurrentUsage -Sum).Sum } else { $null }
        pagefile_peak_mb      = if ($pf.Count) { ($pf | Measure-Object -Property PeakUsage -Sum).Sum } else { $null }
    }) -Limitation 'A single sample says nothing about pressure over time; the rule engine needs a series with p95 and pagefile growth'
}

# ---------------------------------------------------------------- storage

Invoke-IldProbe -Metric 'storage_reliability' -Source 'root\Microsoft\Windows\Storage MSFT_StorageReliabilityCounter' -Probe {
    $disks = @(Get-PhysicalDisk -ErrorAction Stop)
    $rows = foreach ($disk in $disks) {
        $rc = $null
        try { $rc = $disk | Get-StorageReliabilityCounter -ErrorAction Stop } catch { $rc = $null }
        [ordered]@{
            friendly_name          = $disk.FriendlyName
            media_type             = $disk.MediaType.ToString()
            bus_type               = $disk.BusType.ToString()
            health_status          = $disk.HealthStatus.ToString()
            operational_status     = @($disk.OperationalStatus)
            wear_percent           = if ($rc) { $rc.Wear } else { $null }
            temperature_celsius    = if ($rc) { $rc.Temperature } else { $null }
            power_on_hours         = if ($rc) { $rc.PowerOnHours } else { $null }
            read_errors_total      = if ($rc) { $rc.ReadErrorsTotal } else { $null }
            read_errors_uncorrected = if ($rc) { $rc.ReadErrorsUncorrected } else { $null }
            write_errors_total     = if ($rc) { $rc.WriteErrorsTotal } else { $null }
            write_errors_uncorrected = if ($rc) { $rc.WriteErrorsUncorrected } else { $null }
            start_stop_cycles      = if ($rc) { $rc.StartStopCycleCount } else { $null }
        }
    }
    $withCounters = @($rows | Where-Object { $_.temperature_celsius -ne $null -or $_.wear_percent -ne $null }).Count
    if ($withCounters -eq 0) {
        return New-IldEvidence -Metric 'storage_reliability' -Source 'Get-StorageReliabilityCounter' -Value @($rows) `
            -Status 'unavailable' -Confidence 'none' `
            -Limitation 'The provider returned no counters for these devices; NVMe SMART log access needs elevation and some controllers do not map the counters'
    }
    New-IldEvidence -Metric 'storage_reliability' -Source 'Get-StorageReliabilityCounter' -Value @($rows) `
        -Limitation 'Wear is a vendor estimate, not a measurement; a value of 0 can mean "not reported"'
}

Invoke-IldProbe -Metric 'smart_predict_failure' -Source 'root\wmi MSStorageDriver_FailurePredictStatus' -Probe {
    $status = @(Get-CimInstance -Namespace root\wmi -ClassName MSStorageDriver_FailurePredictStatus -ErrorAction Stop)
    $rows = foreach ($s in $status) {
        [ordered]@{ instance = $s.InstanceName; predicts_failure = $s.PredictFailure; reason = $s.Reason }
    }
    New-IldEvidence -Metric 'smart_predict_failure' -Source 'MSStorageDriver_FailurePredictStatus' -Value @($rows) `
        -Limitation 'The SMART predictive-failure bit is a coarse vendor threshold; absence of the flag is not proof of health'
}

Invoke-IldProbe -Metric 'volume_health' -Source 'fsutil dirty query' -Probe {
    $results = @()
    foreach ($letter in (Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3').DeviceID) {
        $output = & fsutil dirty query $letter 2>&1
        $results += [ordered]@{ volume = $letter; output = ($output | Out-String).Trim(); exit_code = $LASTEXITCODE }
    }
    New-IldEvidence -Metric 'volume_health' -Source 'fsutil dirty query' -Value @($results) -Confidence 'derived' `
        -Limitation 'A dirty bit means a repair is pending, not that data is corrupt; a non-elevated call can be refused'
}

# ---------------------------------------------------------------- thermals

Invoke-IldProbe -Metric 'thermal_zones_acpi' -Source 'root\wmi MSAcpi_ThermalZoneTemperature' -Probe {
    $zones = @(Get-CimInstance -Namespace root\wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop)
    if ($zones.Count -eq 0) {
        return New-IldEvidence -Metric 'thermal_zones_acpi' -Source 'MSAcpi_ThermalZoneTemperature' `
            -Status 'unavailable' -Confidence 'none' `
            -Limitation 'The class exists but returns no instances: most firmware does not expose ACPI thermal zones through WMI'
    }
    $rows = foreach ($z in $zones) {
        [ordered]@{
            instance          = $z.InstanceName
            temperature_c     = if ($z.CurrentTemperature) { [math]::Round(($z.CurrentTemperature / 10) - 273.15, 1) } else { $null }
            critical_trip_c   = if ($z.CriticalTripPoint) { [math]::Round(($z.CriticalTripPoint / 10) - 273.15, 1) } else { $null }
            active            = $z.Active
        }
    }
    New-IldEvidence -Metric 'thermal_zones_acpi' -Source 'MSAcpi_ThermalZoneTemperature' -Value @($rows) -Unit 'C' `
        -Confidence 'measured' `
        -Limitation 'A thermal zone is a firmware abstraction, not the CPU package sensor; its value can sit far below the core temperature'
}

Invoke-IldProbe -Metric 'thermal_zone_performance_counter' -Source 'PDH Thermal Zone Information(*)\Temperature (localised path)' -Probe {
    try {
        $counter = Get-Counter '\Thermal Zone Information(*)\Temperature' -ErrorAction Stop
        $rows = foreach ($sample in $counter.CounterSamples) {
            [ordered]@{ instance = $sample.InstanceName; temperature_c = [math]::Round($sample.CookedValue - 273.15, 1) }
        }
        New-IldEvidence -Metric 'thermal_zone_performance_counter' -Source 'PDH' -Value @($rows) -Unit 'C' `
            -Limitation 'Same ACPI abstraction as the WMI class'
    } catch {
        # Measured on a Russian Windows 11 26H2: the English path is not resolvable through
        # Get-Counter because counter names are localised. PdhAddEnglishCounter resolves it, which is
        # what the Rust prototype does; this PowerShell path is kept to document the failure mode.
        New-IldEvidence -Metric 'thermal_zone_performance_counter' -Source 'PDH via Get-Counter' -Status 'unavailable' `
            -Confidence 'none' -Error $_.Exception.Message `
            -Limitation 'Get-Counter resolves localised counter names; an English path fails on a non-English install. Use PdhAddEnglishCounter (Rust prototype), where the same path returned a value'
    }
}

# ---------------------------------------------------------------- event evidence

$eventGroups = @(
    @{ key = 'hardware_errors_whea';     log = 'System';    provider = 'Microsoft-Windows-WHEA-Logger';                 meaning = 'CPU, memory, PCIe or firmware hardware errors, corrected and uncorrected' }
    @{ key = 'bugcheck_bsod';            log = 'System';    provider = 'Microsoft-Windows-WER-SystemErrorReporting';     meaning = 'A blue screen was recorded; the message carries the bugcheck code' }
    @{ key = 'unexpected_power_loss';    log = 'System';    provider = 'Microsoft-Windows-Kernel-Power'; id = 41;       meaning = 'Event 41: the system restarted without a clean shutdown' }
    @{ key = 'disk_driver_errors';       log = 'System';    provider = 'disk';                                          meaning = 'Controller or medium errors reported by the disk driver' }
    @{ key = 'ntfs_corruption';          log = 'System';    provider = 'Ntfs';                                          meaning = 'File system structural or metadata errors' }
    @{ key = 'volume_manager';           log = 'System';    provider = 'volmgr';                                        meaning = 'Crash dump and volume initialisation problems' }
    @{ key = 'service_failures';         log = 'System';    provider = 'Service Control Manager';                       meaning = 'Services that failed to start or crashed repeatedly' }
    @{ key = 'application_crashes';      log = 'Application'; provider = 'Application Error';                           meaning = 'User-mode application faults' }
    @{ key = 'processor_power_throttle'; log = 'System';    provider = 'Microsoft-Windows-Kernel-Processor-Power'; id = 37; meaning = 'Event 37: firmware, thermal or power limits reduced the usable frequency range' }
    @{ key = 'memory_exhaustion';        log = 'System';    provider = 'Microsoft-Windows-Resource-Exhaustion-Detector'; meaning = 'Windows had to close applications because memory ran out' }
)

foreach ($group in $eventGroups) {
    $metricName = 'events_' + $group.key
    $sourceName = 'EventLog ' + $group.log + '/' + $group.provider
    $hasId = $group.ContainsKey('id')
    Invoke-IldProbe -Metric $metricName -Source $sourceName -Probe {
        $filter = @{ LogName = $group.log; ProviderName = $group.provider; StartTime = $startTime }
        if ($hasId) { $filter['Id'] = $group.id }
        $events = @(Get-WinEvent -FilterHashtable $filter -MaxEvents 300 -ErrorAction Stop)
        if ($events.Count -eq 0) {
            return New-IldEvidence -Metric $metricName -Source $sourceName -Value ([ordered]@{ count = 0 }) `
                -Confidence 'measured' -Limitation ('No events in the window. ' + $group.meaning)
        }
        $byId = $events | Group-Object -Property Id | Sort-Object -Property Count -Descending | ForEach-Object {
            [ordered]@{
                id        = $_.Name
                count     = $_.Count
                last_seen = Format-IldTime (($_.Group | Sort-Object TimeCreated -Descending | Select-Object -First 1).TimeCreated)
            }
        }
        $samples = foreach ($e in ($events | Sort-Object TimeCreated -Descending | Select-Object -First 3)) {
            $flat = ($e.Message -replace '\s+', ' ')
            if ($flat.Length -gt 220) { $flat = $flat.Substring(0, 220) }
            [ordered]@{ time = (Format-IldTime $e.TimeCreated); id = $e.Id; level = $e.LevelDisplayName; message = $flat }
        }
        New-IldEvidence -Metric $metricName -Source $sourceName -Value ([ordered]@{
            count     = $events.Count
            truncated = ($events.Count -ge 300)
            oldest  = (Format-IldTime (($events | Sort-Object TimeCreated | Select-Object -First 1).TimeCreated))
            newest  = (Format-IldTime (($events | Sort-Object TimeCreated -Descending | Select-Object -First 1).TimeCreated))
            by_id     = @($byId)
            samples   = @($samples)
        }) -Confidence 'measured' -Limitation $group.meaning
    } -Limitation $group.meaning
}

Invoke-IldProbe -Metric 'crash_dumps_present' -Source 'file system C:\Windows\Minidump + CrashControl registry' -Probe {
    $dumpDir = Join-Path $env:SystemRoot 'Minidump'
    $files = @()
    $status = 'ok'
    $error = ''
    try {
        if (Test-Path $dumpDir) {
            $files = @(Get-ChildItem -Path $dumpDir -Filter *.dmp -ErrorAction Stop |
                Sort-Object LastWriteTime -Descending | Select-Object -First 10 |
                ForEach-Object { [ordered]@{ name = $_.Name; size = $_.Length; written = (Format-IldTime $_.LastWriteTime) } })
        }
    } catch {
        $status = 'denied'
        $error = $_.Exception.Message
    }
    $crashControl = Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl'
    New-IldEvidence -Metric 'crash_dumps_present' -Source 'Minidump directory + CrashControl' -Value ([ordered]@{
        minidump_folder_exists = (Test-Path $dumpDir)
        recent_dumps           = @($files)
        crash_dump_enabled     = $crashControl.CrashDumpEnabled
        auto_reboot            = $crashControl.AutoReboot
        minidump_enabled       = $crashControl.MinidumpDir
    }) -Status $status -Error $error -Confidence 'measured' `
        -Limitation 'CrashDumpEnabled: 0 none, 1 complete, 2 kernel, 3 small, 7 automatic. Reading dump files may require elevation'
}

# ---------------------------------------------------------------- devices

Invoke-IldProbe -Metric 'problem_devices' -Source 'Get-PnpDevice + Win32_PnPEntity ConfigManagerErrorCode' -Probe {
    $entities = @(Get-CimInstance Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -ne 0 })
    $rows = foreach ($e in $entities) {
        [ordered]@{
            name                = $e.Name
            class               = $e.PNPClass
            device_id           = $e.PNPDeviceID
            config_manager_code = $e.ConfigManagerErrorCode
            status              = $e.Status
            interpretation      = switch ([int]$e.ConfigManagerErrorCode) {
                1  { 'Device is not present, not working, or missing drivers' }
                3  { 'Driver is corrupted or the system is low on memory' }
                10 { 'Device cannot start' }
                12 { 'Device cannot find enough free resources' }
                14 { 'Device needs a restart' }
                18 { 'Reinstall the drivers' }
                19 { 'Registry configuration is corrupt' }
                21 { 'Windows is removing the device' }
                22 { 'Device is disabled by the user' }
                24 { 'Device is not present or was removed' }
                28 { 'No driver installed' }
                31 { 'Device is not working properly' }
                43 { 'Driver reported a failure to the OS' }
                45 { 'Device is not currently connected' }
                default { "Problem code $($e.ConfigManagerErrorCode)" }
            }
        }
    }
    New-IldEvidence -Metric 'problem_devices' -Source 'Win32_PnPEntity' -Value @($rows) -Confidence 'measured' `
        -Limitation 'Codes 24 and 45 are normal for unplugged devices; only codes 10/12/18/28/31/43 indicate a real fault'
}

Invoke-IldProbe -Metric 'device_counts' -Source 'Get-PnpDevice' -Probe {
    $devices = @(Get-PnpDevice -ErrorAction Stop)
    New-IldEvidence -Metric 'device_counts' -Source 'Get-PnpDevice' -Value ([ordered]@{
        total     = $devices.Count
        ok        = @($devices | Where-Object { $_.Status -eq 'OK' }).Count
        error     = @($devices | Where-Object { $_.Status -eq 'Error' }).Count
        degraded  = @($devices | Where-Object { $_.Status -eq 'Degraded' }).Count
        unknown   = @($devices | Where-Object { $_.Status -eq 'Unknown' }).Count
    })
}

# ---------------------------------------------------------------- protection and updates

Invoke-IldProbe -Metric 'defender_status' -Source 'Get-MpComputerStatus' -Probe {
    $mp = Get-MpComputerStatus -ErrorAction Stop
    New-IldEvidence -Metric 'defender_status' -Source 'Get-MpComputerStatus' -Value ([ordered]@{
        antivirus_enabled        = $mp.AntivirusEnabled
        realtime_enabled         = $mp.RealTimeProtectionEnabled
        signature_version        = $mp.AntivirusSignatureVersion
        signature_age_days       = $mp.AntivirusSignatureAge
        full_scan_age_days       = $mp.FullScanAge
        quick_scan_age_days      = $mp.QuickScanAge
        tamper_protection        = $mp.IsTamperProtected
        am_running_scan          = $mp.AMRunningMode
    }) -Limitation 'Signature age greater than 3 days and disabled real-time protection are the only stable signals here'
}

Invoke-IldProbe -Metric 'firewall_profiles' -Source 'Get-NetFirewallProfile' -Probe {
    $profiles = @(Get-NetFirewallProfile -ErrorAction Stop)
    $rows = foreach ($p in $profiles) { [ordered]@{ profile = $p.Name; enabled = $p.Enabled; default_inbound = $p.DefaultInboundAction.ToString() } }
    New-IldEvidence -Metric 'firewall_profiles' -Source 'Get-NetFirewallProfile' -Value @($rows)
}

Invoke-IldProbe -Metric 'last_updates' -Source "$cim Win32_QuickFixEngineering + registry" -Probe {
    $hotfixes = @(Get-HotFix -ErrorAction SilentlyContinue | Sort-Object -Property InstalledOn -Descending | Select-Object -First 5 |
        ForEach-Object { [ordered]@{ id = $_.HotFixID; installed_on = (Format-IldTime $_.InstalledOn); description = $_.Description } })
    $os = Get-IldOsBuildNumber
    $version = Get-CimInstance Win32_OperatingSystem
    New-IldEvidence -Metric 'last_updates' -Source "$cim" -Value ([ordered]@{
        recent_hotfixes = @($hotfixes)
        os_version      = $version.Version
        build           = $os.build
        revision        = $os.revision
        display_version = $os.display_version
    }) -Limitation 'Windows 10 reached end of support on 2025-10-14; the OS version is itself a security finding, and an absent hotfix list does not prove the system is unpatched'
}

Invoke-IldProbe -Metric 'reliability_records' -Source 'root\cimv2\reliability Win32_ReliabilityRecords' -Probe {
    $records = @(Get-CimInstance -Namespace root\cimv2\reliability -ClassName Win32_ReliabilityRecords -ErrorAction Stop |
        Sort-Object -Property TimeGenerated -Descending | Select-Object -First 20 |
        ForEach-Object { [ordered]@{ time = (Format-IldTime $_.TimeGenerated); source = $_.SourceName; event_id = $_.EventIdentifier; product = $_.ProductName } })
    New-IldEvidence -Metric 'reliability_records' -Source 'Win32_ReliabilityRecords' -Value @($records) -Confidence 'measured' `
        -Limitation 'The Reliability Analysis Component needs elevation; a non-elevated read fails instead of returning partial data'
}

$path = Write-IldReport -Path $OutFile -Mode 'health' -Extra ([ordered]@{
    window_days = $Days
    scope       = 'passive read-only health evidence, standard user, no load tests'
})
Write-Output $path
