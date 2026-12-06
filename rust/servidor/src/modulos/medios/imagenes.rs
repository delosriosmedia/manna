//! Imágenes de Medios: validación de rutas y vista de cada ficha.

use crate::verdadero;
use serde_json::{json as valor, Value};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub const LIMITE_IMAGEN: usize = 30 * 1024 * 1024;
pub const LIMITE_MINIATURA: usize = 600 * 1024;
pub const CARPETA_IMAGENES: &str = "imagenes";
pub const TIPOS_DECLARADOS: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];
pub const NO_EXISTE_IMAGEN: &str = "Esa imagen ya no está en la biblioteca.";
pub const NO_BORRAR_CARPETA: &str = "Este archivo está en la carpeta Contenido/Medios del equipo principal. Para quitarlo, bórralo de esa carpeta.";

/// Solo caracteres seguros para un identificador que entra en un nombre de archivo.
pub fn id_valido(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Resuelve `rel` dentro de `base` rechazando `..`, rutas absolutas, barras invertidas y prefijos.
pub fn ruta_relativa_segura(base: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.contains('\0') || rel.contains('\\') || rel.contains(':') {
        return None;
    }
    let mut destino = base.to_path_buf();
    let mut segmentos = 0usize;
    for tramo in rel.split('/') {
        if tramo.is_empty() || tramo == "." || tramo == ".." {
            return None;
        }
        let mut comps = Path::new(tramo).components();
        match comps.next() {
            Some(Component::Normal(c)) if comps.next().is_none() => {
                destino.push(c);
                segmentos += 1;
            }
            _ => return None,
        }
    }
    if segmentos == 0 || !destino.starts_with(base) {
        return None;
    }
    Some(destino)
}

/// Borra un archivo solo si su ruta relativa y su carpeta padre real quedan dentro de `data/media/`.
pub fn borrar_en_medios(dir_medios: &Path, rel: &str) {
    let Some(destino) = ruta_relativa_segura(dir_medios, rel) else {
        return;
    };
    let Ok(base_real) = fs::canonicalize(dir_medios) else {
        return;
    };
    let Some(padre) = destino.parent() else {
        return;
    };
    let Ok(padre_real) = fs::canonicalize(padre) else {
        return;
    };
    if !padre_real.starts_with(&base_real) {
        return;
    }
    if fs::symlink_metadata(&destino).is_ok_and(|meta| meta.file_type().is_file()) {
        let _ = fs::remove_file(&destino);
    }
}

pub fn ajuste_valido(v: &Value) -> &'static str {
    if v.as_str() == Some("cover") {
        "cover"
    } else {
        "contain"
    }
}

pub fn es_ajuste_exacto(v: &Value) -> bool {
    matches!(v.as_str(), Some("contain" | "cover"))
}

pub fn punto(v: &Value) -> Option<(f64, f64)> {
    let x = v["x"].as_f64().filter(|f| f.is_finite())?;
    let y = v["y"].as_f64().filter(|f| f.is_finite())?;
    Some((x, y))
}

pub fn url_imagen(img: &Value) -> Value {
    if verdadero(&img["atChurch"]) {
        return match url_thumb(img) {
            Some(t) => valor!(t),
            None => Value::Null,
        };
    }
    match img["file"].as_str().filter(|f| !f.is_empty()) {
        Some(archivo) => valor!(format!("/media/{archivo}")),
        None => Value::Null,
    }
}

pub fn url_thumb(img: &Value) -> Option<String> {
    img["thumb"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(|t| format!("/media/{t}"))
}

pub fn vista_imagen(img: &Value) -> Value {
    let mut out = valor!({
        "id": img["id"],
        "name": img["name"],
        "url": url_imagen(img),
        "thumb": url_thumb(img),
        "width": img["width"],
        "height": img["height"],
        "bytes": img["bytes"],
        "fit": ajuste_valido(&img["fit"]),
    });
    if let Some((x, y)) = punto(img) {
        out["x"] = valor!(x);
        out["y"] = valor!(y);
    }
    out["added"] = img["added"].clone();
    if img["source"] == "folder" {
        out["source"] = valor!("folder");
    }
    if verdadero(&img["atChurch"]) {
        out["atChurch"] = valor!(true);
    }
    out
}

pub fn marca_ms(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
        .unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rutas_relativas_no_salen_de_su_carpeta() {
        let base = Path::new("/tmp/manna-medios-base");
        assert_eq!(
            ruta_relativa_segura(base, "imagenes/abc123.png"),
            Some(base.join("imagenes").join("abc123.png"))
        );
        assert_eq!(ruta_relativa_segura(base, ""), None);
        assert_eq!(ruta_relativa_segura(base, "../secreto.png"), None);
        assert_eq!(ruta_relativa_segura(base, "imagenes/../../secreto.png"), None);
        assert_eq!(ruta_relativa_segura(base, "/etc/passwd"), None);
        assert_eq!(ruta_relativa_segura(base, "imagenes\\otro.png"), None);
        assert_eq!(ruta_relativa_segura(base, "C:archivo.png"), None);
        assert_eq!(ruta_relativa_segura(base, "imagenes/./a.png"), None);
        assert_eq!(ruta_relativa_segura(base, "imagenes//a.png"), None);
        assert_eq!(ruta_relativa_segura(base, "imagenes/a\0.png"), None);
    }

    #[test]
    fn valida_ids_y_nombres_sueltos() {
        assert!(id_valido("a1b2c3d4e5f6"));
        assert!(id_valido("c0123456789a"));
        assert!(!id_valido(""));
        assert!(!id_valido("../otro"));
        assert!(!id_valido("a/b"));
        assert!(!id_valido("a\\b"));
        assert!(!id_valido("a.b"));

    }

}
