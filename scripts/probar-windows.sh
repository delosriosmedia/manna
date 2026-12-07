#!/usr/bin/env bash
# Pruebas de Manna rust en Windows de verdad: el PC de Leidy (alias ssh `windows`), sin tocar su pantalla ni sus cosas.
# Desde la raíz: scripts/probar-windows.sh
#   1. compila aquí con cargo-xwin el servidor (debug) y los binarios de prueba de Rust (servidor, biblia, borde, datos);
#   2. empaqueta solo lo necesario y lo copia a %TEMP%\claude\manna-pruebas-<sha7> del PC;
#   3. allá corre cada binario de prueba y el contrato contra manna.exe, con tope de tiempo (el PC va en la sesión 0: sin ventanas);
#   4. trae los registros a data/probar-windows/<sha7>/ y muestra el resumen;
#   5. cierra lo que lanzó y borra SOLO esa carpeta (Remove-Item -LiteralPath, ruta comprobada).
# Sale con 1 si algo falló. MANNA_PRUEBA_TEMP_PC=<carpeta del PC que no cuelgue de AppData> (opcional): las pruebas del Explorador
# la piden porque %TEMP% cuelga de AppData, que está oculta; las reglas del PC solo dejan %TEMP%\claude, así que sin ella esas fallan.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export PATH="/opt/homebrew/opt/llvm/bin:$HOME/.cargo/bin:$PATH" XWIN_ACCEPT_LICENSE=1 XWIN_CACHE_DIR="$HOME/Library/Caches/cargo-xwin"
export COPYFILE_DISABLE=1
RAIZ=$PWD OBJ=x86_64-pc-windows-msvc SHA=$(git rev-parse --short=7 HEAD)
LOG=$RAIZ/data/probar-windows/$SHA STAGE=$LOG/paquete
rm -rf "$LOG"; mkdir -p "$STAGE/bin"
INICIO=$SECONDS
tope() { perl -e 'alarm shift; exec @ARGV' "$@"; }
marca() { echo "-- $1: $((SECONDS - INICIO)) s"; }

TEMP_PC=$(ssh -o ConnectTimeout=5 -o BatchMode=yes windows '$env:TEMP' | tr -d '\r')
case $TEMP_PC in C:\\Users\\*\\AppData\\Local\\Temp) ;; *) echo "TEMP inesperado en el PC: $TEMP_PC"; exit 1;; esac
BASE_PC="$TEMP_PC\\claude\\manna-pruebas-$SHA"
# La carpeta del PC, vista por scp (relativa a la carpeta personal).
SCP_PC="windows:AppData/Local/Temp/claude/manna-pruebas-$SHA"
limpiar() {
  tope 120 ssh windows "powershell -NoProfile -ExecutionPolicy Bypass -File $TEMP_PC\\claude\\manna-pruebas-$SHA\\pc.ps1 -Accion limpiar -Base $BASE_PC" 2>&1 | tr -d '\r' || true
}

echo "== 1. Compilar para Windows ($SHA)"
cd rust
tope 1500 cargo xwin build --target $OBJ -p manna-servidor --target-dir target-xwin -j 6 >"$LOG/compilar.log" 2>&1 || { tail -20 "$LOG/compilar.log"; exit 1; }
tope 1500 cargo xwin test --no-run --target $OBJ -p manna-servidor -p manna-biblia -p manna-borde -p manna-datos --target-dir target-xwin -j 6 \
  --message-format=json 2>>"$LOG/compilar.log" >"$LOG/pruebas.json" || { tail -20 "$LOG/compilar.log"; exit 1; }
cd ..
cp "rust/target-xwin/$OBJ/debug/manna.exe" "$STAGE/bin/"
node -e 'for (const l of require("fs").readFileSync(process.argv[1], "utf8").split("\n")) { try { const m = JSON.parse(l); if (m.reason === "compiler-artifact" && m.profile?.test && m.executable) console.log(m.executable); } catch {} }' "$LOG/pruebas.json" >"$LOG/ejecutables.txt"
[ -s "$LOG/ejecutables.txt" ] || { echo "No salió ningún binario de prueba."; exit 1; }
while read -r e; do cp "$e" "$STAGE/bin/"; basename "$e"; done <"$LOG/ejecutables.txt" >"$STAGE/bin/pruebas.txt"
marca "compilado"

echo "== 2. Empaquetar y copiar al PC"
# pc.ps1: solo ASCII (PowerShell 5.1 lee como ANSI los .ps1 sin BOM).
cat >"$STAGE/pc.ps1" <<'PS1'
param([string]$Accion, [string]$Base, [int]$TopeRust = 600, [int]$TopeContrato = 1500, [string]$PruebaTemp = '')
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ErrorActionPreference = 'Continue'
$raiz = (Resolve-Path -LiteralPath (Join-Path $env:TEMP 'claude')).Path
$ruta = (Resolve-Path -LiteralPath $Base).Path
if (-not $ruta.StartsWith($raiz + '\manna-pruebas-')) { throw "Ruta fuera de %TEMP%\claude\manna-pruebas-*: $ruta" }

function Cerrar-Lo-Lanzado {
  # Procesos cuyo programa o linea de comandos cuelgan de la carpeta (manna.exe, node, Chrome sin ventana con su perfil aqui).
  # Se salvan este script y sus ancestros: la sesion ssh que lo lanza lleva la misma ruta en su linea de comandos.
  $todos = Get-CimInstance Win32_Process
  $propios = @{}; $id = $PID
  while ($id -and -not $propios.ContainsKey([int]$id)) { $propios[[int]$id] = 1; $id = ($todos | Where-Object { $_.ProcessId -eq $id } | Select-Object -First 1).ParentProcessId }
  $todos | Where-Object { -not $propios.ContainsKey([int]$_.ProcessId) -and (($_.CommandLine -and $_.CommandLine.Contains($ruta)) -or ($_.ExecutablePath -and $_.ExecutablePath.StartsWith($ruta))) } | ForEach-Object { & taskkill.exe /PID $_.ProcessId /T /F 2>&1 | Out-Null }
}

