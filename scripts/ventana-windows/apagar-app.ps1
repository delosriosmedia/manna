# Apaga la manna-app.exe de la prueba (puerto 8461) si quedo abierta, cerrando antes las sesiones de su navegador
# (system.shutdown { sesiones: cerrar }). Por SSH: powershell -File %TEMP%\claude\manna-ventana-prueba\apagar-app.ps1
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$u = 'http://127.0.0.1:8461'
Invoke-WebRequest -UseBasicParsing -Uri "$u/api/session" -Method Post -ContentType 'application/json' -Body '{"role":"control"}' -SessionVariable ws | Out-Null
$ws.Cookies.Add((New-Object System.Net.Cookie('manna-arranque', 'clavedeprueba0123456789abcdef', '/', '127.0.0.1')))
$nav = (Invoke-RestMethod -Uri "$u/api/state" -WebSession $ws).navegador
"antes: sesiones $($nav.sesiones), pestanas $($nav.pestanas.Count)"
$r = Invoke-RestMethod -Uri "$u/api/action" -Method Post -ContentType 'application/json' -WebSession $ws -Body '{"type":"system.shutdown","payload":{"sesiones":"cerrar"}}' -TimeoutSec 90
"apagar: ok"
Start-Sleep 8
"queda: " + @(Get-Process | Where-Object { $_.Path -like '*manna-ventana-prueba*' }).Count
