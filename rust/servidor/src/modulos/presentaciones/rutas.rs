//! Validación de rutas y borrado seguro dentro de `data/` para presentaciones.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::Duration,
};

/// Solo caracteres seguros para un identificador que entra en un nombre de carpeta o archivo.
pub fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Un único nombre de archivo sin separadores ni referencias relativas.
pub fn nombre_archivo_seguro(nombre: &str) -> bool {
    if nombre.is_empty()
        || nombre == "."
        || nombre == ".."
        || nombre.starts_with('.')
        || nombre.contains('/')
        || nombre.contains('\\')
        || nombre.contains(':')
        || nombre.contains('\0')
    {
        return false;
    }
    let mut comps = Path::new(nombre).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

/// Carpeta de imágenes de una presentación (`data/media/diapositivas/<id>`).
pub fn carpeta_presentacion(base: &Path, id: &str) -> Option<PathBuf> {
    if !id_valido(id) {
        return None;
    }
    let destino = base.join(id);
    destino.starts_with(base).then_some(destino)
}

/// Archivo de página o miniatura dentro de la carpeta de una presentación.
pub fn ruta_pagina_subida(
    base: &Path,
    id: &str,
    pagina: u32,
    total_paginas: u32,
    mini: bool,
) -> Option<PathBuf> {
    if pagina == 0 || pagina > total_paginas {
        return None;
    }
    let carpeta = carpeta_presentacion(base, id)?;
    let archivo = if mini { format!("m{pagina}.jpg") } else { format!("{pagina}.jpg") };
    let destino = carpeta.join(archivo);
    destino.starts_with(&carpeta).then_some(destino)
}

/// Archivo original de un PowerPoint dentro de `data/presentaciones/`.
pub fn ruta_original(dir_originales: &Path, nombre: &str) -> Option<PathBuf> {
    if !nombre_archivo_seguro(nombre) {
        return None;
    }
    let destino = dir_originales.join(nombre);
    destino.starts_with(dir_originales).then_some(destino)
}

/// Borra un archivo solo si su carpeta padre real queda dentro de `data/`.
pub fn borrar_archivo_en_datos(dir_datos: &Path, objetivo: &Path) {
    let Ok(base_real) = fs::canonicalize(dir_datos) else {
        return;
    };
    let Some(padre) = objetivo.parent() else {
        return;
    };
    let Ok(padre_real) = fs::canonicalize(padre) else {
        return;
    };
    if !padre_real.starts_with(&base_real) {
        return;
    }
    if fs::symlink_metadata(objetivo).is_ok_and(|meta| meta.file_type().is_file()) {
        let _ = fs::remove_file(objetivo);
    }
}

/// Borra una carpeta solo si existe y su ruta real queda estrictamente dentro de `data/`.
pub fn borrar_carpeta_en_datos(dir_datos: &Path, objetivo: &Path) {
    let Ok(base_real) = fs::canonicalize(dir_datos) else {
        return;
    };
    let Ok(meta) = fs::symlink_metadata(objetivo) else {
        return;
    };
    if !meta.file_type().is_dir() {
        return;
    }
    let Ok(real) = fs::canonicalize(objetivo) else {
        return;
    };
    if !real.starts_with(&base_real) || real == base_real {
        return;
    }
    for intento in 0..3 {
        match fs::remove_dir_all(&real) {
            Ok(()) => return,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return,
            Err(_) if intento < 2 => std::thread::sleep(Duration::from_millis(150)),
            Err(_) => return,
        }
    }
}

/// Mueve un archivo con reintentos (antivirus en Windows) y respaldo atómico entre volúmenes.
pub fn mover_archivo(origen: &Path, destino: &Path) -> io::Result<()> {
    let padre = destino.parent().ok_or_else(|| io::Error::other("sin carpeta padre"))?;
    fs::create_dir_all(padre)?;
    for intento in 0..3 {
        match fs::rename(origen, destino) {
            Ok(()) => return Ok(()),
            Err(_) if intento < 2 => std::thread::sleep(Duration::from_millis(150)),
            Err(_) => break,
        }
    }
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    if let Err(e) = fs::copy(origen, &parcial) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    if let Err(e) = fs::rename(&parcial, destino) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    let _ = fs::remove_file(origen);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn id_y_pagina_nunca_salen_de_su_carpeta() {
        let base = Path::new("/tmp/manna-datos/media/diapositivas");
        assert_eq!(
            carpeta_presentacion(base, "a1b2c3d4e5f6"),
            Some(base.join("a1b2c3d4e5f6"))
        );
        assert_eq!(carpeta_presentacion(base, ""), None);
        assert_eq!(carpeta_presentacion(base, ".."), None);
        assert_eq!(carpeta_presentacion(base, "../secretos"), None);
        assert_eq!(carpeta_presentacion(base, "a/b"), None);
        assert_eq!(carpeta_presentacion(base, "a\\b"), None);
        assert_eq!(carpeta_presentacion(base, "a.b"), None);
        assert_eq!(carpeta_presentacion(base, "C:abc"), None);

        assert_eq!(
            ruta_pagina_subida(base, "a1b2c3d4e5f6", 1, 5, false),
            Some(base.join("a1b2c3d4e5f6").join("1.jpg"))
        );
        assert_eq!(
            ruta_pagina_subida(base, "a1b2c3d4e5f6", 5, 5, true),
            Some(base.join("a1b2c3d4e5f6").join("m5.jpg"))
        );
        assert_eq!(ruta_pagina_subida(base, "a1b2c3d4e5f6", 0, 5, false), None);
        assert_eq!(ruta_pagina_subida(base, "a1b2c3d4e5f6", 6, 5, false), None);
        assert_eq!(ruta_pagina_subida(base, "../escape", 1, 5, false), None);

        let originales = Path::new("/tmp/manna-datos/presentaciones");
        assert_eq!(
            ruta_original(originales, "a1b2c3d4e5f6.pptx"),
            Some(originales.join("a1b2c3d4e5f6.pptx"))
        );
        assert_eq!(ruta_original(originales, "../otro.pptx"), None);
        assert_eq!(ruta_original(originales, "sub/a.pptx"), None);
        assert_eq!(ruta_original(originales, ".oculto"), None);
        assert_eq!(ruta_original(originales, "a\\b.pptx"), None);
    }

    #[test]
    fn borrar_en_datos_rechaza_rutas_de_fuera() {
        let raiz = std::env::temp_dir().join(format!("manna-rutas-pres-{}", crate::azar_hex(6)));
        let datos = raiz.join("data");
        let fuera = raiz.join("fuera");
        fs::create_dir_all(datos.join("media").join("diapositivas").join("ok")).unwrap();
        fs::create_dir_all(&fuera).unwrap();
        let archivo_fuera = fuera.join("no-tocar.txt");
        fs::write(&archivo_fuera, b"seguro").unwrap();

        borrar_archivo_en_datos(&datos, &archivo_fuera);
        borrar_carpeta_en_datos(&datos, &fuera);
        borrar_carpeta_en_datos(&datos, &datos);
        assert!(archivo_fuera.is_file());
        assert!(fuera.is_dir());
        assert!(datos.is_dir());

        let carpeta_ok = datos.join("media").join("diapositivas").join("ok");
        borrar_carpeta_en_datos(&datos, &carpeta_ok);
        assert!(!carpeta_ok.exists());

        let _ = fs::remove_dir_all(&raiz);
    }
}
