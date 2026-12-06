# Borra la carpeta de la prueba, solo con su ruta literal y despues de comprobarla (regla de ssh-pc-leidy).
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ruta = (Resolve-Path -LiteralPath (Join-Path $env:TEMP 'claude\manna-ventana-prueba')).Path
if (-not $ruta.EndsWith('\AppData\Local\Temp\claude\manna-ventana-prueba')) { "No se borra: la ruta no es la esperada ($ruta)"; exit 2 }
Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($ruta) } | Stop-Process -Force
"Se borra: $ruta"
Remove-Item -LiteralPath $ruta -Recurse -Force
"Queda: $(Test-Path -LiteralPath $ruta)"
