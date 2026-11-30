param([int]$Seconds = 420, [string]$Out = 'C:/Users/Maximus/ilsta-qa-006/reports/local/qa/watch/input-idle.csv')
Add-Type @"
using System;using System.Runtime.InteropServices;
public class IdleInfo { [StructLayout(LayoutKind.Sequential)] public struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
[DllImport("user32.dll")] public static extern bool GetLastInputInfo(ref LASTINPUTINFO plii);
[DllImport("kernel32.dll")] public static extern uint GetTickCount();
public static uint IdleMs() { LASTINPUTINFO info = new LASTINPUTINFO(); info.cbSize = (uint)Marshal.SizeOf(info); if (!GetLastInputInfo(ref info)) return 0; return GetTickCount() - info.dwTime; } }
"@
$start = Get-Date
$rows = @()
while (((Get-Date) - $start).TotalSeconds -lt $Seconds) {
  $rows += [pscustomobject]@{ Time = (Get-Date).ToString('HH:mm:ss'); IdleSeconds = [math]::Round([IdleInfo]::IdleMs()/1000,1); AppRunning = (Get-Process ilsta-care -ErrorAction SilentlyContinue | Measure-Object).Count }
  $rows | Export-Csv -LiteralPath $Out -NoTypeInformation -Encoding utf8
  Start-Sleep -Seconds 10
}
