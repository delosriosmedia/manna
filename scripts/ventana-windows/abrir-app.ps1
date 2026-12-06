# Abre manna-app.exe en la sesion de quien usa el equipo (con en-sesion.ps1), la lleva a la SEGUNDA pantalla a 1366x768,
# recorre Control, Navegador (dos pestanas reales) y Ajustes con el teclado y la API, saca capturas solo de esa pantalla,
# la cierra con system.shutdown y lista (sin borrar) las reglas del cortafuegos que Windows haya creado para su ruta.
# Datos aparte (app-datos), otro nombre en la red y el puerto 8461: no toca el Manna instalado.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
$base = Join-Path $env:TEMP 'claude\manna-ventana-prueba'
$log = Join-Path $base 'abrir-app.log'
function Log($t) { Add-Content -LiteralPath $log -Value ("{0:HH:mm:ss} {1}" -f (Get-Date), $t) }
Set-Content -LiteralPath $log -Value 'inicio'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr]-4) # cada pantalla con su escala: si no, la captura sale recortada
$s = [System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
if (-not $s) { Log 'Sin segunda pantalla: no se abre nada en la principal.'; exit 3 }
$b = $s.Bounds
function Captura($nombre) {
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $base "$nombre.png")); $g.Dispose(); $bmp.Dispose(); Log "captura $nombre"
}
$datos = Join-Path $base 'app-datos'
foreach ($d in 'datos', 'medios') { New-Item -ItemType Directory -Force -Path (Join-Path $datos $d) | Out-Null }
$clave = 'clavedeprueba0123456789abcdef'
$env:MANNA_NAME = 'manna-ventana-prueba'; $env:PORT = '8461'; $env:MANNA_SIN_VENTANA = '1'; $env:MANNA_CLAVE_ARRANQUE = $clave
$env:MANNA_DATA = Join-Path $datos 'datos'; $env:MANNA_MEDIOS = Join-Path $datos 'medios'; $env:MANNA_WEB = Join-Path $base 'web'
$env:MANNA_BIBLIAS = Join-Path $base 'Contenido\Biblias'; $env:MANNA_HIMNARIO = Join-Path $base 'himnario'
$env:MANNA_LETRAS_URL = 'http://127.0.0.1:9'
$p = Start-Process -FilePath (Join-Path $base 'manna-app.exe') -ArgumentList '--en-ventana' -WorkingDirectory $base -PassThru
for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 500; $p.Refresh() }
if ($p.MainWindowHandle -eq 0) { Log 'La ventana no aparecio.'; Stop-Process -Id $p.Id -Force; exit 4 }
[void][W]::SetWindowPos($p.MainWindowHandle, [IntPtr]::Zero, $b.X + 40, $b.Y + 40, 1366, 768, 0x40)
[void][W]::SetForegroundWindow($p.MainWindowHandle)
Start-Sleep 8
Captura 'app-1-control'
# Contenido por la API, como lo haria el equipo principal (la cookie de la clave del arranque, para el navegador)
$u = 'http://127.0.0.1:8461'
Invoke-WebRequest -UseBasicParsing -Uri "$u/api/session" -Method Post -ContentType 'application/json' -Body '{"role":"control"}' -SessionVariable ws | Out-Null
$ws.Cookies.Add((New-Object System.Net.Cookie('manna-arranque', $clave, '/', '127.0.0.1')))
function Orden($tipo, $datos) { Invoke-RestMethod -Uri "$u/api/action" -Method Post -ContentType 'application/json' -WebSession $ws -Body (@{ type = $tipo; payload = $datos } | ConvertTo-Json -Depth 6 -Compress) }
Orden 'projection.show' @{ kind = 'song'; data = @{ number = 2; track = 'vocal' } } | Out-Null
Start-Sleep 3
Captura 'app-2-himno'
[void][W]::SetForegroundWindow($p.MainWindowHandle)
[System.Windows.Forms.SendKeys]::SendWait('^3')
Start-Sleep 2
Orden 'navegador.abrir' @{ url = 'https://example.org' } | Out-Null
Orden 'navegador.abrir' @{ url = 'https://www.wikipedia.org' } | Out-Null
Start-Sleep 8
Captura 'app-3-navegador'
[System.Windows.Forms.SendKeys]::SendWait('^1')
Start-Sleep 2
Captura 'app-4-control-sin-vistas'
Orden 'system.shutdown' @{} | Out-Null
Start-Sleep 6
if (-not $p.HasExited) { Log 'No se cerro sola: se cierra.'; Stop-Process -Id $p.Id -Force }
# Las reglas que Windows creo para esta ruta (si nadie contesto el aviso, son de bloqueo). Solo se listan.
$exe = Join-Path $base 'manna-app.exe'
(New-Object -ComObject HNetCfg.FwPolicy2).Rules | Where-Object { $_.ApplicationName -eq $exe } |
  ForEach-Object { Log ("regla: {0} | accion {1} | perfiles {2} | protocolo {3}" -f $_.Name, $_.Action, $_.Profiles, $_.Protocol) }
Log 'fin'
