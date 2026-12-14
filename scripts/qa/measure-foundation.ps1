param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][string]$Label,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [int]$DurationSeconds = 60,
  [int]$SampleSeconds = 5,
  [int]$AttachProcessId = 0
)
$ErrorActionPreference = 'Stop'
if ($DurationSeconds -lt 10 -or $DurationSeconds -gt 7200 -or $SampleSeconds -lt 1) { throw 'Invalid measurement interval.' }
if ($Label -notmatch '^[a-zA-Z0-9_-]+$') { throw 'Invalid label.' }
$exe = (Resolve-Path -LiteralPath $ExePath).Path
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$rows = [Collections.Generic.List[object]]::new()
$details = [Collections.Generic.List[object]]::new()
$clock = [Diagnostics.Stopwatch]::StartNew()
$owned = $AttachProcessId -eq 0
$app = if ($owned) { Start-Process -FilePath $exe -PassThru } else { Get-Process -Id $AttachProcessId }
if ($app.Path -ne $exe) { throw 'Selected PID is not the expected executable.' }
$launchReadyMs = $null
$previousCpu = @{}
$previousElapsed = 0.0
$logicalCpus = [Environment]::ProcessorCount
$metadata = [ordered]@{
  Label=$Label; StartedUtc=[DateTime]::UtcNow.ToString('o'); ExeSha256=(Get-FileHash -LiteralPath $exe).Hash
  RootPid=$app.Id; Attached=(-not $owned); DurationSeconds=$DurationSeconds; SampleSeconds=$SampleSeconds
  Os=[Environment]::OSVersion.VersionString; LogicalCpus=$logicalCpus
  Note='Non-isolated desktop. Working Set sum may double-count shared pages. LaunchReadyMs means first HWND, not first content paint. GPU maximum engine percent is not total GPU load. Null means unavailable, never zero by assumption.'
}
$metadata | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory "$Label-metadata.json") -Encoding UTF8
try {
  while ($true) {
    $app.Refresh()
    if ($app.HasExited) { throw "Measured root exited early: $($app.ExitCode)" }
    if ($null -eq $launchReadyMs -and $app.MainWindowHandle -ne [IntPtr]::Zero) { $launchReadyMs = $clock.ElapsedMilliseconds }
    $elapsed = $clock.Elapsed.TotalSeconds
    $processes = @(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,CommandLine)
    $ids = [Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($app.Id)
    do {
      $added = $false
      foreach ($candidate in $processes) {
        if ($ids.Contains([int]$candidate.ParentProcessId) -and $ids.Add([int]$candidate.ProcessId)) { $added = $true }
      }
    } while ($added)
    $privateBytes=0L; $workingBytes=0L; $cpuDelta=0.0; $count=0
    $currentCpu=@{}
    foreach ($entry in $processes | Where-Object { $ids.Contains([int]$_.ProcessId) }) {
      $child = Get-Process -Id $entry.ProcessId -ErrorAction SilentlyContinue
      if ($null -eq $child) { continue }
      $cpu = [double]$child.TotalProcessorTime.TotalSeconds
      $currentCpu[$child.Id]=$cpu
      if ($previousCpu.ContainsKey($child.Id)) { $cpuDelta += [Math]::Max(0,$cpu-$previousCpu[$child.Id]) }
      elseif ($previousElapsed -gt 0) { $cpuDelta += $cpu }
      $privateBytes += $child.PrivateMemorySize64
      $workingBytes += $child.WorkingSet64
      $count++
      $kind = if ($child.Id -eq $app.Id) { 'host-core' } elseif ($entry.CommandLine -match '--type=renderer') { 'renderer' } elseif ($entry.CommandLine -match '--type=gpu-process') { 'gpu' } else { $entry.Name }
      $details.Add([pscustomobject]@{ElapsedSeconds=[Math]::Round($elapsed,3);Pid=$child.Id;Kind=$kind;PrivateBytes=$child.PrivateMemorySize64;WorkingSetBytes=$child.WorkingSet64;CpuSeconds=$cpu})
    }
    $gpuDedicated=$null; $gpuShared=$null; $gpuMaxEngine=$null
    try {
      $mem = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction Stop | Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids.Contains([int]$Matches[1]) })
      if ($mem.Count -gt 0) {
        $gpuDedicated=[long](($mem | Measure-Object DedicatedUsage -Sum).Sum)
        $gpuShared=[long](($mem | Measure-Object SharedUsage -Sum).Sum)
      }
      $engines = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction Stop | Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids.Contains([int]$Matches[1]) })
      if ($engines.Count -gt 0) { $gpuMaxEngine=[double](($engines | Measure-Object UtilizationPercentage -Maximum).Maximum) }
    } catch { Write-Warning 'GPU counters unavailable for this sample.' }
    $oneCore = if ($previousElapsed -gt 0) { 100*$cpuDelta/($elapsed-$previousElapsed) } else { $null }
    $rows.Add([pscustomobject]@{ElapsedSeconds=[Math]::Round($elapsed,3);RootPid=$app.Id;ProcessCount=$count;PrivateBytes=$privateBytes;WorkingSetBytes=$workingBytes;CpuPercentOneCore=$oneCore;CpuPercentMachine=if($null -ne $oneCore){$oneCore/$logicalCpus}else{$null};GpuDedicatedBytes=$gpuDedicated;GpuSharedBytes=$gpuShared;GpuMaxEnginePercent=$gpuMaxEngine;LaunchReadyMs=$launchReadyMs})
    $rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-summary.csv") -NoTypeInformation -Encoding UTF8
    $details | Export-Csv -LiteralPath (Join-Path $OutputDirectory "$Label-processes.csv") -NoTypeInformation -Encoding UTF8
    $previousCpu=$currentCpu; $previousElapsed=$elapsed
    if ($rows.Count -eq 1 -or [int]$elapsed % 60 -lt $SampleSeconds) { Write-Output "$Label elapsed=$([int]$elapsed) privateMiB=$([Math]::Round($privateBytes/1MB,2)) processes=$count" }
    if ($elapsed -ge $DurationSeconds) { break }
    $next = [Math]::Min($DurationSeconds,$elapsed+$SampleSeconds)
    while ($clock.Elapsed.TotalSeconds -lt $next) { Start-Sleep -Milliseconds 250 }
  }
} finally {
  $clock.Stop()
  if ($owned -and -not $app.HasExited) {
    [void]$app.CloseMainWindow()
    if (-not $app.WaitForExit(15000)) { Write-Warning "Owned process $($app.Id) did not close; left running for inspection." }
  }
  $metadata['ElapsedSeconds']=$clock.Elapsed.TotalSeconds
  $metadata['LaunchReadyMs']=$launchReadyMs
  $metadata['RootExited']=$app.HasExited
  $metadata | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory "$Label-metadata.json") -Encoding UTF8
}
