<#
.SYNOPSIS
  Read-only hardware and operating-system inventory for ILSTA Care diagnostics research.

.DESCRIPTION
  Collects what a standard (non-administrator) user can obtain, records where each value came from,
  and marks everything else as unavailable or denied instead of guessing. Every value is written into
  one JSON run file so the numbers in docs/research/diagnostics are reproducible.

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\Invoke-IldInventory.ps1 -OutFile .\results\inventory.json
#>

[CmdletBinding()]
param(
    [string]$OutFile = (Join-Path $PSScriptRoot 'results\inventory.json')
)

. (Join-Path $PSScriptRoot 'IldEvidence.ps1')

$cim = 'CIM Win32_* (root\cimv2)'

Invoke-IldProbe -Metric 'operating_system' -Source "$cim; HKLM\...\CurrentVersion" -Probe {
    $os = Get-CimInstance Win32_OperatingSystem
    $build = Get-IldOsBuildNumber
    New-IldEvidence -Metric 'operating_system' -Source "$cim" -Value ([ordered]@{
        caption         = $os.Caption
        version         = $os.Version
        build           = $build.build
        revision        = $build.revision
        display_version = $build.display_version
        product_name    = $build.product_name
        architecture    = $os.OSArchitecture
        install_date    = $os.InstallDate
        last_boot       = $os.LastBootUpTime
        locale          = $os.Locale
        registered_user = $null
    }) -Limitation 'Win32_OperatingSystem.Caption keeps the legacy product name on Windows 11; build and DisplayVersion are authoritative'
}

Invoke-IldProbe -Metric 'computer_system' -Source "$cim" -Probe {
    $cs = Get-CimInstance Win32_ComputerSystem
    New-IldEvidence -Metric 'computer_system' -Source "$cim" -Value ([ordered]@{
        manufacturer      = $cs.Manufacturer
        model             = $cs.Model
        system_family     = $cs.SystemFamily
        system_sku        = $cs.SystemSKUNumber
        total_memory_gb   = [math]::Round($cs.TotalPhysicalMemory / 1GB, 2)
        domain_or_workgroup = $cs.Domain
        part_of_domain    = $cs.PartOfDomain
        pc_system_type    = $cs.PCSystemType
    }) -Unit 'GB' -Limitation 'Model strings are vendor-controlled and often identical across configurations'
}

Invoke-IldProbe -Metric 'chassis_type' -Source "$cim" -Probe {
    $enc = Get-CimInstance Win32_SystemEnclosure
    $map = @{
        3 = 'Desktop'; 4 = 'Low profile desktop'; 5 = 'Pizza box'; 6 = 'Mini tower'; 7 = 'Tower'
        8 = 'Portable'; 9 = 'Laptop'; 10 = 'Notebook'; 11 = 'Hand held'; 12 = 'Docking station'
        13 = 'All in one'; 14 = 'Sub notebook'; 15 = 'Space-saving'; 16 = 'Lunch box'
        17 = 'Main server chassis'; 23 = 'Rack mount chassis'; 30 = 'Tablet'; 31 = 'Convertible'
        32 = 'Detachable'; 35 = 'Mini PC'
    }
    $codes = @($enc.ChassisTypes)
    $labels = @($codes | ForEach-Object { if ($map.ContainsKey([int]$_)) { $map[[int]$_] } else { "code $_" } })
    $isPortable = [bool]($codes | Where-Object { $_ -in 8, 9, 10, 11, 12, 14, 30, 31, 32 })
    New-IldEvidence -Metric 'chassis_type' -Source "$cim" -Value ([ordered]@{
        codes = $codes; labels = $labels; is_portable = $isPortable
    }) -Confidence 'measured' -Limitation 'Firmware may report several chassis types; a VM often reports code 3 (Desktop)'
}

Invoke-IldProbe -Metric 'bios' -Source "$cim" -Probe {
    $bios = Get-CimInstance Win32_BIOS
    New-IldEvidence -Metric 'bios' -Source "$cim" -Value ([ordered]@{
        manufacturer      = $bios.Manufacturer
        name              = $bios.Name
        version           = $bios.SMBIOSBIOSVersion
        release_date      = $bios.ReleaseDate
        smbios_major      = $bios.SMBIOSMajorVersion
        smbios_minor      = $bios.SMBIOSMinorVersion
        embedded_controller_version = $bios.EmbeddedControllerMajorVersion.ToString() + '.' + $bios.EmbeddedControllerMinorVersion.ToString()
    }) -Limitation 'Embedded controller version is the only firmware-level hint available for EC/thermal behaviour'
}

