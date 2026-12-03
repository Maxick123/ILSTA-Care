$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

function Invoke-Checked([string]$Label, [string]$Command, [string[]]$Arguments) {
  Write-Output "==> $Label"
  & $Command @Arguments
  if ($LASTEXITCODE -ne 0) { throw "$Label failed with exit code $LASTEXITCODE" }
}

& (Join-Path $PSScriptRoot 'check-version.ps1')
Invoke-Checked 'Cargo fmt' 'cargo' @('fmt', '--all', '--', '--check')
Invoke-Checked 'Cargo check' 'cargo' @('check', '--workspace', '--locked')
Invoke-Checked 'Cargo test' 'cargo' @('test', '--workspace', '--locked')
Invoke-Checked 'Cargo clippy' 'cargo' @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
Invoke-Checked 'TypeScript' 'pnpm' @('--filter', '@ilsta/desktop', 'typecheck')
Invoke-Checked 'ESLint' 'pnpm' @('--filter', '@ilsta/desktop', 'lint')
Invoke-Checked 'Frontend tests' 'pnpm' @('--filter', '@ilsta/desktop', 'test')
Invoke-Checked 'Frontend build' 'pnpm' @('--filter', '@ilsta/desktop', 'build:web')
$frontendDist = Join-Path $root 'apps/desktop/dist'
$forbiddenAssets = @(Get-ChildItem -LiteralPath $frontendDist -Recurse -File | Where-Object { $_.Name -match 'obsidian-pc-lit|^dashboard(?:-performance)?\.png$|^digital-pc\.png$' })
if ($forbiddenAssets.Count -gt 0) { throw "Unlicensed visual asset in frontend bundle: $($forbiddenAssets[0].FullName)" }
Write-Output 'Visual asset exclusion: passed'
