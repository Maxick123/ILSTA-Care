param(
  [string]$NodeBin = '',
  [switch]$SkipDesktopSmoke,
  [string]$VerifiedDesktopSmokeReport = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
Set-Location -LiteralPath $repo
$branch = 'feature/0.0.7-storage-infrastructure'
$version = (Get-Content -LiteralPath (Join-Path $repo 'VERSION') -Raw).Trim()
if ($version -ne '0.0.7') { throw "Expected VERSION 0.0.7, got $version" }
if ((& git branch --show-current).Trim() -ne $branch) { throw "Switch to $branch before finalizing." }
& git merge-base --is-ancestor cddf272 HEAD
if ($LASTEXITCODE -ne 0) { throw 'The responsive profile commit cddf272 is missing.' }
if (@(& git status --porcelain).Count -ne 0) { throw 'Commit or inspect local changes before running the final gate.' }

if ($NodeBin) {
  $node = Join-Path $NodeBin 'node.exe'
  if (-not (Test-Path -LiteralPath $node -PathType Leaf)) { throw "Node executable is missing: $node" }
  $env:Path = "$NodeBin;$env:Path"
}
$nodeMajor = [int]((& node --version).Trim() -replace '^v(\d+)\..*$', '$1')
if ($nodeMajor -lt 24) {
  $codexNode = 'C:\Program Files\WindowsApps\OpenAI.CodexPrimaryRuntime.v26-1205-35-0_26.1205.35.0_x64__3k8sg7r9htsxt\dependencies\node\bin'
  if (Test-Path -LiteralPath (Join-Path $codexNode 'node.exe') -PathType Leaf) {
    $env:Path = "$codexNode;$env:Path"
    $nodeMajor = [int]((& node --version).Trim() -replace '^v(\d+)\..*$', '$1')
  }
}
if ($nodeMajor -lt 24) { throw 'Node 24+ is required. Pass -NodeBin with its bin directory.' }

$exe = Join-Path $repo 'target\release\ilsta-care.exe'
$installer = Join-Path $repo 'target\release\bundle\nsis\ILSTA Care_0.0.7_x64-setup.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Production EXE is missing.' }
$exeFile = Get-Item -LiteralPath $exe
$exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ($exeHash -ne 'BED104D1506D6CEFBC9C08C2DF9AB0A2DA415E5664B0AF64BFDD6CE5D049484B') {
  throw "Production EXE differs from the checked design restoration build: $exeHash"
}
if ($exeFile.VersionInfo.ProductVersion -ne '0.0.7') { throw 'EXE version is not 0.0.7.' }
$logDir = Join-Path $repo ('target\qa-final-0.0.7-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $logDir | Out-Null
$results = [ordered]@{
  Commit = (& git rev-parse --short HEAD).Trim()
  ExeHash = $exeHash
  PlaywrightExit = -1
  DesktopSmoke = 'not-run'
  BundleExit = -1
  InstallerHash = ''
  InstallUninstallExit = -1
  PushExit = -1
}

if ($SkipDesktopSmoke -and $VerifiedDesktopSmokeReport) {
  $evidencePath = (Resolve-Path -LiteralPath $VerifiedDesktopSmokeReport -ErrorAction Stop).Path
  $evidence = Get-Content -LiteralPath $evidencePath -Raw
  if (-not $evidence.Contains($exeHash) -or
      -not $evidence.Contains('Production Tauri') -or
      -not $evidence.Contains('Lite сохранился после перезапуска')) {
    throw 'The prior production smoke report does not identify this EXE and verified UI state.'
  }
  $results.DesktopSmoke = 'passed-prior-verified'
  Write-Output "DESKTOP_SMOKE_EVIDENCE=$evidencePath"
}

Write-Output 'Running the outstanding browser matrix (all routes, 7 sizes, 5 simulated scales).'
$ErrorActionPreference = 'Continue'
& pnpm.cmd --filter '@ilsta/desktop' exec playwright test visual/responsive-layout.spec.ts visual/profile-selection.spec.ts visual/ux-refinement.spec.ts --reporter=line *>&1 |
  Tee-Object -FilePath (Join-Path $logDir 'playwright.log')
$results.PlaywrightExit = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
Write-Output "VISUAL_EXIT_CODE=$($results.PlaywrightExit)"

if (-not $SkipDesktopSmoke) {
  $running = @(Get-CimInstance Win32_Process -Filter "Name = 'ilsta-care.exe'" |
    Where-Object { $_.ExecutablePath -eq $exe })
  if ($running.Count -gt 0) {
    Write-Output 'Close the already running release EXE to begin desktop smoke.'
    for ($i = 0; $i -lt 150 -and $running.Count -gt 0; $i++) {
      Start-Sleep -Seconds 2
      $running = @(Get-CimInstance Win32_Process -Filter "Name = 'ilsta-care.exe'" |
        Where-Object { $_.ExecutablePath -eq $exe })
    }
  }
  if ($running.Count -gt 0) {
    $results.DesktopSmoke = 'blocked-existing-process'
  } else {
    $process = Start-Process -FilePath $exe -PassThru
    $windowReady = $false
    for ($i = 0; $i -lt 30; $i++) {
      Start-Sleep -Seconds 1
      $process.Refresh()
      if ($process.HasExited) { break }
      if ($process.MainWindowHandle -ne [IntPtr]::Zero) { $windowReady = $true; break }
    }
    if ($windowReady) {
      Write-Output "DESKTOP_WINDOW_READY=1 PID=$($process.Id)"
      Write-Output 'Inspect Settings > Performance: Auto, Lite, Balanced, Performance; confirm the active profile and layout at narrow and wide window sizes. Close and reopen the EXE to verify persistence. Close both windows when done.'
      [void]$process.WaitForExit(300000)
      if (-not $process.HasExited) {
        Write-Output 'The first EXE is still open; leaving it untouched.'
        $results.DesktopSmoke = 'timed-out'
      } else {
        $again = Start-Process -FilePath $exe -PassThru
        $againReady = $false
        for ($i = 0; $i -lt 30; $i++) {
          Start-Sleep -Seconds 1
          $again.Refresh()
          if ($again.HasExited) { break }
          if ($again.MainWindowHandle -ne [IntPtr]::Zero) { $againReady = $true; break }
        }
        if ($againReady) {
          Write-Output 'Second launch is ready. Confirm the selected profile persisted, then close the window.'
          [void]$again.WaitForExit(300000)
          if ($again.HasExited) {
            $answer = Read-Host 'Type PASS only if the production UI, four profile choices, persistence, line removal and responsive layout were visibly confirmed'
            $results.DesktopSmoke = if ($answer -ceq 'PASS') { 'passed-manual' } else { 'not-confirmed' }
          } else { $results.DesktopSmoke = 'second-launch-timed-out' }
        } else { $results.DesktopSmoke = 'second-launch-failed' }
      }
    } else { $results.DesktopSmoke = 'launch-failed' }
  }
}
Write-Output "DESKTOP_SMOKE=$($results.DesktopSmoke)"

$reuseVerifiedBundle = $false
if (Test-Path -LiteralPath $installer -PathType Leaf) {
  $old = Get-Item -LiteralPath $installer
  $oldHash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash
  if ($oldHash -eq 'C543BB7153C19A21DB6CDE083DFC6E1B15017C8C781D42D267418C89A64AF489' -and
      $old.Length -gt 100000) {
    $reuseVerifiedBundle = $true
    Write-Output "REUSING_VERIFIED_INSTALLER=$oldHash"
  } elseif ($old.LastWriteTimeUtc -le $exeFile.LastWriteTimeUtc) {
    $quarantine = "$installer.$(Get-Date -Format yyyyMMddHHmmss).unverified"
    if (-not $quarantine.StartsWith($repo + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
      throw 'Refusing to move an installer outside the repository.'
    }
    Move-Item -LiteralPath $installer -Destination $quarantine -ErrorAction Stop
    Write-Output "QUARANTINED_STALE_INSTALLER=$quarantine"
  } else {
    throw 'A newer installer already exists. Inspect it before replacing it.'
  }
}

if ($reuseVerifiedBundle) {
  $results.BundleExit = 0
} else {
  $ErrorActionPreference = 'Continue'
  & pnpm.cmd --filter '@ilsta/desktop' exec tauri bundle --bundles nsis --no-binary-patching *>&1 |
    Tee-Object -FilePath (Join-Path $logDir 'bundle.log')
  $results.BundleExit = $LASTEXITCODE
  $ErrorActionPreference = 'Stop'
}
Write-Output "BUNDLE_EXIT_CODE=$($results.BundleExit)"
if ($results.BundleExit -eq 0 -and (Test-Path -LiteralPath $installer -PathType Leaf)) {
  $installerFile = Get-Item -LiteralPath $installer
  if ((-not $reuseVerifiedBundle -and $installerFile.LastWriteTimeUtc -le $exeFile.LastWriteTimeUtc) -or
      $installerFile.Length -lt 100000) {
    throw 'The newly built installer is older than the EXE or unexpectedly small.'
  }
  $results.InstallerHash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash
  $ErrorActionPreference = 'Continue'
  & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $repo 'scripts\qa\test-nsis-isolated.ps1') -InstallerPath $installer *>&1 |
    Tee-Object -FilePath (Join-Path $logDir 'install-uninstall.log')
  $results.InstallUninstallExit = $LASTEXITCODE
  $ErrorActionPreference = 'Stop'
  Write-Output "NSIS_QA_EXIT_CODE=$($results.InstallUninstallExit)"
}

$summary = Join-Path $logDir 'result.json'
$results | ConvertTo-Json | Set-Content -LiteralPath $summary -Encoding UTF8
Write-Output "QA_RESULT=$summary"

# This is a draft PR branch. Push the verified source even if environment-specific
# visual or installer gates fail; do not merge or publish a release.
$ErrorActionPreference = 'Continue'
& git push origin $branch
$results.PushExit = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
$results | ConvertTo-Json | Set-Content -LiteralPath $summary -Encoding UTF8
Write-Output "GIT_PUSH_EXIT_CODE=$($results.PushExit)"
if ($results.PlaywrightExit -ne 0 -or $results.DesktopSmoke -notin @('passed-manual', 'passed-prior-verified') -or
    $results.BundleExit -ne 0 -or $results.InstallUninstallExit -ne 0 -or $results.PushExit -ne 0) {
  throw "The final acceptance gate is incomplete. See $summary and its logs."
}
Write-Output "ILSTA_0_0_7_FINAL_QA_PASS=1"
