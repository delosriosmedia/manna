# Lanzador de "Manna rust de pruebas" en el PC de Leidy (lo abre el icono "Manna rust" con abrir-windows.vbs, sin ventana).
# Al abrirse baja la ultima version de pruebas si hay una nueva (y Manna rust no esta abierto) y la abre aparte de Manna
# web: puerto 8300, nombre manna-rust.local, sus propios datos y la misma carpeta Contenido de Manna web.
$ErrorActionPreference = 'Continue'
$base = Split-Path -Parent $MyInvocation.MyCommand.Path
$prog = Join-Path $base 'programa'
$datos = Join-Path $base 'datos'
$url = 'https://github.com/delosriosmedia/manna/releases/download/manna-rust-pruebas'
$contenido = if ($env:MANNA_RUST_CONTENIDO) { $env:MANNA_RUST_CONTENIDO } else { Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Manna\Contenido' }
New-Item -ItemType Directory -Force -Path $datos | Out-Null
$log = Join-Path $base 'manna-rust.log'
function Anotar($t) { Add-Content -LiteralPath $log -Value ("{0} {1}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $t) }
Anotar 'abrir'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$exe = Join-Path $prog 'manna-app.exe'
$abierto = @(Get-Process manna-app -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }).Count -gt 0
if (-not $abierto) {
  # GitHub da version.txt como datos binarios: Content llega en bytes y hay que pasarlo a texto.
  try { $c = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 8 -Uri "$url/version.txt").Content; if ($c -is [byte[]]) { $c = [Text.Encoding]::UTF8.GetString($c) }; $nueva = ($c -split "`n")[0].Trim() } catch { $nueva = '' }
  $actual = if (Test-Path -LiteralPath (Join-Path $prog 'version.txt')) { (Get-Content -LiteralPath (Join-Path $prog 'version.txt') -TotalCount 1).Trim() } else { '' }
  if ($nueva -and $nueva -ne $actual) {
    Anotar "version nueva: $nueva"
    $tmp = Join-Path $base 'bajando'
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
      Invoke-WebRequest -UseBasicParsing -TimeoutSec 600 -Uri "$url/manna-rust-windows.zip" -OutFile (Join-Path $tmp 'm.zip')
      Expand-Archive -LiteralPath (Join-Path $tmp 'm.zip') -DestinationPath (Join-Path $tmp 'x') -Force
      if (-not (Test-Path -LiteralPath (Join-Path $tmp 'x\manna-app.exe'))) { throw 'el paquete no trae manna-app.exe' }
      Set-Content -LiteralPath (Join-Path $tmp 'x\version.txt') -Value $nueva
      $anterior = Join-Path $base 'programa.anterior'
      if (Test-Path -LiteralPath $anterior) { Remove-Item -LiteralPath $anterior -Recurse -Force }
      if (Test-Path -LiteralPath $prog) { Move-Item -LiteralPath $prog -Destination $anterior }
      Move-Item -LiteralPath (Join-Path $tmp 'x') -Destination $prog
    } catch {
      Anotar "no se pudo bajar la version nueva: $($_.Exception.Message)"
    }
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
  }
}

if (-not (Test-Path -LiteralPath $exe)) {
  Add-Type -AssemblyName PresentationFramework
  [System.Windows.MessageBox]::Show('No se pudo bajar Manna rust. Revisa la conexion a internet y vuelve a abrirlo.', 'Manna rust') | Out-Null
  exit 1
}
# La primera vez, que use la carpeta Contenido de Manna web (biblias, himnario y medios).
$ajustes = Join-Path $datos 'ajustes.json'
if (-not (Test-Path -LiteralPath $ajustes)) { [IO.File]::WriteAllText($ajustes, (@{ contenido = $contenido } | ConvertTo-Json -Compress)) }
Anotar ("version " + (Get-Content -LiteralPath (Join-Path $prog 'version.txt') -TotalCount 1))
$env:PORT = '8300'; $env:MANNA_NAME = 'manna-rust'; $env:MANNA_DATA = $datos; $env:MANNA_WEB = Join-Path $prog 'web'
Start-Process -FilePath $exe -WorkingDirectory $prog
