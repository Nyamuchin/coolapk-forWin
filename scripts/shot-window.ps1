param(
  [Parameter(Mandatory = $true)][string]$Out,
  [int]$Width = 0,
  [int]$Height = 0,
  [int]$X = -1,
  [int]$Y = -1
)
# 截当前酷安窗口。给 Width/Height 时先改窗口尺寸，方便按断点取图。
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class ShotNative {
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
  public struct RECT { public int L, T, R, B; }
}
"@
$proc = Get-Process -Name coolapk_desktop -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { throw "酷安进程未运行" }
$hwnd = $proc.MainWindowHandle
# 截图前必须先把这个窗口提到前台：CopyFromScreen 抓的是屏幕像素，
# 只要有别的窗口压在酷安上面，抓到的就是那个窗口的内容。
[ShotNative]::ShowWindow($hwnd, 9) | Out-Null
[ShotNative]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 600
if ($Width -gt 0 -and $Height -gt 0) {
  $left = if ($X -ge 0) { $X } else { 100 }
  $top = if ($Y -ge 0) { $Y } else { 60 }
  [ShotNative]::SetWindowPos($hwnd, [IntPtr]::Zero, $left, $top, $Width, $Height, 0x0004) | Out-Null
  Start-Sleep -Milliseconds 1200
}
$rect = New-Object ShotNative+RECT
[ShotNative]::DwmGetWindowAttribute($hwnd, 9, [ref]$rect, 16) | Out-Null
$w = $rect.R - $rect.L
$h = $rect.B - $rect.T
$bmp = New-Object System.Drawing.Bitmap $w, $h
$graphics = [System.Drawing.Graphics]::FromImage($bmp)
$graphics.CopyFromScreen($rect.L, $rect.T, 0, 0, $bmp.Size)
$bmp.Save($Out)
$graphics.Dispose()
$bmp.Dispose()
"$Out ${w}x${h} at $($rect.L),$($rect.T)"