Invoke-IldProbe -Metric 'baseboard' -Source "$cim" -Probe {
    $board = Get-CimInstance Win32_BaseBoard
    New-IldEvidence -Metric 'baseboard' -Source "$cim" -Value ([ordered]@{
        manufacturer = $board.Manufacturer
        product      = $board.Product
        version      = $board.Version
        serial       = $board.SerialNumber
    })
}

Invoke-IldProbe -Metric 'processor' -Source "$cim" -Probe {
    $cpus = @(Get-CimInstance Win32_Processor)
    $rows = foreach ($cpu in $cpus) {
        [ordered]@{
            name                  = $cpu.Name
            manufacturer          = $cpu.Manufacturer
            socket                = $cpu.SocketDesignation
            cores                 = $cpu.NumberOfCores
            logical_processors    = $cpu.NumberOfLogicalProcessors
            max_clock_mhz         = $cpu.MaxClockSpeed
            current_clock_mhz     = $cpu.CurrentClockSpeed
            load_percentage       = $cpu.LoadPercentage
            l2_cache_kb           = $cpu.L2CacheSize
            l3_cache_kb           = $cpu.L3CacheSize
            virtualization_fw     = $cpu.VirtualizationFirmwareEnabled
            second_level_address_translation = $cpu.SecondLevelAddressTranslationExtensions
            status                = $cpu.Status
            processor_id          = $cpu.ProcessorId
        }
    }
    New-IldEvidence -Metric 'processor' -Source "$cim" -Value @($rows) -Limitation 'CurrentClockSpeed is polled and quantised; use PDH % Processor Performance for frequency evidence'
}

Invoke-IldProbe -Metric 'memory_modules' -Source "$cim" -Probe {
    $modules = @(Get-CimInstance Win32_PhysicalMemory)
    $array = Get-CimInstance Win32_PhysicalMemoryArray
    $rows = foreach ($m in $modules) {
        [ordered]@{
            bank              = $m.BankLabel
            device_locator    = $m.DeviceLocator
            capacity_bytes    = $m.Capacity
            speed_mts         = $m.Speed
            configured_speed_mts = $m.ConfiguredClockSpeed
            manufacturer      = $m.Manufacturer
            part_number       = ($m.PartNumber -as [string]).Trim()
            serial            = $m.SerialNumber
            memory_type       = $m.SMBIOSMemoryType
            form_factor       = $m.FormFactor
            configured_voltage_mv = $m.ConfiguredVoltage
        }
    }
    New-IldEvidence -Metric 'memory_modules' -Source "$cim" -Value ([ordered]@{
        modules = @($rows)
        slot_count_total = $array.MemoryDevices
        max_capacity_kb = $array.MaxCapacityEx
    }) -Limitation 'Reported speed is SMBIOS, not a measurement; mixed kits can report the slower rating'
}

Invoke-IldProbe -Metric 'gpu_adapters' -Source "$cim + registry DisplayAdapter" -Probe {
    $vcs = @(Get-CimInstance Win32_VideoController)
    $rows = foreach ($vc in $vcs) {
        [ordered]@{
            name                 = $vc.Name
            video_processor      = $vc.VideoProcessor
            driver_version       = $vc.DriverVersion
            driver_date          = $vc.DriverDate
            adapter_ram_bytes    = $vc.AdapterRAM
            video_mode           = $vc.VideoModeDescription
            current_resolution   = if ($vc.CurrentHorizontalResolution) { "$($vc.CurrentHorizontalResolution)x$($vc.CurrentVerticalResolution)" } else { $null }
            refresh_rate_hz      = $vc.CurrentRefreshRate
            status               = $vc.Status
            pnp_device_id        = $vc.PNPDeviceID
            inf_name             = $vc.InfFilename
        }
    }
    New-IldEvidence -Metric 'gpu_adapters' -Source "$cim" -Value @($rows) -Limitation 'AdapterRAM is a 32-bit field and is wrong for GPUs above 4 GB; DXGI reports correct values'
}

