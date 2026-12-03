# Navegador, medida de las vistas y sonda: antes de cada intento espera 20 s sin entradas de la persona (hasta 3 min);
# hasta 3 intentos si la tocan durante la medida. Luego cierra la app.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$e = "$env:TEMP\claude\e1"
$entradas = { @(Get-Content $e\app.log | Where-Object { $_ -match '^E1 (usuario|ventana_estado)' }).Count }
powershell -NoProfile -ExecutionPolicy Bypass -File $e\orden.ps1 -Orden "clic b-navegador" -Patron "modo" -Espera 2
for ($i = 1; $i -le 3; $i++) {
  $t0 = Get-Date; $c = & $entradas; $quieto = Get-Date
  while (((Get-Date) - $quieto).TotalSeconds -lt 20 -and ((Get-Date) - $t0).TotalMinutes -lt 3) { Start-Sleep 2; $c2 = & $entradas; if ($c2 -ne $c) { $c = $c2; $quieto = Get-Date } }
  $n = @(Get-Content $e\app.log).Count
  powershell -NoProfile -ExecutionPolicy Bypass -File $e\orden.ps1 -Orden medir -Patron "limites|vista " -Espera 2
  powershell -NoProfile -ExecutionPolicy Bypass -File $e\en-sesion-b.ps1 -Script $e\sonda.ps1 -Arguments "-Enlace target=_blank" -Minutes 2 | Out-Null
  Start-Sleep 1
  Get-Content $e\sonda.log | Select-Object -Skip 3
  $nuevas = @(Get-Content $e\app.log) | Select-Object -Skip $n
  $nuevas | Where-Object { $_ -match '^E1 (emergente|pestana_nueva)' }
  $fuera = @($nuevas | Where-Object { $_ -match '^E1 (usuario|ventana_estado)' })
  if (-not $fuera.Count) { "VALIDA en el intento $i"; break }
  "INTERRUMPIDA en el intento $i ($($fuera.Count) avisos)"
}
Add-Content $e\ordenes.txt "cerrar"; Start-Sleep 9
powershell -NoProfile -ExecutionPolicy Bypass -File $e\nodos.ps1
