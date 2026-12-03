param([string]$Tipo, [string]$Datos = '{}')
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$B = 'http://127.0.0.1:8123'
Invoke-RestMethod -Method Post -Uri "$B/api/session" -ContentType 'application/json' -Body '{"role":"control"}' -SessionVariable s | Out-Null
if ($Tipo -eq 'estado') { $e = Invoke-RestMethod -Uri "$B/api/state" -WebSession $s; $i = $e.projection.item; "al aire: $($i.kind) $($i.title) $($i.reference) modo=$($e.projection.mode) suena=$($e.conexiones.sonido)"; exit }
$cuerpo = '{"type":"' + $Tipo + '","payload":' + $Datos + '}'
(Invoke-RestMethod -Method Post -Uri "$B/api/action" -ContentType 'application/json' -Body $cuerpo -WebSession $s | ConvertTo-Json -Depth 3 -Compress).Substring(0, 120)
