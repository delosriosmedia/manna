# Manna rust de pruebas (instalado aparte de Manna web)

Pedido del dueño (2026-12-06): Manna rust instalado en su Mac y en el PC de Leidy, que se ponga al día solo con cada cambio de `app` y que no se pise con el Manna web instalado.

- **De dónde sale:** cada cambio de `app` lo compila GitHub (`.github/workflows/contrato.yml`, trabajos `windows-prueba`, `mac-prueba` y `publicar-pruebas`) y lo deja en la versión preliminar fija `manna-rust-pruebas` (`manna-rust-windows.zip`, `manna-rust-mac.zip` y `version.txt` con el commit). Es preliminar y nunca «la última»: la nube y los instaladores de Manna web usan `releases/latest` y no la ven.
- **Al abrirse**, el lanzador mira `version.txt` y, si hay una versión nueva y Manna rust no está abierto, la baja y la cambia; deja la anterior en `programa.anterior`. Sin internet abre la que tiene.
- **Aparte de Manna web:** puerto 8300, nombre `manna-rust.local`, datos en su propia carpeta (`MANNA_DATA`) y la misma carpeta `Contenido` de Manna web (anotada la primera vez en `ajustes.json`).
- **Mac:** `bash instalacion/rust-pruebas/instalar-mac.sh` crea `/Applications/Manna rust.app` (lanzador `manna-rust-mac.sh`). Programa y datos en `~/Library/Application Support/Manna rust/`; registro en `manna-rust.log`.
- **Windows (PC de Leidy):** copiar esta carpeta con `instalacion/icono/manna.ico` y correr `instalar-windows.ps1` como administrador: deja `Documentos\Manna rust` (lanzador `abrir-windows.vbs` → `abrir-windows.ps1`), el icono en el escritorio y en el menú Inicio, y la regla «Manna rust (TCP/UDP)» del cortafuegos en redes privadas.
- **Quitarlo:** borrar la app o la carpeta, los accesos directos y las dos reglas del cortafuegos; los datos de las pestañas del navegador están en la carpeta del identificador `es.manna-iglesia.manna` (`%LOCALAPPDATA%` en Windows).
