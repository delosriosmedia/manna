param([string]$Argumentos = "--pantalla-completa", [string]$Exe = "manna-e1.exe")
$d = "$env:TEMP\claude\e1"
$env:MANNA_WEB = "$d\web-e1"
if (-not $env:MANNA_E1_NODE) { $env:MANNA_E1_NODE = "C:\Program Files\nodejs\node.exe" }
$env:MANNA_HIMNARIO = "D:\Users\LeidyF\Documents\Manna\Contenido\Himnario"
# Otro nombre en la red que la app del Mac: con el mismo, la de Windows se bloquea.
$env:MANNA_NAME = "manna-e1-win"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class U {
  [StructLayout(LayoutKind.Sequential)] struct LII { public uint cbSize; public uint dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII p);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  // Cuando la persona toco el teclado o el raton por ultima vez (tick de Windows).
  public static uint Ultima() { var l = new LII(); l.cbSize = 8; GetLastInputInfo(ref l); return l.dwTime; }
}
'@
# Las ordenes llegan por un archivo que la app lee como su entrada: un programa pequeno las va pasando.
"" | Out-File "$d\ordenes.txt" -Encoding ascii
$psi = New-Object Diagnostics.ProcessStartInfo "$d\$Exe", $Argumentos
$psi.UseShellExecute = $false; $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
$p = [Diagnostics.Process]::Start($psi)
$global:out = [IO.File]::CreateText("$d\app.log"); $global:out.AutoFlush = $true
Register-ObjectEvent $p OutputDataReceived -Action { if ($EventArgs.Data) { $global:out.WriteLine($EventArgs.Data) } } | Out-Null
Register-ObjectEvent $p ErrorDataReceived -Action { if ($EventArgs.Data) { $global:out.WriteLine($EventArgs.Data) } } | Out-Null
$p.BeginOutputReadLine(); $p.BeginErrorReadLine()
$visto = 0; $ultima = [U]::Ultima(); $estado = ''
while (-not $p.HasExited) {
  $lineas = @(Get-Content "$d\ordenes.txt")
  for ($i = $visto; $i -lt $lineas.Count; $i++) { if ($lineas[$i]) { $p.StandardInput.WriteLine($lineas[$i]) } }
  $visto = $lineas.Count
  # Lo que pasa fuera de la app mientras se mide: la persona toco algo, o la ventana dejo de estar delante.
  $t = [U]::Ultima(); if ($t -ne $ultima) { $global:out.WriteLine("E1 usuario ms=0 entrada"); $ultima = $t }
  $p.Refresh(); $h = $p.MainWindowHandle
  $e = "delante=$([U]::GetForegroundWindow() -eq $h) minimizada=$([U]::IsIconic($h))"
  if ($h -ne [IntPtr]::Zero -and $e -ne $estado) { $global:out.WriteLine("E1 ventana_estado ms=0 $e"); $estado = $e }
  Start-Sleep -Milliseconds 500
}
$global:out.WriteLine("app cerrada, codigo " + $p.ExitCode); $global:out.Close()
