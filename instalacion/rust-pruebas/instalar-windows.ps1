# Instala "Manna rust" (de pruebas) en el PC de Leidy: la carpeta con el lanzador, el icono en el escritorio y en el menu
# Inicio, y la regla del cortafuegos que deja entrar en redes privadas (decision del dueno, 2026-12-06).
# Uso: copiar esta carpeta al equipo y correr este .ps1 como administrador (la regla del cortafuegos lo pide).
$ErrorActionPreference = 'Stop'
$aqui = Split-Path -Parent $MyInvocation.MyCommand.Path
$destino = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Manna rust'
New-Item -ItemType Directory -Force -Path $destino | Out-Null
foreach ($f in 'abrir-windows.ps1', 'abrir-windows.vbs', 'manna.ico') { Copy-Item -LiteralPath (Join-Path $aqui $f) -Destination $destino -Force }

$shell = New-Object -ComObject WScript.Shell
$inicio = Join-Path ([Environment]::GetFolderPath('Programs')) 'Manna rust.lnk'
$escritorio = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Manna rust.lnk'
foreach ($lnk in $inicio, $escritorio) {
  $a = $shell.CreateShortcut($lnk)
  $a.TargetPath = Join-Path $env:WINDIR 'System32\wscript.exe'
  $a.Arguments = '"' + (Join-Path $destino 'abrir-windows.vbs') + '"'
  $a.WorkingDirectory = $destino
  $a.IconLocation = (Join-Path $destino 'manna.ico') + ',0'
  $a.Description = 'Manna rust de pruebas'
  $a.Save()
}

$exe = Join-Path $destino 'programa\manna-app.exe'
foreach ($p in 'TCP', 'UDP') {
  $nombre = "Manna rust ($p)"
  Get-NetFirewallRule -DisplayName $nombre -ErrorAction SilentlyContinue | Remove-NetFirewallRule
  New-NetFirewallRule -DisplayName $nombre -Direction Inbound -Action Allow -Program $exe -Protocol $p -Profile Private | Out-Null
}
"Instalado en $destino"
