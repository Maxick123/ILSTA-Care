param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [int]$Seconds = 480,
  [int]$Interval = 15,
  [string]$OutDirectory = 'C:/Users/Maximus/ilsta-qa-006/reports/local/qa/watch'
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Path $OutDirectory -Force | Out-Null
$stdout = Join-Path $OutDirectory 'stdout.log'
$stderr = Join-Path $OutDirectory 'stderr.log'
$samples = Join-Path $OutDirectory 'samples.csv'
$started = Get-Date
$p = Start-Process -FilePath $ExePath -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
$rows = [System.Collections.Generic.List[object]]::new()
$elapsed = 0
while ($elapsed -lt $Seconds) {
  Start-Sleep -Seconds $Interval
  $elapsed = [int]((Get-Date) - $started).TotalSeconds
  $p.Refresh()
  $alive = -not $p.HasExited
  $exitCode = $null
  if (-not $alive) { $p.WaitForExit(); $exitCode = $p.ExitCode }
  $tree = Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -eq $p.Id -or $_.ParentProcessId -eq $p.Id }
  $rows.Add([pscustomobject]@{
    Seconds = $elapsed; Alive = $alive; ExitCode = $exitCode
    HostPrivateMiB = if ($alive) { [math]::Round($p.PrivateMemorySize64/1MB,2) } else { $null }
    HostWorkingMiB = if ($alive) { [math]::Round($p.WorkingSet64/1MB,2) } else { $null }
    DirectChildren = ($tree | Measure-Object).Count
    Title = if ($alive) { $p.MainWindowTitle } else { $null }
  })
  $rows | Export-Csv -LiteralPath $samples -NoTypeInformation -Encoding utf8
  Write-Host ("{0,4}s alive={1} private={2}" -f $elapsed, $alive, $rows[-1].HostPrivateMiB)
  if (-not $alive) { break }
}
if (-not $p.HasExited) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } }
Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.CommandLine -match 'care\.ilsta\.desktop' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
$rows | Format-Table -AutoSize
