# Para las pruebas: espera a que la persona lleve 60 s sin tocar nada (mira cada 30 s, hasta 15 min) y abre la app a
# pantalla completa en la segunda pantalla (el televisor), sin quitar el foco, para no tapar la de quien usa el equipo.
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Q {
  [StructLayout(LayoutKind.Sequential)] struct LII { public uint cbSize; public uint dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII p);
  public static double Quieto() { var l = new LII(); l.cbSize = 8; GetLastInputInfo(ref l); return ((uint)Environment.TickCount - l.dwTime) / 1000.0; }
}
'@
$log = "$env:TEMP\claude\e1\quieto.log"
$t0 = Get-Date
while ([Q]::Quieto() -lt 60) {
  "$(Get-Date -Format HH:mm:ss) sin tocar: $([int][Q]::Quieto()) s; se espera" | Add-Content $log
  if (((Get-Date) - $t0).TotalMinutes -ge 15) { "$(Get-Date -Format HH:mm:ss) 15 min sin 60 s quieto: no se abre" | Add-Content $log; exit }
  Start-Sleep 30
}
"$(Get-Date -Format HH:mm:ss) sin tocar: $([int][Q]::Quieto()) s; se abre" | Add-Content $log
& "$env:TEMP\claude\e1\lanzar-e1.ps1" -Argumentos "--pantalla-completa --en-pantalla DISPLAY6 --sin-foco"
