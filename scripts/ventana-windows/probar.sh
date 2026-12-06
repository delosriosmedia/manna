#!/bin/zsh
# La ventana principal nueva (/ventana) en un Windows de pruebas por SSH (el PC de Leidy: CLAUDE.local.md y la skill
# ssh-pc-leidy). Todo va a %TEMP%\claude\manna-ventana-prueba, con datos aparte, otro nombre en la red y otro puerto:
# el Manna instalado no se toca. Antes de usar el equipo, se pide turno (otra sesión lo usa).
#
#   probar.sh compilar   cargo-xwin: manna.exe y manna-app.exe para Windows (~1 min tras un cambio)
#   probar.sh copiar     arma el paquete (los .exe, web/, la prueba, la RV1909 y un himnario de mentira) y lo copia
#   probar.sh prueba     probar-ventana.mjs allá, contra manna.exe en 127.0.0.1 y un Chrome sin ventana; trae las capturas
#   probar.sh app        manna-app.exe en la sesión de quien usa el equipo, en su SEGUNDA pantalla (pide permiso antes:
#                        sale el aviso del cortafuegos, porque la app anuncia manna.local); trae capturas y el registro
#   probar.sh limpiar    borra la carpeta con su ruta literal, comprobada antes
# MANNA_SSH cambia el alias (por defecto, «windows»).
set -euo pipefail
ALIAS=${MANNA_SSH:-windows}
ROOT=${0:A:h:h:h}
OUT=$ROOT/rust/target/x86_64-pc-windows-msvc/debug
REMOTO='AppData/Local/Temp/claude/manna-ventana-prueba'
PS() { ssh -o BatchMode=yes "$ALIAS" "powershell -NoProfile -ExecutionPolicy Bypass -File \$env:TEMP\\claude\\manna-ventana-prueba\\$1" | tr -d '\r'; }

case ${1:-} in
  compilar)
    cd "$ROOT/rust"
    export PATH="/opt/homebrew/opt/llvm/bin:$HOME/.cargo/bin:$PATH" XWIN_ACCEPT_LICENSE=1 XWIN_CACHE_DIR="$HOME/Library/Caches/cargo-xwin"
    cargo xwin build --target x86_64-pc-windows-msvc -p manna-servidor -p manna-app -j 6 2>&1 | grep -v LNK4099 | tail -3
    ls -la "$OUT"/manna.exe "$OUT"/manna-app.exe ;;
  copiar)
    # Una carpeta nueva cada vez (sin borrar nada en el Mac): la limpia el sistema con las demás temporales.
    PAQ=$(mktemp -d "${TMPDIR%/}/manna-ventana-windows.XXXXXX")
    mkdir -p "$PAQ/Contenido/Biblias" "$PAQ/scripts" "$PAQ/test"
    cp "$OUT/manna.exe" "$OUT/manna-app.exe" "$ROOT/package.json" "$ROOT/scripts/ventana-windows/"*.ps1 "$PAQ/"
    cp "$ROOT/Contenido/Biblias/Reina Valera 1909.xmm" "$PAQ/Contenido/Biblias/"
    rsync -a "$ROOT/web" "$PAQ/" && rsync -a "$ROOT/scripts/lib" "$ROOT/scripts/probar-ventana.mjs" "$PAQ/scripts/" && rsync -a "$ROOT/test/contrato" "$PAQ/test/"
    node -e "import('$ROOT/scripts/lib/himnario-falso.mjs').then(({ seedHymnal }) => seedHymnal('$PAQ/himnario', { count: 12, seconds: 6 }))"
    (cd "$PAQ" && COPYFILE_DISABLE=1 tar -czf "$PAQ.tgz" .)
    ssh -o BatchMode=yes "$ALIAS" "New-Item -ItemType Directory -Force -Path \$env:TEMP\\claude\\manna-ventana-prueba | Out-Null"
    scp -q "$PAQ.tgz" "$ALIAS:$REMOTO/manna-ventana-prueba.tgz"
    ssh -o BatchMode=yes "$ALIAS" "cd \$env:TEMP\\claude\\manna-ventana-prueba; tar -xzf manna-ventana-prueba.tgz; Get-ChildItem -Name | Select-Object -First 20" | tr -d '\r' ;;
  prueba)
    PS prueba.ps1
    mkdir -p "$ROOT/capturas-ui-ventana/windows"
    scp -q "$ALIAS:$REMOTO/capturas-ui-ventana/*.png" "$ROOT/capturas-ui-ventana/windows/" && echo "Capturas en $ROOT/capturas-ui-ventana/windows" ;;
  app)
    scp -q "$HOME/.claude/skills/ssh-pc-leidy/scripts/en-sesion.ps1" "$ALIAS:$REMOTO/en-sesion.ps1"
    # Una tarea con nombre propio, para no pisar la de otra sesión («Claude - en sesion (temporal)» o «Claude - app e7e»).
    ssh -o BatchMode=yes "$ALIAS" "\$f = \"\$env:TEMP\\claude\\manna-ventana-prueba\\en-sesion.ps1\"; (Get-Content -LiteralPath \$f) -replace 'Claude - en sesion \(temporal\)', 'Claude - ventana prueba' | Set-Content -LiteralPath \$f"
    PS "en-sesion.ps1 -Script \$env:TEMP\\claude\\manna-ventana-prueba\\abrir-app.ps1 -Minutes 5"
    mkdir -p "$ROOT/capturas-ui-ventana/windows"
    scp -q "$ALIAS:$REMOTO/app-*.png" "$ALIAS:$REMOTO/abrir-app.log" "$ROOT/capturas-ui-ventana/windows/" && cat "$ROOT/capturas-ui-ventana/windows/abrir-app.log" ;;
  limpiar)
    # Se corre desde fuera de la carpeta que borra.
    ssh -o BatchMode=yes "$ALIAS" "Copy-Item -LiteralPath \$env:TEMP\\claude\\manna-ventana-prueba\\limpiar.ps1 -Destination \$env:TEMP\\claude\\limpiar-ventana-prueba.ps1 -Force; powershell -NoProfile -ExecutionPolicy Bypass -File \$env:TEMP\\claude\\limpiar-ventana-prueba.ps1; Remove-Item -LiteralPath \$env:TEMP\\claude\\limpiar-ventana-prueba.ps1" | tr -d '\r' ;;
  *) sed -n 2,13p "$0"; exit 2 ;;
esac
