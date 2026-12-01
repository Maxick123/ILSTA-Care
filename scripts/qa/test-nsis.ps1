param(
  [Parameter(Mandatory = $true)][string]$InstallerPath,
  [string]$InstallDirectory = 'C:\Users\Maximus\ilsta-qa-installed',
  [string]$OutputDirectory = 'C:/Users/Maximus/ilsta-qa-006/reports/local/qa/nsis'
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$log = Join-Path $OutputDirectory 'nsis.log'
function Write-Log([string]$message) {
  $line = "[{0}] {1}" -f (Get-Date).ToString('s'), $message
  Write-Host $line
  Add-Content -LiteralPath $log -Value $line
}

function Get-UninstallKey {
  @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
  ) | ForEach-Object { Get-ItemProperty $_ -ErrorAction SilentlyContinue } |
    Where-Object { $_.DisplayName -like '*ILSTA*' } |
    Select-Object DisplayName, DisplayVersion, Publisher, InstallLocation, UninstallString, PSPath
}

Write-Log "installer: $InstallerPath"
$before = @(Get-UninstallKey)
Write-Log ("uninstall keys before: {0}" -f $before.Count)

$installer = (Resolve-Path -LiteralPath $InstallerPath).Path
$process = Start-Process -FilePath $installer -ArgumentList '/S', "/D=$InstallDirectory" -PassThru -Wait
Write-Log ("installer exit code: {0}" -f $process.ExitCode)
Start-Sleep -Seconds 4

$files = @()
if (Test-Path -LiteralPath $InstallDirectory) {
  $files = Get-ChildItem -LiteralPath $InstallDirectory -Recurse -File | Select-Object FullName, Length
}
Write-Log ("installed files: {0}" -f $files.Count)
$files | ForEach-Object { Write-Log ("  {0} ({1} bytes)" -f $_.FullName, $_.Length) }

$after = @(Get-UninstallKey)
Write-Log ("uninstall keys after: {0}" -f $after.Count)
$after | ForEach-Object { Write-Log ("  {0} | {1} | {2}" -f $_.DisplayName, $_.DisplayVersion, $_.InstallLocation) }

$exe = Join-Path $InstallDirectory 'ILSTA Care.exe'
if (-not (Test-Path -LiteralPath $exe)) {
  $candidate = $files | Where-Object { $_.FullName -like '*.exe' -and $_.FullName -notlike '*uninstall*' } | Select-Object -First 1
  if ($candidate) { $exe = $candidate.FullName }
}
Write-Log "launching installed exe: $exe"
$app = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 20
$app.Refresh()
$tree = Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -eq $app.Id -or $_.ParentProcessId -eq $app.Id }
Write-Log ("installed app alive={0} title='{1}' children={2} privateMiB={3}" -f (-not $app.HasExited), $app.MainWindowTitle, ($tree | Measure-Object).Count, [math]::Round($app.PrivateMemorySize64/1MB, 1))
if (-not $app.HasExited) { [void]$app.CloseMainWindow(); $app.WaitForExit(15000) | Out-Null }
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.CommandLine -match 'care\.ilsta\.desktop' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

$uninstaller = Join-Path $InstallDirectory 'uninstall.exe'
Write-Log "uninstaller exists: $(Test-Path -LiteralPath $uninstaller)"
if (Test-Path -LiteralPath $uninstaller) {
  $remove = Start-Process -FilePath $uninstaller -ArgumentList '/S' -PassThru -Wait
  Write-Log ("uninstaller exit code: {0}" -f $remove.ExitCode)
  Start-Sleep -Seconds 8
}

$remaining = @()
if (Test-Path -LiteralPath $InstallDirectory) { $remaining = Get-ChildItem -LiteralPath $InstallDirectory -Recurse -File -ErrorAction SilentlyContinue }
Write-Log ("files remaining after uninstall: {0}" -f $remaining.Count)
$remaining | ForEach-Object { Write-Log ("  leftover: {0}" -f $_.FullName) }

$keysAfterRemoval = @(Get-UninstallKey)
Write-Log ("uninstall keys after removal: {0}" -f $keysAfterRemoval.Count)
$keysAfterRemoval | ForEach-Object { Write-Log ("  leftover key: {0}" -f $_.PSPath) }
