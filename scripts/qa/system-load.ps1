param([int]$Seconds = 3700, [string]$Out = 'C:/Users/Maximus/ilsta-qa-006/reports/local/qa/perf-hour/system-load.csv')
$rows = @()
$start = Get-Date
while (((Get-Date) - $start).TotalSeconds -lt $Seconds) {
  $os = Get-CimInstance Win32_OperatingSystem
  $cpu = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
  $rows += [pscustomobject]@{
    Time = (Get-Date).ToString('HH:mm:ss')
    FreeMiB = [math]::Round($os.FreePhysicalMemory/1024,0)
    CpuPercent = $cpu
    ProcessCount = (Get-Process | Measure-Object).Count
    AppAlive = (Get-Process -Id 3148 -ErrorAction SilentlyContinue | Measure-Object).Count
  }
  $rows | Export-Csv -LiteralPath $Out -NoTypeInformation -Encoding utf8
  Start-Sleep -Seconds 30
}
