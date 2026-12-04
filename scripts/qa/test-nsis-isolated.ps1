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
$uninstall = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
Write-Output "NSIS_UNINSTALL_EXIT_CODE=$($uninstall.ExitCode)"
if ($uninstall.ExitCode -ne 0) { throw "Uninstall failed. Inspect $installDir." }
Start-Sleep -Seconds 2
if ((Test-Path -LiteralPath $app[0].FullName) -or (Test-Path -LiteralPath $uninstaller)) {
  throw "Installed binaries remain in $installDir after uninstall."
}
Write-Output 'NSIS_INSTALL_UNINSTALL_PASS=1'
