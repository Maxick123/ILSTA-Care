$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $root 'VERSION') -Raw).Trim()
$rootPackage = Get-Content -LiteralPath (Join-Path $root 'package.json') -Raw | ConvertFrom-Json
$desktopPackage = Get-Content -LiteralPath (Join-Path $root 'apps/desktop/package.json') -Raw | ConvertFrom-Json
$contractsPackage = Get-Content -LiteralPath (Join-Path $root 'packages/contracts/package.json') -Raw | ConvertFrom-Json
$tauriConfig = Get-Content -LiteralPath (Join-Path $root 'apps/desktop/src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
$cargo = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
$cargoVersion = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value

$values = [ordered]@{
  'package.json' = $rootPackage.version
  'apps/desktop/package.json' = $desktopPackage.version
  'packages/contracts/package.json' = $contractsPackage.version
  'apps/desktop/src-tauri/tauri.conf.json' = $tauriConfig.version
  'Cargo.toml' = $cargoVersion
}

foreach ($name in $values.Keys) {
  if ($values[$name] -ne $version) {
    throw "Version mismatch: $name is $($values[$name]), VERSION is $version"
  }
}
Write-Output "Version synchronized: $version"
