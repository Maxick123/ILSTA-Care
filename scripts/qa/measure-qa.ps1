param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][string]$Label,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [string]$CheckpointsSeconds = '2,60,300,900,1800,2700,3600',
  [string]$WebView2Arguments = ''
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) { throw "Executable missing: $ExePath" }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

Add-Type @"
using System;using System.Runtime.InteropServices;
public class QaWindow { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
public struct RECT { public int Left, Top, Right, Bottom; } }
"@

if ($WebView2Arguments) { $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $WebView2Arguments }
$process = Start-Process -FilePath $ExePath -PassThru
$startedUtc = (Get-Date).ToUniversalTime().ToString('o')
$timer = [System.Diagnostics.Stopwatch]::StartNew()
$rows = [System.Collections.Generic.List[object]]::new()
$summary = [System.Collections.Generic.List[object]]::new()
$previousCpu = @{}
$previousTime = 0.0
$ids = $null
Write-Host "Started $Label root PID $($process.Id) at $startedUtc"

function Get-GpuUsage([System.Collections.Generic.HashSet[int]]$ids) {
  $dedicated = 0L; $shared = 0L; $committed = 0L; $perPid = @{}
  foreach ($counter in @(
      @{ Path = '\GPU Process Memory(*)\Dedicated Usage'; Key = 'dedicated' },
      @{ Path = '\GPU Process Memory(*)\Shared Usage'; Key = 'shared' },
      @{ Path = '\GPU Process Memory(*)\Total Committed'; Key = 'committed' })) {
    $sample = Get-Counter -Counter $counter.Path -ErrorAction SilentlyContinue
    if (-not $sample) { continue }
    foreach ($entry in $sample.CounterSamples) {
      if ($entry.InstanceName -match '^pid_(\d+)_') {
        $targetId = [int]$Matches[1]
        if ($ids.Contains($targetId)) {
          if (-not $perPid.ContainsKey($targetId)) { $perPid[$targetId] = @{ dedicated = 0L; shared = 0L; committed = 0L } }
          $perPid[$targetId][$counter.Key] += [long]$entry.CookedValue
        }
      }
    }
  }
  foreach ($key in $perPid.Keys) {
    $dedicated += $perPid[$key].dedicated; $shared += $perPid[$key].shared; $committed += $perPid[$key].committed
  }
  return @{ DedicatedBytes = $dedicated; SharedBytes = $shared; CommittedBytes = $committed; PerPid = $perPid }
}

try {
  $checkpointList = $CheckpointsSeconds.Split(',') | ForEach-Object { [int]$_.Trim() }
  foreach ($checkpoint in ($checkpointList | Sort-Object -Unique)) {
    while ($timer.Elapsed.TotalSeconds -lt $checkpoint) {
      Start-Sleep -Milliseconds ([math]::Min(1000, [math]::Max(100, ($checkpoint - $timer.Elapsed.TotalSeconds) * 1000)))
    }
    $elapsed = $timer.Elapsed.TotalSeconds
    $process.Refresh()
    $alive = -not $process.HasExited
    $rect = New-Object QaWindow+RECT
    $rectOk = if ($alive -and $process.MainWindowHandle -ne 0) { [QaWindow]::GetWindowRect($process.MainWindowHandle, [ref]$rect) } else { $false }
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add([int]$process.Id)
    $added = $true
    while ($added) {
      $added = $false
      foreach ($candidate in $all) {
        if ($ids.Contains([int]$candidate.ParentProcessId) -and $ids.Add([int]$candidate.ProcessId)) { $added = $true }
      }
    }
    $totalPrivate = 0L; $totalWorking = 0L; $totalCpuDelta = 0.0; $count = 0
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
    $gpu = Get-GpuUsage -ids $ids
    $duration = $elapsed - $previousTime
    $summary.Add([pscustomobject]@{
      Label=$Label; StartedUtc=$startedUtc; CheckpointSeconds=$checkpoint; ActualSeconds=[math]::Round($elapsed,2)
      RootPid=$process.Id; Alive=$alive; ProcessCount=$count
      PrivateMiB=[math]::Round($totalPrivate/1MB,2)
      WorkingSetMiB=[math]::Round($totalWorking/1MB,2)
      GpuDedicatedMiB=[math]::Round($gpu.DedicatedBytes/1MB,2)
      GpuSharedMiB=[math]::Round($gpu.SharedBytes/1MB,2)
      GpuCommittedMiB=[math]::Round($gpu.CommittedBytes/1MB,2)
      WindowWidth=if ($rectOk) { $rect.Right - $rect.Left } else { $null }
      WindowHeight=if ($rectOk) { $rect.Bottom - $rect.Top } else { $null }
      Title=if ($alive) { $process.MainWindowTitle } else { $null }
      WindowHandle=if ($alive) { $process.MainWindowHandle } else { $null }
      CpuDeltaSeconds=[math]::Round($totalCpuDelta,4)
      CpuPercentOneCore=if ($previousTime -gt 0 -and $duration -gt 0) { [math]::Round($totalCpuDelta/$duration*100,3) } else { $null }
    })
    $previousCpu = $currentCpu
    $previousTime = $elapsed
    $rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-processes.csv") -NoTypeInformation -Encoding utf8
    $summary | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-summary.csv") -NoTypeInformation -Encoding utf8
    Write-Host ("Captured {0} at {1}s: {2} MiB private, GPU dedicated {3} MiB, shared {4} MiB, {5} processes, alive={6}" -f $Label, $checkpoint, [math]::Round($totalPrivate/1MB,2), [math]::Round($gpu.DedicatedBytes/1MB,2), [math]::Round($gpu.SharedBytes/1MB,2), $count, $alive)
    if (-not $alive) { break }
  }
} finally {
  $timer.Stop()
  $rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-processes.csv") -NoTypeInformation -Encoding utf8
  $summary | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-summary.csv") -NoTypeInformation -Encoding utf8
  if (-not $process.HasExited) { [void]$process.CloseMainWindow(); if (-not $process.WaitForExit(15000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue } }
  if ($null -ne $ids) {
    Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue |
      Where-Object { $ids.Contains([int]$_.ProcessId) -and $_.CommandLine -match 'care\.ilsta\.desktop' } |
      ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  }
  Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
}
$summary | Format-Table -AutoSize
