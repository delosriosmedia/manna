param([string]$Orden, [string]$Patron = '', [int]$Espera = 6)
# Manda una orden a la app (por ordenes.txt) y devuelve las marcas nuevas que coinciden con el patron, y si en ese
# rato la persona toco algo o la ventana cambio (entonces la medida no vale).
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$log = "$env:TEMP\claude\e1\app.log"
$antes = @(Get-Content $log).Count
Add-Content "$env:TEMP\claude\e1\ordenes.txt" $Orden
Start-Sleep -Seconds $Espera
$nuevas = @(Get-Content $log) | Select-Object -Skip $antes
$nuevas | Where-Object { $_ -match "^E1 " -and $_ -match $Patron }
$fuera = @($nuevas | Where-Object { $_ -match '^E1 (usuario|ventana_estado)' })
if ($fuera.Count) { "INTERRUPCION durante '$Orden': $($fuera -join ' | ')" }
