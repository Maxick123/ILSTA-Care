param(
  [string]$ArchiveDirectory = (Join-Path (Split-Path -Parent $PSScriptRoot) 'tools')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $root 'target/.tauri'
$nsisArchive = Join-Path $ArchiveDirectory 'nsis-3.13.zip'
$pluginArchive = Join-Path $ArchiveDirectory 'nsis_tauri_utils.zip'

function Assert-Hash([string]$Path, [string]$Expected) {
  if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw "Missing file: $Path"
  }
  $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
  if ($actual -ne $Expected) {
    throw "SHA-256 mismatch: $Path"
  }
}

Assert-Hash $nsisArchive 'BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8'
Assert-Hash $pluginArchive '83AEDE92017AC290A7F2BD606B01950CAB2C0E88093D5F2DC9D2AE83BD94DB96'
New-Item -ItemType Directory -Force -Path $cache | Out-Null

$nsis = Join-Path $cache 'NSIS-3.13'
if (-not (Test-Path -LiteralPath $nsis)) {
  $extracted = Join-Path $cache 'nsis-3.13'
  if (Test-Path -LiteralPath $extracted) {
    throw "Stale extraction: $extracted"
  }
  Expand-Archive -LiteralPath $nsisArchive -DestinationPath $cache
  Rename-Item -LiteralPath $extracted -NewName 'NSIS-3.13'
}
$nsisExe = Join-Path $nsis 'NSIS.exe'
if ((Get-FileHash -LiteralPath $nsisExe -Algorithm SHA1).Hash -ne '6D45D4E8CCF18FE1FDAC9164058F356102A2ECF2') {
  throw "NSIS executable hash mismatch: $nsisExe"
}

$plugin = Join-Path $cache 'NSIS-plugins/nsis_tauri_utils-0.6.1'
if (-not (Test-Path -LiteralPath $plugin)) {
  Expand-Archive -LiteralPath $pluginArchive -DestinationPath $plugin
}
$expected = @{
  'x86-unicode' = 'FC918620B9B0CF5166BF2D341E961C60A10B27161F668225E6BFF41E5371A8B9'
  'x86-ansi' = 'F4987CF181A1B52DCDCE0FC0CE5E1674BEE9B6D10BDA9BFD69E136B36D517014'
  'amd64-unicode' = '5DC24F5CEB783D7E90BFBE62548CFBB059B1CB9AD7618CBDBFA28FA5D3B992D6'
}
foreach ($target in $expected.Keys) {
  Assert-Hash (Join-Path $plugin "Plugins/$target/nsis_tauri_utils.dll") $expected[$target]
}

Write-Output "Verified NSIS 3.13 and Tauri NSIS plugin 0.6.1 in $cache"
