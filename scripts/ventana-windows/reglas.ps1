# Las reglas del cortafuegos que Windows creo para el manna-app.exe de esta prueba (nadie contesta el aviso: son de
# bloqueo). Solo las de su ruta exacta: las lista, las quita y comprueba que no quede ninguna. Necesita administrador (SSH).
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$exe = Join-Path $env:TEMP 'claude\manna-ventana-prueba\manna-app.exe'
$fw = New-Object -ComObject HNetCfg.FwPolicy2
$mias = @($fw.Rules | Where-Object { $_.ApplicationName -eq $exe })
"Reglas para $exe : $($mias.Count)"
foreach ($r in $mias) { "  {0} | accion {1} | perfiles {2} | protocolo {3} | puertos {4}" -f $r.Name, $r.Action, $r.Profiles, $r.Protocol, $r.LocalPorts }
# Se quitan una a una por su nombre, y solo si su ruta es la de esta prueba (otra regla con el mismo nombre no se toca).
foreach ($r in $mias) {
  $mismo = @($fw.Rules | Where-Object { $_.Name -eq $r.Name })
  if ($mismo.Count -eq @($mismo | Where-Object { $_.ApplicationName -eq $exe }).Count) { $fw.Rules.Remove($r.Name) }
  else { "  No se quita $($r.Name): otra regla con ese nombre es de otro programa." }
}
$quedan = @((New-Object -ComObject HNetCfg.FwPolicy2).Rules | Where-Object { $_.ApplicationName -eq $exe }).Count
"Quedan: $quedan"
