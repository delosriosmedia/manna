# La prueba de la ventana principal (probar-ventana.mjs) contra manna.exe en este Windows, con un Chrome sin ventana.
# Escucha solo en 127.0.0.1 (MANNA_HOST): asi no sale el aviso del cortafuegos. No abre nada en la pantalla.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$base = Join-Path $env:TEMP 'claude\manna-ventana-prueba'
$env:MANNA_CONTRATO = Join-Path $base 'manna.exe'
$env:MANNA_HOST = '127.0.0.1'
$env:CAPTURAS_TAMANOS = '1366x768' # un tamano: en este equipo, las seis tandas pasarian de su tiempo maximo
Set-Location -LiteralPath $base
node scripts\probar-ventana.mjs capturas 2>&1
"salida: $LASTEXITCODE"
