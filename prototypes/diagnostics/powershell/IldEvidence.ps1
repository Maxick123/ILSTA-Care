<#
.SYNOPSIS
  Shared helpers for the ILSTA Care diagnostics research prototypes.

.DESCRIPTION
  Everything here is read-only. The helpers exist so that every collected value carries the same
  envelope the Phase 02 evidence model needs: source, time, unit, availability status, confidence
  and limitation. A missing value is recorded as a status, never filled with a plausible default.

  Only Windows PowerShell 5.1 cmdlets are used, because 5.1 is what ships on a stock Windows 10/11
  installation and the product must not depend on PowerShell 7 being present.
#>

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$script:IldEvidenceSchema = 'ild.evidence/1'
$script:IldRunItems = New-Object System.Collections.ArrayList

function Format-IldTime {
    # Windows PowerShell 5.1 serialises DateTime as "/Date(ms)/" through ConvertTo-Json, which no
    # consumer can read back reliably. Every timestamp leaves this module as ISO-8601 UTC text.
    param($Value)
    if ($null -eq $Value) { return $null }
    try {
        if ($Value -is [string]) { return ([DateTime]$Value).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ') }
        return ([DateTime]$Value).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
    } catch { return $null }
}

function Get-IldUtcNow {
    [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
}

function Get-IldOsBuildNumber {
    # GetVersionEx is shimmed without an application manifest (it reports 6.2/9200), so the build
    # is read from the registry where Windows keeps the authoritative value.
    $key = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    $item = Get-ItemProperty -Path $key
    [pscustomobject]@{
        product_name    = $item.ProductName
        display_version = $item.DisplayVersion
        build           = $item.CurrentBuild
        revision        = $item.UBR
        edition         = $item.EditionID
    }
}

function New-IldEvidence {
    <#
      Creates one evidence record. Status values:
        ok          - value measured from the stated source
        unavailable - source answered but the platform reports no such sensor/device
        denied      - the operation needs rights this process does not hold
        error       - the source failed; 'error' carries the message
        unknown     - no measurement attempted or the result cannot be interpreted
    #>
    param(
        [Parameter(Mandatory = $true)][string]$Metric,
        [Parameter(Mandatory = $true)][string]$Source,
        $Value,
        [string]$Unit = '',
        [ValidateSet('ok', 'unavailable', 'denied', 'error', 'unknown', 'empty')][string]$Status = 'ok',
        [ValidateSet('measured', 'derived', 'inferred', 'none')][string]$Confidence = 'measured',
        [string]$Subject = 'host',
        [string]$Limitation = '',
        [string]$Error = '',
        [int]$ElapsedMs = -1
    )
    [pscustomobject]@{
        schema        = $script:IldEvidenceSchema
        metric        = $Metric
        subject       = $Subject
        value         = $Value
        unit          = $Unit
        status        = $Status
        confidence    = $Confidence
        source        = $Source
        observed_at   = Get-IldUtcNow
        limitation    = $Limitation
        error         = $Error
        elapsed_ms    = $ElapsedMs
    }
}

function Add-IldItem {
    param([Parameter(Mandatory = $true)]$Item)
    [void]$script:IldRunItems.Add($Item)
    $Item
}

function Invoke-IldProbe {
    <#
      Runs one probe and converts any failure into an evidence record instead of aborting the run.
      The probe script block must return either an evidence object or a raw value (which is wrapped).
    #>
    param(
        [Parameter(Mandatory = $true)][string]$Metric,
        [Parameter(Mandatory = $true)][string]$Source,
        [Parameter(Mandatory = $true)][scriptblock]$Probe,
        [string]$Unit = '',
        [string]$Subject = 'host',
        [string]$Limitation = '',
        [string]$Confidence = 'measured'
    )
    $watch = [Diagnostics.Stopwatch]::StartNew()
    try {
        $result = & $Probe
        $watch.Stop()
        if ($null -ne $result -and $result.PSObject.Properties.Name -contains 'schema') {
            $result.elapsed_ms = [int]$watch.ElapsedMilliseconds
            return Add-IldItem $result
        }
        if ($null -eq $result -or ($result -is [array] -and $result.Count -eq 0)) {
            return Add-IldItem (New-IldEvidence -Metric $Metric -Source $Source -Status 'unavailable' `
                -Confidence 'none' -Subject $Subject -Limitation $Limitation -ElapsedMs ([int]$watch.ElapsedMilliseconds))
        }
        return Add-IldItem (New-IldEvidence -Metric $Metric -Source $Source -Value $result -Unit $Unit `
            -Subject $Subject -Limitation $Limitation -Confidence $Confidence -ElapsedMs ([int]$watch.ElapsedMilliseconds))
    } catch {
        $watch.Stop()
        $message = $_.Exception.Message
        $category = 'Unspecified'
        if ($_.CategoryInfo -and $_.CategoryInfo.Category) { $category = $_.CategoryInfo.Category.ToString() }
        $fqid = ''
        if ($_.FullyQualifiedErrorId) { $fqid = $_.FullyQualifiedErrorId }

        # Notes on the mapping, established by measurement on Windows 11 26H2 with a standard user:
        #   PermissionDenied / MetadataError   -> a rights boundary, not a device fault
        #   NotImplemented / LogsAndProvidersDontOverlap -> the platform has no such sensor/provider
        #   NoMatchingEventsFound             -> a legitimate empty result: zero events in the window
        $status = 'error'
        if ($fqid -match 'NoMatchingEventsFound') { $status = 'empty' }
        elseif ($category -eq 'PermissionDenied') { $status = 'denied' }
        elseif ($category -eq 'MetadataError') { $status = 'denied' }
        elseif ($category -eq 'NotImplemented') { $status = 'unavailable' }
        elseif ($category -eq 'ObjectNotFound') { $status = 'unavailable' }
        elseif ($category -eq 'NotSupported') { $status = 'unavailable' }
        elseif ($category -eq 'InvalidOperation') { $status = 'unavailable' }
        elseif ($_.Exception -is [System.UnauthorizedAccessException]) { $status = 'denied' }

        if ($status -eq 'empty') {
            return Add-IldItem ([pscustomobject]@{
                schema      = $script:IldEvidenceSchema
                metric      = $Metric
                subject     = $Subject
                value       = [ordered]@{ count = 0 }
                unit        = $Unit
                status      = 'ok'
                confidence  = 'measured'
                source      = $Source
                observed_at = Get-IldUtcNow
                limitation  = $Limitation
                error       = ''
                elapsed_ms  = [int]$watch.ElapsedMilliseconds
            })
        }

        return Add-IldItem (New-IldEvidence -Metric $Metric -Source $Source -Status $status -Confidence 'none' `
            -Subject $Subject -Limitation $Limitation -Error $message -ElapsedMs ([int]$watch.ElapsedMilliseconds))
    }
}

function Invoke-IldRedaction {
    # Research output leaves the machine, so hardware identifiers are masked before writing.
    # Model names stay readable; unique identifiers that could point at a specific machine do not.
    param($Value, [string]$Key = '')

    $sensitive = @('serial', 'serial_number', 'uuid', 'mac', 'mac_address', 'system_sku',
                   'systemskunumber', 'registered_user', 'instance_name', 'printer')
    $vendorPattern = '^(Intel|NVIDIA|AMD|Microsoft|Realtek|Qualcomm|Virtual|Standard|Generic)'

    if ($Value -is [System.Collections.IDictionary]) {
        $copy = [ordered]@{}
        foreach ($k in $Value.Keys) {
            $copy[$k] = Invoke-IldRedaction -Value $Value[$k] -Key ([string]$k)
        }
        return $copy
    }
    if ($Value -and $Value.GetType().FullName -eq 'System.Management.Automation.PSCustomObject') {
        $copy = [ordered]@{}
        foreach ($prop in $Value.PSObject.Properties) {
            $copy[$prop.Name] = Invoke-IldRedaction -Value $prop.Value -Key $prop.Name
        }
        return $copy
    }
    if ($Value -is [System.Collections.IEnumerable] -and -not ($Value -is [string])) {
        $list = New-Object System.Collections.ArrayList
        foreach ($entry in $Value) { [void]$list.Add((Invoke-IldRedaction -Value $entry -Key $Key)) }
        $arr = @()
        foreach ($entry in $list) { $arr += ,$entry }
        return ,$arr
    }
    if ($Key -and ($sensitive -contains $Key.ToLower()) -and $null -ne $Value) {
        $text = [string]$Value
        if ($text.Length -le 3) { return $Value }
        if ($text -match $vendorPattern) { return $Value }
        return '<redacted>'
    }
    return $Value
}

function Write-IldReport {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Mode,
        $Extra,
        [bool]$Redact = $true
    )
    $itemValues = @($script:IldRunItems)
    if ($Redact) {
        $masked = @()
        foreach ($item in $itemValues) { $masked += ,(Invoke-IldRedaction -Value $item -Key 'item') }
        $itemValues = $masked
    }
    $os = Get-IldOsBuildNumber
    $report = [ordered]@{
        schema      = 'ild.diagnostic-run/1'
        run_id      = [guid]::NewGuid().ToString()
        mode        = $Mode
        started_at  = $script:IldStartedAt
        finished_at = Get-IldUtcNow
        host        = $os
        admin       = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
        powershell  = $PSVersionTable.PSVersion.ToString()
        culture     = (Get-Culture).Name
        items       = @($itemValues)
        redacted    = $Redact
        extra       = $Extra
    }
    $json = $report | ConvertTo-Json -Depth 12
    $dir = Split-Path -Parent $Path
    if (-not (Test-Path $dir)) { [void](New-Item -ItemType Directory -Path $dir -Force) }
    [IO.File]::WriteAllText($Path, $json, (New-Object System.Text.UTF8Encoding($false)))
    $Path
}

$script:IldStartedAt = Get-IldUtcNow
