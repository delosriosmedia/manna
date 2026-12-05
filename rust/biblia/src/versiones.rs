//! Identificación y nombres legibles de versiones bíblicas a partir del archivo y su cabecera.

use crate::canon::normalizar;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Versión bíblica disponible en la carpeta de biblias.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "abbr")]
    pub sigla: String,
}

fn es_palabra_ascii(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn extraer_translation(cabecera: &str) -> &str {
    let bytes = cabecera.as_bytes();
    let mut i = 0usize;
    while let Some(rel) = cabecera[i..].find("<bible") {
        let inicio = i + rel;
        let despues = inicio + 6;
        if despues < bytes.len() && es_palabra_ascii(bytes[despues]) {
            i = despues;
            continue;
        }
        let Some(fin_rel) = cabecera[despues..].find('>') else {
            break;
        };
        let etiqueta = &cabecera[despues..despues + fin_rel];
        let et_bytes = etiqueta.as_bytes();
        let mut j = 0usize;
        while let Some(trel) = etiqueta[j..].find("translation=\"") {
            let tpos = j + trel;
            if tpos == 0 || !es_palabra_ascii(et_bytes[tpos - 1]) {
                let val_ini = tpos + "translation=\"".len();
                if let Some(cierre) = etiqueta[val_ini..].find('"') {
                    return &etiqueta[val_ini..val_ini + cierre];
                }
            }
            j = tpos + 1;
        }
        i = despues + fin_rel + 1;
    }
    ""
}

fn extraer_codigo_spanish(base: &str) -> &str {
    // «SpanishNVIBible» -> «NVI»
    if base.len() <= 12 {
        return "";
    }
    let b = base.as_bytes();
    if b[..7].eq_ignore_ascii_case(b"spanish") && b[base.len() - 5..].eq_ignore_ascii_case(b"bible")
    {
        &base[7..base.len() - 5]
    } else {
        ""
    }
}

fn reemplazar_no_alnum(texto: &str, sep: char) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut en_sep = false;
    for ch in texto.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            if en_sep {
                salida.push(sep);
                en_sep = false;
            }
            salida.push(ch);
        } else {
            en_sep = true;
        }
    }
    if en_sep {
        salida.push(sep);
    }
    salida
}

fn contiene_palabra(pajar_con_espacios: &str, palabra: &str) -> bool {
    pajar_con_espacios.contains(&format!(" {palabra} "))
}

fn conocida(pajar: &str) -> Option<(&'static str, &'static str)> {
    let envuelto = format!(" {pajar} ");
    if contiene_palabra(&envuelto, "nvi") || pajar.contains("version internacional") {
        return Some(("Nueva Versión Internacional", "NVI"));
    }
    if contiene_palabra(&envuelto, "ntv") || pajar.contains("traduccion viviente") {
        return Some(("Nueva Traducción Viviente", "NTV"));
    }
    if contiene_palabra(&envuelto, "rvr1960")
        || contiene_palabra(&envuelto, "rvr 1960")
        || pajar.contains("valera 1960")
    {
        return Some(("Reina-Valera 1960", "RVR1960"));
    }
    if contiene_palabra(&envuelto, "rv1909")
        || contiene_palabra(&envuelto, "rv 1909")
        || pajar.contains("valera 1909")
    {
        return Some(("Reina-Valera 1909", "RV1909"));
    }
    if contiene_palabra(&envuelto, "rvc") || pajar.contains("valera contemporanea") {
        return Some(("Reina Valera Contemporánea", "RVC"));
    }
    if contiene_palabra(&envuelto, "dhh") || pajar.contains("dios habla hoy") {
        return Some(("Dios Habla Hoy", "DHH"));
    }
    if contiene_palabra(&envuelto, "pdt") || pajar.contains("palabra de dios para todos") {
        return Some(("Palabra de Dios para Todos", "PDT"));
    }
    if contiene_palabra(&envuelto, "tla") || pajar.contains("lenguaje actual") {
        return Some(("Traducción en Lenguaje Actual", "TLA"));
    }
    if contiene_palabra(&envuelto, "lbla") || pajar.contains("biblia de las americas") {
        return Some(("La Biblia de las Américas", "LBLA"));
    }
    if contiene_palabra(&envuelto, "nblh") || pajar.contains("biblia de los hispanos") {
        return Some(("Nueva Biblia de los Hispanos", "NBLH"));
    }
    if contiene_palabra(&envuelto, "nbj") || pajar.contains("biblia de jerusalen") {
        return Some(("Nueva Biblia de Jerusalén", "NBJ"));
    }
    if pajar.contains("king james 2000") {
        return Some(("King James 2000", "KJ2000"));
    }
    None
}

fn quitar_prefijo_spanish(texto: &str) -> &str {
    if texto.len() >= 7 && texto.as_bytes()[..7].eq_ignore_ascii_case(b"spanish") {
        let resto = &texto[7..];
        let trimmed = resto.trim_start();
        if trimmed.len() < resto.len() {
            return trimmed;
        }
    }
    texto
}

/// Obtiene el identificador, nombre legible y sigla de una biblia por su archivo y cabecera XML.
pub fn describir_version(nombre_archivo: &str, cabecera: &str) -> Version {
    let ruta = Path::new(nombre_archivo);
    let base = ruta
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(nombre_archivo);
    let translation = extraer_translation(cabecera);
    let codigo = extraer_codigo_spanish(base);
    let pajar = reemplazar_no_alnum(&normalizar(&format!("{codigo} {base} {translation}")), ' ');
    let id = reemplazar_no_alnum(&normalizar(base), '-')
        .trim_matches('-')
        .to_string();

    if let Some((nombre, sigla)) = conocida(&pajar) {
        return Version {
            id,
            nombre: nombre.to_string(),
            sigla: sigla.to_string(),
        };
    }

    let traducido = quitar_prefijo_spanish(translation);
    let nombre = if traducido.is_empty() {
        base.to_string()
    } else {
        traducido.to_string()
    };
    Version {
        id,
        nombre,
        sigla: String::new(),
    }
}