Invoke-IldProbe -Metric 'displays' -Source 'root\wmi WmiMonitorID' -Probe {
    $ids = @(Get-CimInstance -Namespace root\wmi -ClassName WmiMonitorID)
    $rows = foreach ($id in $ids) {
        $decode = {
            param($arr)
            if ($null -eq $arr) { return $null }
            -join ($arr | Where-Object { $_ -ne 0 } | ForEach-Object { [char]$_ })
        }
        [ordered]@{
            instance_name = $id.InstanceName
            manufacturer  = & $decode $id.ManufacturerName
            product_code  = & $decode $id.ProductCodeID
            serial        = & $decode $id.SerialNumberID
            friendly_name = & $decode $id.UserFriendlyName
            year_of_manufacture = $id.YearOfManufacture
        }
    }
    New-IldEvidence -Metric 'displays' -Source 'root\wmi WmiMonitorID' -Value @($rows) -Limitation 'Physical panel identity; refresh rate and HDR state come from the display stack, not this class'
}

Invoke-IldProbe -Metric 'storage_devices' -Source "$cim + root\Microsoft\Windows\Storage" -Probe {
    $disks = @(Get-CimInstance Win32_DiskDrive)
    $physical = @(Get-CimInstance -Namespace root\Microsoft\Windows\Storage -ClassName MSFT_PhysicalDisk -ErrorAction SilentlyContinue)
    $rows = foreach ($d in $disks) {
        $match = $physical | Where-Object { $_.DeviceId -eq $d.Index.ToString() } | Select-Object -First 1
        [ordered]@{
            index            = $d.Index
            model            = $d.Model
            serial           = $d.SerialNumber
            interface_type   = $d.InterfaceType
            media_type       = $d.MediaType
            size_bytes       = $d.Size
            partitions       = $d.Partitions
            firmware         = $d.FirmwareRevision
            status           = $d.Status
            operational_status = $match.OperationalStatus
            health_status    = $match.HealthStatus
            storage_bus_type = $match.BusType
            spindle_speed_rpm = $match.SpindleSpeed
        }
    }
    New-IldEvidence -Metric 'storage_devices' -Source "$cim" -Value @($rows) -Limitation 'HealthStatus Healthy means "no failure predicted by the OS", not "wearing well"; SMART counters are separate evidence'
}

Invoke-IldProbe -Metric 'volumes' -Source "$cim Win32_LogicalDisk" -Probe {
    $vols = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3')
    $rows = foreach ($v in $vols) {
        [ordered]@{
            drive       = $v.DeviceID
            file_system = $v.FileSystem
            size_bytes  = $v.Size
            free_bytes  = $v.FreeSpace
            free_percent = if ($v.Size -gt 0) { [math]::Round(100 * $v.FreeSpace / $v.Size, 1) } else { $null }
        }
    }
    New-IldEvidence -Metric 'volumes' -Source "$cim" -Value @($rows) -Unit 'bytes'
}

Invoke-IldProbe -Metric 'network_adapters' -Source "$cim Win32_NetworkAdapter" -Probe {
    $adapters = @(Get-CimInstance Win32_NetworkAdapter | Where-Object { $_.PhysicalAdapter -eq $true })
    $rows = foreach ($a in $adapters) {
        [ordered]@{
            name          = $a.Name
            net_connection_id = $a.NetConnectionID
            mac           = $a.MACAddress
            speed_bps     = $a.Speed
            adapter_type  = $a.AdapterType
            net_enabled   = $a.NetEnabled
            pnp_device_id = $a.PNPDeviceID
        }
    }
    New-IldEvidence -Metric 'network_adapters' -Source "$cim" -Value @($rows) -Limitation 'Speed is the current link rate and reads null when the adapter is disconnected'
}

