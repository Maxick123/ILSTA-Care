param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][string]$Label,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [int[]]$CheckpointsSeconds = @(2, 30, 600, 1800, 3600)
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) { throw "Executable missing: $ExePath" }
if ($CheckpointsSeconds.Count -eq 0 -or ($CheckpointsSeconds | Where-Object { $_ -lt 0 }).Count -gt 0) { throw 'Checkpoints must be non-negative.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$exe = (Resolve-Path -LiteralPath $ExePath).Path
$startedUtc = (Get-Date).ToUniversalTime().ToString('o')
$process = Start-Process -FilePath $exe -PassThru
$timer = [System.Diagnostics.Stopwatch]::StartNew()
$rows = [System.Collections.Generic.List[object]]::new()
$summary = [System.Collections.Generic.List[object]]::new()
$previousCpu = @{}
$previousTime = 0.0
Write-Host "Started $Label root PID $($process.Id) at $startedUtc"

try {
  foreach ($checkpoint in ($CheckpointsSeconds | Sort-Object -Unique)) {
    while ($timer.Elapsed.TotalSeconds -lt $checkpoint) {
      Start-Sleep -Milliseconds ([math]::Min(1000, [math]::Max(100, ($checkpoint - $timer.Elapsed.TotalSeconds) * 1000)))
    }
    $elapsed = $timer.Elapsed.TotalSeconds
    Write-Host "Sampling $Label at ${checkpoint}s (actual $([math]::Round($elapsed,2))s)"
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add([int]$process.Id)
    do {
      $added = $false
      foreach ($candidate in $all) {
        if ($ids.Contains([int]$candidate.ParentProcessId) -and $ids.Add([int]$candidate.ProcessId)) { $added = $true }
      }
    } while ($added)

    $totalPrivate = [long]0
    $totalWorking = [long]0
    $totalCpuDelta = 0.0
    $count = 0
    $currentCpu = @{}
    foreach ($item in $all | Where-Object { $ids.Contains([int]$_.ProcessId) }) {
      $p = Get-Process -Id $item.ProcessId -ErrorAction SilentlyContinue
      if (-not $p) { continue }
      $kind = if ($item.ProcessId -eq $process.Id) { 'TauriHost+RustCore' }
        elseif ($item.CommandLine -match '--type=renderer') { 'WebView2Renderer' }
        elseif ($item.CommandLine -match '--type=gpu-process') { 'WebView2GPU' }
        elseif ($item.CommandLine -match '--type=utility') { 'WebView2Utility' }
        elseif ($item.CommandLine -match '--type=crashpad-handler') { 'WebView2Crashpad' }
        elseif ($item.Name -like '*webview*') { 'WebView2Browser' }
        else { 'OtherChild' }
      $cpu = if ($null -eq $p.CPU) { 0.0 } else { [double]$p.CPU }
      $currentCpu[[int]$p.Id] = $cpu
      if ($previousCpu.ContainsKey([int]$p.Id)) { $totalCpuDelta += [math]::Max(0, $cpu - $previousCpu[[int]$p.Id]) }
      $totalPrivate += [long]$p.PrivateMemorySize64
      $totalWorking += [long]$p.WorkingSet64
      $count++
      $rows.Add([pscustomobject]@{
        Label=$Label; CheckpointSeconds=$checkpoint; ActualSeconds=[math]::Round($elapsed,2)
        Pid=$p.Id; ParentPid=$item.ParentProcessId; Kind=$kind; Name=$p.ProcessName
        PrivateMiB=[math]::Round($p.PrivateMemorySize64/1MB,2)
        WorkingSetMiB=[math]::Round($p.WorkingSet64/1MB,2)
        CpuSeconds=[math]::Round($cpu,4)
      })
    }
    $duration = $elapsed - $previousTime
    $summary.Add([pscustomobject]@{
      Label=$Label; StartedUtc=$startedUtc; CheckpointSeconds=$checkpoint; ActualSeconds=[math]::Round($elapsed,2)
      RootPid=$process.Id; ProcessCount=$count
      PrivateMiB=[math]::Round($totalPrivate/1MB,2)
      WorkingSetMiB=[math]::Round($totalWorking/1MB,2)
      CpuDeltaSeconds=[math]::Round($totalCpuDelta,4)
      CpuPercentOneCore=if ($previousTime -gt 0 -and $duration -gt 0) { [math]::Round($totalCpuDelta/$duration*100,3) } else { $null }
    })
    $previousCpu = $currentCpu
    $previousTime = $elapsed
    $rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-processes.csv") -NoTypeInformation -Encoding utf8
    $summary | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-summary.csv") -NoTypeInformation -Encoding utf8
    Write-Host "Captured $Label at ${checkpoint}s: $([math]::Round($totalPrivate/1MB,2)) MiB across $count processes"
  }
} finally {
  $timer.Stop()
  $rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-processes.csv") -NoTypeInformation -Encoding utf8
  $summary | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-summary.csv") -NoTypeInformation -Encoding utf8
  if (-not $process.HasExited) { [void]$process.CloseMainWindow(); if (-not $process.WaitForExit(10000)) { Stop-Process -Id $process.Id -ErrorAction SilentlyContinue } }
}
$summary | Format-Table -AutoSize