if ($Accion -eq 'limpiar') {
  Cerrar-Lo-Lanzado
  Start-Sleep -Seconds 2
  Set-Location -LiteralPath $raiz
  Remove-Item -LiteralPath $ruta -Recurse -Force
  if (Test-Path -LiteralPath $ruta) { "NO SE PUDO BORRAR $ruta" } else { "borrado $ruta" }
  return
}

Set-Location -LiteralPath $ruta
$logs = Join-Path $ruta 'logs'; $tmp = Join-Path $ruta 'tmp'
New-Item -ItemType Directory -Force -Path $logs, $tmp | Out-Null
$env:TEMP = $tmp; $env:TMP = $tmp   # los temporales de las pruebas quedan dentro de esta carpeta
$env:MANNA_LETRAS_URL = ''
if ($PruebaTemp) { $env:MANNA_PRUEBA_TEMP = $PruebaTemp }
$node = (Get-Command node).Source

function Correr($nombre, $exe, $argumentos, $tope) {
  $t0 = Get-Date
  $p = Start-Process -FilePath $exe -ArgumentList $argumentos -WorkingDirectory $ruta -NoNewWindow -PassThru -RedirectStandardOutput (Join-Path $logs "$nombre.out.txt") -RedirectStandardError (Join-Path $logs "$nombre.err.txt")
  $null = $p.Handle
  if ($p.WaitForExit($tope * 1000)) { $cod = "$($p.ExitCode)" } else { & taskkill.exe /PID $p.Id /T /F 2>&1 | Out-Null; $cod = 'TOPE' }
  Cerrar-Lo-Lanzado
  $seg = [int]((Get-Date) - $t0).TotalSeconds
  $out = Get-Content -LiteralPath (Join-Path $logs "$nombre.out.txt") -ErrorAction SilentlyContinue
  $res = ($out | Where-Object { $_ -match '^test result|^# (tests|pass|fail)' }) -join ' | '
  "PASO $nombre codigo=$cod ${seg}s $res"
  if ($cod -ne '0') { $out | Where-Object { $_ -match '^not ok|FAILED|panicked|^failures:|^    [a-z_0-9:]+$' } | Select-Object -First 30 | ForEach-Object { "   $_" } }
}

# Compilados desde el Mac, estos binarios llevan fija la ruta del Mac (env!("CARGO_MANIFEST_DIR"), CARGO_BIN_EXE_*): en el PC no
# existe y fallan por eso, no por Windows. Se omiten y se dicen; los corre el trabajo `rust` de GitHub (Windows, a pedido).
$omitir = 'citas-', 'robustez-', 'biblia-', 'ventana-', 'candado-'
foreach ($n in (Get-Content -LiteralPath (Join-Path $ruta 'bin\pruebas.txt'))) {
  if ($omitir | Where-Object { $n.StartsWith($_) }) { "OMITIDO $n (ruta del Mac fija al compilar)"; continue }
  $extra = if ($n.StartsWith('borde-')) { '--skip usa_el_certificado_de_manna_web_sin_tocarlo' } else { '--color=never' }
  Correr ('rust-' + [IO.Path]::GetFileNameWithoutExtension($n)) (Join-Path $ruta "bin\$n") $extra $TopeRust
}
$env:MANNA_CONTRATO = Join-Path $ruta 'bin\manna.exe'
Correr 'contrato' $node '--test --test-concurrency=1 --test-force-exit --test-reporter=tap test/contrato/*.test.js' $TopeContrato
PS1
tar -cf "$LOG/p.tar" -C "$STAGE" bin pc.ps1 -C "$RAIZ" web server scripts test/contrato package.json "Contenido/Biblias/Reina Valera 1909.xmm"
ssh windows "New-Item -ItemType Directory -Force -Path '$BASE_PC' | Out-Null"
trap limpiar EXIT   # a partir de aquí hay algo en el PC
scp -q "$LOG/p.tar" "$SCP_PC/p.tar"
ssh windows "tar -xf '$BASE_PC\\p.tar' -C '$BASE_PC'; Remove-Item -LiteralPath '$BASE_PC\\p.tar'" 2>&1 | tr -d '\r'
marca "copiado ($(du -h "$LOG/p.tar" | cut -f1))"

echo "== 3. Probar en el PC"
set +e
# Un argumento vacio se pierde en PowerShell 5.1: -PruebaTemp solo si hay valor.
EXTRA=${MANNA_PRUEBA_TEMP_PC:+-PruebaTemp \'$MANNA_PRUEBA_TEMP_PC\'}
tope 3600 ssh windows "powershell -NoProfile -ExecutionPolicy Bypass -File $BASE_PC\\pc.ps1 -Accion correr -Base $BASE_PC $EXTRA" 2>&1 | tr -d '\r' | tee "$LOG/resumen.txt"
set -e
marca "probado"
scp -q -r "$SCP_PC/logs" "$LOG/" 2>/dev/null || echo "(no se pudieron traer los registros)"

echo "== Resumen ($SHA)"
grep '^PASO\|^OMITIDO' "$LOG/resumen.txt" || { echo "No hay resumen: la corrida no terminó."; exit 1; }
if grep -q '^PASO.*codigo=[^0]' "$LOG/resumen.txt"; then echo "FALLÓ algo en Windows (registros en $LOG/logs)."; exit 1; fi
echo "Todo pasó en Windows. Tiempo total: $((SECONDS - INICIO)) s"
