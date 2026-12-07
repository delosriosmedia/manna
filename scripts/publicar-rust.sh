#!/usr/bin/env bash
# Publica «Manna rust de pruebas» desde este Mac (reemplaza los trabajos de GitHub `windows-prueba`, `mac-prueba` y
# `publicar-pruebas`). Desde la raíz, con la rama `app` limpia y al día con origin/app: scripts/publicar-rust.sh
#   1. compila a la vez (dos carpetas `target`, para que no se bloqueen): Mac en rust/target, Windows (cargo-xwin) en
#      rust/target-xwin; cada una sigue con clippy (y la de Mac con cargo test). Si algo falla, no publica.
#   2. arma los .zip y version.txt, los sube a la versión preliminar `manna-rust-pruebas` (primero los .zip y al final
#      version.txt, para que ningún lanzador vea la versión nueva antes que sus archivos) y hace `git push origin app`.
#   3. después, sin cambiar lo publicado: contrato, probar-ventana y banco de red en el Mac, y las pruebas de Windows
#      (scripts/probar-windows.sh en el PC de Leidy si contesta; si no, las pide a GitHub).
# Registros y tiempos: data/publicar-rust/<sha7>/. Sale con 1 si falla la parte 1/2, y con 2 si solo falla la parte 3.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
export PATH="/opt/homebrew/opt/llvm/bin:$HOME/.cargo/bin:$PATH" XWIN_ACCEPT_LICENSE=1 XWIN_CACHE_DIR="$HOME/Library/Caches/cargo-xwin"
export COPYFILE_DISABLE=1
OBJ=x86_64-pc-windows-msvc
ETIQ=manna-rust-pruebas
RAIZ=$PWD

[ "$(git branch --show-current)" = app ] || { echo "Hay que estar en la rama app."; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Hay cambios sin confirmar."; exit 1; }
git fetch -q origin app || { echo "No se pudo consultar origin/app."; exit 1; }
git merge-base --is-ancestor origin/app HEAD || { echo "origin/app tiene commits que esta rama no tiene: haz merge primero."; exit 1; }
SHA=$(git rev-parse --short=7 HEAD)
LOG=$RAIZ/data/publicar-rust/$SHA
rm -rf "$LOG"; mkdir -p "$LOG"
INICIO=$SECONDS

# paso <nombre> <tope en segundos> <comando...>: lo corre con tope de tiempo, lo mide y deja su registro.
paso() {
  local n=$1 t=$2 i=$SECONDS r; shift 2
  perl -e 'alarm shift; exec @ARGV' "$t" "$@" >"$LOG/$n.log" 2>&1; r=$?
  echo "$n $((SECONDS - i)) $r" >>"$LOG/tiempos.txt"
  [ $r -eq 0 ] || { echo "FALLO $n (código $r; tope ${t} s): $LOG/$n.log"; tail -15 "$LOG/$n.log"; }
  return $r
}

echo "== $SHA: compilando y comprobando (Mac y Windows a la vez)"
(cd rust && paso mac-release 1500 cargo build --release -p manna-app -j 5 \
  && paso mac-clippy 900 cargo clippy --all-targets -- -D warnings \
  && paso mac-test 1500 cargo test) & MAC=$!
(cd rust && paso win-release 1500 cargo xwin build --release --target $OBJ -p manna-servidor -p manna-app --target-dir target-xwin -j 6 \
  && paso win-clippy 900 cargo xwin clippy --all-targets --target $OBJ --target-dir target-xwin -- -D warnings) & WIN=$!
wait $MAC; RM=$?; wait $WIN; RW=$?
resumen_tiempos() { echo "-- tiempos (s):"; awk '{printf "   %-14s %5d  %s\n", $1, $2, ($3==0 ? "bien" : "FALLÓ " $3)}' "$LOG/tiempos.txt"; }
if [ $RM -ne 0 ] || [ $RW -ne 0 ]; then echo "No se publica: algo falló."; resumen_tiempos; exit 1; fi

Z=$LOG/zip; mkdir -p "$Z/win" "$Z/mac"
cp "rust/target-xwin/$OBJ/release/manna-app.exe" "$Z/win/"; cp -RP web "$Z/win/"
cp rust/target/release/manna-app "$Z/mac/"; cp -RP web "$Z/mac/"
(cd "$Z/win" && zip -qr ../manna-rust-windows.zip . -x '*.DS_Store' '*/._*')
(cd "$Z/mac" && zip -qry ../manna-rust-mac.zip . -x '*.DS_Store' '*/._*')
printf '%s %s\n' "$SHA" "$(date -u +%Y-%m-%dT%H:%MZ)" >"$Z/version.txt"

# Preliminar y nunca «la última»: la nube y los instaladores de Manna web usan releases/latest y no la ven.
gh release view $ETIQ >/dev/null 2>&1 || gh release create $ETIQ --target app --prerelease --latest=false --title "Manna rust de pruebas" \
  --notes "La rehace scripts/publicar-rust.sh con cada cambio de la rama app. Solo para pruebas: no es una versión de Manna." >/dev/null || exit 1
paso subir-zips 600 gh release upload $ETIQ --clobber "$Z/manna-rust-windows.zip" "$Z/manna-rust-mac.zip" || exit 1
paso subir-version 120 gh release upload $ETIQ --clobber "$Z/version.txt" || exit 1
PUBLICADA=$((SECONDS - INICIO))
paso push 120 git push origin app || exit 1
echo "== Versión $(cat "$Z/version.txt") publicada a los $PUBLICADA s y subida a app."

echo "== Ahora el resto: contrato, ventana y banco de red (Mac) y pruebas de Windows"
export MANNA_CONTRATO=$RAIZ/rust/target/debug/manna MANNA_LETRAS_URL=
# El contrato y la ventana van a la vez (cada uno con sus puertos); el banco de red mide tiempos de red y va solo, después.
( cd rust && paso mac-servidor 900 cargo build -p manna-servidor && cd "$RAIZ" \
  && { paso contrato-mac 1200 npm run contrato & paso ventana-mac 900 node scripts/probar-ventana.mjs & wait; } \
  ; cd "$RAIZ"; paso banco-red-mac 900 node scripts/banco-red.mjs --juez ) & MAC=$!
if ssh -o ConnectTimeout=5 -o BatchMode=yes windows hostname >/dev/null 2>&1; then
  paso windows-pc 2400 scripts/probar-windows.sh; tail -25 "$LOG/windows-pc.log"
  WINDOWS="en el PC de Leidy (scripts/probar-windows.sh), detalle en $LOG/windows-pc.log"
else
  paso windows-github 120 gh workflow run contrato.yml --ref app -f rust_windows=true
  WINDOWS="el PC de Leidy no contesta: se pidieron a GitHub (gh run list -w Contrato)"
fi
wait $MAC
echo "== Resumen"
resumen_tiempos
echo "   publicada a los $PUBLICADA s; todo a los $((SECONDS - INICIO)) s"
echo "   Windows: $WINDOWS"
FALLAS=$(awk '$3!=0' "$LOG/tiempos.txt" | wc -l | tr -d ' ')
[ "$FALLAS" -eq 0 ] || { echo "Algo del resto falló (lo publicado queda como está). Registros: $LOG"; exit 2; }
