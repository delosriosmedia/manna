#!/bin/bash
# Instala «Manna rust.app» (de pruebas) en /Applications: un lanzador que se pone al día al abrirse (manna-rust-mac.sh).
# Uso, desde la raíz del repositorio: bash instalacion/rust-pruebas/instalar-mac.sh
set -e
AQUI="$(cd "$(dirname "$0")" && pwd)"
APP="/Applications/Manna rust.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$AQUI/manna-rust-mac.sh" "$APP/Contents/MacOS/manna-rust"
chmod +x "$APP/Contents/MacOS/manna-rust"
cp "$AQUI/../icono/manna.icns" "$APP/Contents/Resources/manna.icns"
cat >"$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Manna rust</string>
  <key>CFBundleDisplayName</key><string>Manna rust</string>
  <key>CFBundleIdentifier</key><string>es.manna-iglesia.manna-rust-pruebas</string>
  <key>CFBundleExecutable</key><string>manna-rust</string>
  <key>CFBundleIconFile</key><string>manna</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.0.1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
touch "$APP"
echo "Instalado: $APP"
