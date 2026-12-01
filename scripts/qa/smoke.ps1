param([string]$ExePath)
Add-Type @"
using System;using System.Runtime.InteropServices;
public class Win32Rect { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
public struct RECT { public int Left, Top, Right, Bottom; } }
"@
$p = Start-Process -FilePath $ExePath -PassThru
Start-Sleep -Seconds 30
$p.Refresh()
$rect = New-Object Win32Rect+RECT
$ok = [Win32Rect]::GetWindowRect($p.MainWindowHandle, [ref]$rect)
$kids = Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $p.Id -and $_.Name -eq 'msedgewebview2.exe' }
"{0} | pid={1} | title='{2}' | window={3}x{4} (ok={5}) | webview2 children={6} | privateMiB={7}" -f (Split-Path $ExePath -Leaf), $p.Id, $p.MainWindowTitle, ($rect.Right-$rect.Left), ($rect.Bottom-$rect.Top), $ok, ($kids | Measure-Object).Count, [math]::Round($p.PrivateMemorySize64/1MB,1)
[void]$p.CloseMainWindow(); $p.WaitForExit(15000) | Out-Null
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.CommandLine -match 'care\.ilsta\.desktop' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
