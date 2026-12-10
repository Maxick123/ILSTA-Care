param([Parameter(Mandatory=$true)][string]$DatabaseUrl)
$ErrorActionPreference = 'Stop'
if (-not (Get-Command psql -ErrorAction SilentlyContinue)) { throw 'PostgreSQL psql is required for the isolated migration test.' }
$files = @('0001_infrastructure.sql', '0002_feedback_review.sql', '0001_infrastructure.sql', '0002_feedback_review.sql', 'test_migrations.sql')
foreach ($file in $files) {
  $path = Join-Path $PSScriptRoot "../server/postgres/$file"
  & psql -X -v ON_ERROR_STOP=1 --dbname=$DatabaseUrl --file=$path
  if ($LASTEXITCODE -ne 0) { throw "Migration test failed at $file (exit $LASTEXITCODE)." }
}
Write-Output 'PostgreSQL migration test passed on the supplied isolated database.'
