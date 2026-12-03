param(
  [Parameter(Mandatory = $true)][string]$MatrixPath,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [int]$WarmupSeconds = 60,
  [int]$SettleSeconds = 30
)

$ErrorActionPreference = 'Stop'
$matrix = Get-Content -LiteralPath $MatrixPath -Raw | ConvertFrom-Json
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$measure = Join-Path (Split-Path $PSScriptRoot -Parent) 'measure-process-tree.ps1'
if (-not (Test-Path -LiteralPath $measure)) { throw "measure script missing: $measure" }
$logPath = Join-Path $OutputDirectory 'matrix.log'

function Write-Log([string]$message) {
  $line = "[{0}] {1}" -f (Get-Date).ToString('s'), $message
  Write-Host $line
  Add-Content -LiteralPath $logPath -Value $line
}

function Stop-AppProcesses {
  Get-Process -Name 'ilsta-care' -ErrorAction SilentlyContinue | ForEach-Object {
    try { [void]$_.CloseMainWindow() } catch { }
  }
  Start-Sleep -Seconds 8
  Get-Process -Name 'ilsta-care' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.CommandLine -match 'care\.ilsta\.desktop' } | ForEach-Object {
    Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
  }
  Start-Sleep -Seconds 3
}

function Wait-Ready {
  for ($i = 0; $i -lt 60; $i++) {
    $busy = (Get-Process -Name 'ilsta-care' -ErrorAction SilentlyContinue | Measure-Object).Count
    if ($busy -eq 0) { return }
    Start-Sleep -Seconds 1
  }
}

Write-Log ("matrix start: {0} runs" -f $matrix.runs.Count)
foreach ($run in $matrix.runs) {
  Write-Log ("preparing {0} ({1})" -f $run.label, $run.exe)
  Stop-AppProcesses
  Wait-Ready
  Start-Sleep -Seconds $SettleSeconds

  if ($run.warmup -ne $false) {
    Write-Log ("warmup {0} for {1}s" -f $run.label, $WarmupSeconds)
    $warm = Start-Process -FilePath $run.exe -PassThru
    Start-Sleep -Seconds $WarmupSeconds
    if (-not $warm.HasExited) {
      [void]$warm.CloseMainWindow()
      if (-not $warm.WaitForExit(15000)) { Stop-Process -Id $warm.Id -Force -ErrorAction SilentlyContinue }
    }
    Stop-AppProcesses
    Start-Sleep -Seconds 10
  }

  Write-Log ("measuring {0} checkpoints {1}" -f $run.label, ($run.checkpoints -join ','))
  $checkpoints = @()
  foreach ($value in $run.checkpoints) { $checkpoints += [int]$value }
  & $measure -ExePath $run.exe -Label $run.label -OutputDirectory $OutputDirectory -CheckpointsSeconds $checkpoints
  Write-Log ("measured {0}" -f $run.label)
  Stop-AppProcesses
  Start-Sleep -Seconds $SettleSeconds
}
Write-Log 'matrix complete'
