param([Parameter(Mandatory = $true)][string]$InstallerPath)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$target = Join-Path $repo 'target'
$installDir = Join-Path $target ('qa-install-' + [guid]::NewGuid().ToString('N'))
$installer = (Resolve-Path -LiteralPath $InstallerPath).Path
if (-not (Test-Path -LiteralPath $target -PathType Container)) { throw 'Target directory is missing.' }
if (-not $installDir.StartsWith($target + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
  throw 'Refusing to install outside this checkout target directory.'
}
Write-Output "QA_INSTALL_DIRECTORY=$installDir"
$install = Start-Process -FilePath $installer -ArgumentList @('/S', "/D=$installDir") -WindowStyle Hidden -Wait -PassThru
Write-Output "NSIS_INSTALL_EXIT_CODE=$($install.ExitCode)"
if ($install.ExitCode -ne 0) { throw 'NSIS installation failed.' }
$files = @(Get-ChildItem -LiteralPath $installDir -File -ErrorAction Stop)
$app = @($files | Where-Object { $_.Extension -eq '.exe' -and $_.Name -ne 'uninstall.exe' })
$uninstaller = Join-Path $installDir 'uninstall.exe'
if ($app.Count -ne 1 -or -not (Test-Path -LiteralPath $uninstaller -PathType Leaf)) {
  throw "Unexpected install contents. Inspect $installDir before uninstalling."
}
Write-Output "QA_INSTALLED_EXE=$($app[0].FullName)"
$releaseExe = Join-Path $repo 'target/release/ilsta-care.exe'
if (-not (Test-Path -LiteralPath $releaseExe -PathType Leaf)) { throw 'Release EXE is missing for package comparison.' }
$installedHash = (Get-FileHash -LiteralPath $app[0].FullName -Algorithm SHA256).Hash
$releaseHash = (Get-FileHash -LiteralPath $releaseExe -Algorithm SHA256).Hash
Write-Output "NSIS_INSTALLED_EXE_SHA256=$installedHash"
if ($installedHash -ne $releaseHash) { throw 'Installed EXE differs from the checked release EXE.' }
$installedProcess = Start-Process -FilePath $app[0].FullName -PassThru
$windowReady = $false
for ($attempt = 0; $attempt -lt 30; $attempt++) {
  Start-Sleep -Seconds 1
  $installedProcess.Refresh()
  if ($installedProcess.HasExited) { break }
  if ($installedProcess.MainWindowHandle -ne [IntPtr]::Zero) { $windowReady = $true; break }
}
if (-not $windowReady) {
  if (-not $installedProcess.HasExited) { $installedProcess.Kill() }
  throw 'Installed EXE did not open a window.'
}
Write-Output 'NSIS_INSTALLED_WINDOW_READY=1'
[void]$installedProcess.CloseMainWindow()
if (-not $installedProcess.WaitForExit(15000)) { throw 'Installed EXE did not close normally.' }
Write-Output "NSIS_INSTALLED_EXIT_CODE=$($installedProcess.ExitCode)"
if ($installedProcess.ExitCode -ne 0) { throw 'Installed EXE exited with an error.' }
$uninstall = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
Write-Output "NSIS_UNINSTALL_EXIT_CODE=$($uninstall.ExitCode)"
if ($uninstall.ExitCode -ne 0) { throw "Uninstall failed. Inspect $installDir." }
Start-Sleep -Seconds 2
if ((Test-Path -LiteralPath $app[0].FullName) -or (Test-Path -LiteralPath $uninstaller)) {
  throw "Installed binaries remain in $installDir after uninstall."
}
Write-Output 'NSIS_INSTALL_UNINSTALL_PASS=1'