Invoke-IldProbe -Metric 'battery' -Source "$cim Win32_Battery + powercfg /batteryreport" -Probe {
    $battery = Get-CimInstance Win32_Battery | Select-Object -First 1
    if (-not $battery) {
        return New-IldEvidence -Metric 'battery' -Source "$cim" -Status 'unavailable' -Confidence 'none' `
            -Limitation 'No battery: desktop, or the controller is not exposed through CIM'
    }
    $design = $null; $full = $null; $cycleCount = $null
    $reportPath = Join-Path $env:TEMP ('ild-battery-' + [guid]::NewGuid().ToString('N') + '.html')
    try {
        $null = powercfg /batteryreport /output $reportPath 2>&1
        if (Test-Path $reportPath) {
            $html = Get-Content -Raw -Path $reportPath
            if ($html -match 'DESIGN CAPACITY</span></td><td[^>]*>([^<]+)<') { $design = $Matches[1].Trim() }
            if ($html -match 'FULL CHARGE CAPACITY</span></td><td[^>]*>([^<]+)<') { $full = $Matches[1].Trim() }
            if ($html -match 'CYCLE COUNT</span></td><td[^>]*>([^<]+)<') { $cycleCount = $Matches[1].Trim() }
            Remove-Item $reportPath -Force -ErrorAction SilentlyContinue
        }
    } catch {
        # The report is optional evidence; the CIM record still stands.
    }
    New-IldEvidence -Metric 'battery' -Source "$cim + powercfg /batteryreport" -Value ([ordered]@{
        name               = $battery.Name
        status             = $battery.BatteryStatus
        charge_percent     = $battery.EstimatedChargeRemaining
        design_capacity    = $design
        full_charge_capacity = $full
        cycle_count        = $cycleCount
    }) -Confidence 'measured' -Limitation 'Win32_Battery exposes no capacities on most systems; design/full capacity come from the powercfg report and are strings with units'
}

Invoke-IldProbe -Metric 'tpm' -Source 'root\cimv2\security\microsofttpm Win32_Tpm' -Probe {
    try {
        $tpm = Get-CimInstance -Namespace root\cimv2\security\microsofttpm -ClassName Win32_Tpm -ErrorAction Stop
        New-IldEvidence -Metric 'tpm' -Source 'Win32_Tpm' -Value ([ordered]@{
            present              = $true
            is_enabled           = $tpm.IsEnabled_InitialValue
            is_activated         = $tpm.IsActivated_InitialValue
            is_owned             = $tpm.IsOwned_InitialValue
            spec_version         = $tpm.SpecVersion
            manufacturer_id      = $tpm.ManufacturerIdTxt
            manufacturer_version = $tpm.ManufacturerVersion
        }) -Limitation 'The _InitialValue properties describe boot-time state, not the current state'
    } catch {
        New-IldEvidence -Metric 'tpm' -Source 'Win32_Tpm' -Status 'denied' -Confidence 'none' `
            -Error $_.Exception.Message `
            -Limitation 'The TPM namespace is a security namespace: reading it needs elevation, and Get-Tpm returns an object with every field empty for a standard user'
    }
}

Invoke-IldProbe -Metric 'printers' -Source "$cim Win32_Printer" -Probe {
    $printers = @(Get-CimInstance Win32_Printer)
    $rows = foreach ($p in $printers) {
        [ordered]@{ printer = $p.Name; driver_name = $p.DriverName; port_name = $p.PortName; default = $p.Default; work_offline = $p.WorkOffline }
    }
    New-IldEvidence -Metric 'printers' -Source "$cim" -Value @($rows)
}

Invoke-IldProbe -Metric 'secure_boot' -Source 'Confirm-SecureBootUEFI' -Probe {
    try {
        $sb = Confirm-SecureBootUEFI
        New-IldEvidence -Metric 'secure_boot' -Source 'Confirm-SecureBootUEFI' -Value $sb
    } catch {
        $msg = $_.Exception.Message
        # Firmware without a Secure Boot variable and an elevated-only query surface as different
        # failures: UnauthorizedAccessException is a rights boundary, anything else is F1/F2/vendor.
        if ($_.Exception -isnot [System.UnauthorizedAccessException]) {
            New-IldEvidence -Metric 'secure_boot' -Source 'Confirm-SecureBootUEFI' -Status 'unavailable' `
                -Confidence 'none' -Limitation 'Legacy BIOS boot or an unsupported firmware path; Secure Boot cannot be queried'
        } else {
            New-IldEvidence -Metric 'secure_boot' -Source 'Confirm-SecureBootUEFI' -Status 'denied' `
                -Confidence 'none' -Error $msg -Limitation 'Querying Secure Boot state requires elevation on this build'
        }
    }
}

Invoke-IldProbe -Metric 'usb_controllers' -Source "$cim Win32_USBController" -Probe {
    $ctrls = @(Get-CimInstance Win32_USBController)
    $rows = foreach ($c in $ctrls) { $c.Name }
    New-IldEvidence -Metric 'usb_controllers' -Source "$cim" -Value @($rows)
}

Invoke-IldProbe -Metric 'audio_endpoints' -Source "$cim Win32_SoundDevice" -Probe {
    $devices = @(Get-CimInstance Win32_SoundDevice)
    $rows = foreach ($d in $devices) { [ordered]@{ name = $d.Name; status = $d.Status; manufacturer = $d.Manufacturer } }
    New-IldEvidence -Metric 'audio_endpoints' -Source "$cim" -Value @($rows)
}

$path = Write-IldReport -Path $OutFile -Mode 'inventory' -Extra ([ordered]@{
    scope = 'hardware and OS inventory, read-only, standard user'
})
Write-Output $path
