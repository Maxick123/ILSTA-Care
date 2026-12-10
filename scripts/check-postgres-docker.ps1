# Starts an isolated PostgreSQL with no host ports and no persistent volume.
# Requires a running Docker Desktop; no production database is contacted.
$ErrorActionPreference = 'Stop'
$name = 'ilsta-pg-test-' + [guid]::NewGuid().ToString('N').Substring(0, 12)
$migrations = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../server/postgres')).Path
& docker info --format '{{.ServerVersion}}' | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Docker daemon is unavailable.' }
$started = $false
try {
  & docker run --rm --detach --name $name --network none `
    --env POSTGRES_USER=ilsta_test --env POSTGRES_PASSWORD=local-test-only `
    --env POSTGRES_DB=ilsta_test --mount "type=bind,source=$migrations,target=/migrations,readonly" postgres:16 | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'Could not start disposable PostgreSQL.' }
  $started = $true
  $ready = $false
  for ($attempt = 0; $attempt -lt 30; $attempt++) {
    & docker exec $name pg_isready -U ilsta_test -d ilsta_test 2>&1 | Out-Null
    if ($LASTEXITCODE -eq 0) { $ready = $true; break }
    Start-Sleep -Seconds 1
  }
  if (-not $ready) { throw 'Disposable PostgreSQL did not become ready.' }
  foreach ($file in @('0001_infrastructure.sql', '0002_feedback_review.sql',
      '0001_infrastructure.sql', '0002_feedback_review.sql', 'test_migrations.sql')) {
    & docker exec $name psql -X -v ON_ERROR_STOP=1 -U ilsta_test -d ilsta_test --file="/migrations/$file"
    if ($LASTEXITCODE -ne 0) { throw "Migration test failed at $file." }
  }
  Write-Output 'POSTGRES_MIGRATIONS_EXIT_CODE=0 (isolated PostgreSQL 16)'
} finally {
  if ($started) { & docker stop $name | Out-Null }
}
