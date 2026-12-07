#!/bin/bash
# Lanzador de «Manna rust de pruebas» en el Mac del dueño (va dentro de «Manna rust.app»). Al abrirse baja la última
# versión de pruebas si hay una nueva (y Manna rust no está abierto) y la abre aparte de Manna web: puerto 8300, nombre
# manna-rust.local, sus propios datos y la misma carpeta Contenido de Manna web.
BASE="$HOME/Library/Application Support/Manna rust"
PROG="$BASE/programa"
DATOS="$BASE/datos"
URL="https://github.com/delosriosmedia/manna/releases/download/manna-rust-pruebas"
CONTENIDO="${MANNA_RUST_CONTENIDO:-$HOME/Documents/Deep/Manna/Contenido}"
mkdir -p "$BASE" "$DATOS"
exec >>"$BASE/manna-rust.log" 2>&1
echo "--- $(date '+%Y-%m-%d %H:%M:%S') abrir"

if ! pgrep -f "$PROG/manna-app" >/dev/null; then
  nueva=$(curl -fsSL --max-time 8 "$URL/version.txt" | head -1)
  if [ -n "$nueva" ] && [ "$nueva" != "$(cat "$PROG/version.txt" 2>/dev/null)" ]; then
    echo "versión nueva: $nueva"
    tmp=$(mktemp -d)
    if curl -fsSL --max-time 600 -o "$tmp/m.zip" "$URL/manna-rust-mac.zip" && ditto -x -k "$tmp/m.zip" "$tmp/x" && [ -x "$tmp/x/manna-app" ]; then
      echo "$nueva" >"$tmp/x/version.txt"
      rm -rf "$PROG.anterior"
      [ -d "$PROG" ] && mv "$PROG" "$PROG.anterior"
      mv "$tmp/x" "$PROG"
    else
      echo "no se pudo bajar la versión nueva: sigue la de antes"
    fi
    rm -rf "$tmp"
  fi
fi

if [ ! -x "$PROG/manna-app" ]; then
  osascript -e 'display alert "Manna rust" message "No se pudo bajar Manna rust. Revisa la conexión a internet y vuelve a abrirlo."' >/dev/null 2>&1
  exit 1
fi
# La primera vez, que use la carpeta Contenido de Manna web (biblias, himnario y medios).
[ -f "$DATOS/ajustes.json" ] || printf '{"contenido":"%s"}\n' "$CONTENIDO" >"$DATOS/ajustes.json"
echo "versión $(cat "$PROG/version.txt" 2>/dev/null)"
export PORT=8300 MANNA_NAME=manna-rust MANNA_DATA="$DATOS" MANNA_WEB="$PROG/web"
cd "$PROG" && exec "$PROG/manna-app"
