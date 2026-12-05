//! Lectura de los formatos de biblia (`.xmm` de OpenLP y `.xml` numerado) y limpieza de versículos.

use crate::canon::{buscar_libro, libro_canon};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Un versículo ya limpio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versiculo {
    pub n: u32,
    #[serde(rename = "text")]
    pub texto: String,
}

/// Un capítulo con sus versículos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capitulo {
    pub n: u32,
    #[serde(rename = "verses")]
    pub versiculos: Vec<Versiculo>,
}

/// Un libro leído de un archivo de biblia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Libro {
    pub n: u32,
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "abbr")]
    pub abreviatura: String,
    #[serde(rename = "chapters")]
    pub capitulos: Vec<Capitulo>,
}

/// Resultado de analizar un archivo de biblia completo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Biblia {
    #[serde(rename = "books")]
    pub libros: Vec<Libro>,
}

/// Error al analizar un archivo de biblia dañado o con formato desconocido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorBiblia {
    FormatoNoReconocido,
    SinContenido,
}

impl fmt::Display for ErrorBiblia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorBiblia::FormatoNoReconocido => {
                f.write_str("Formato de biblia no reconocido (se esperaba .xmm o .xml).")
            }
            ErrorBiblia::SinContenido => f.write_str("El archivo no contiene libros ni versículos."),
        }
    }
}

impl std::error::Error for ErrorBiblia {}

fn decodificar_entidades(texto: &str) -> String {
    if !texto.contains('&') {
        return texto.to_string();
    }
    let bytes = texto.as_bytes();
    let mut salida = String::with_capacity(texto.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_fin) = texto[i + 1..].find(';') {
                let ent = &texto[i + 1..i + 1 + rel_fin];
                let reemplazado = if let Some(resto) = ent.strip_prefix('#') {
                    let codigo = if let Some(hex) =
                        resto.strip_prefix('x').or_else(|| resto.strip_prefix('X'))
                    {
                        if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            None
                        }
                    } else if !resto.is_empty() && resto.bytes().all(|b| b.is_ascii_digit()) {
                        resto.parse::<u32>().ok()
                    } else {
                        None
                    };
                    codigo.and_then(char::from_u32)
                } else if !ent.is_empty() && ent.bytes().all(|b| b.is_ascii_alphabetic()) {
                    match ent.to_ascii_lowercase().as_str() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ => None,
                    }
                } else {
                    None
                };

                if let Some(ch) = reemplazado {
                    salida.push(ch);
                    i += rel_fin + 2;
                    continue;
                }
            }
        }
        if let Some(ch) = texto[i..].chars().next() {
            salida.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    salida
}

fn empieza_con_linea_en_blanco(crudo: &str) -> bool {
    let mut b = crudo.as_bytes();
    for _ in 0..2 {
        while !b.is_empty() && matches!(b[0], b' ' | b'\t') {
            b = &b[1..];
        }
        if !b.is_empty() && b[0] == b'\r' {
            b = &b[1..];
        }
        if !b.is_empty() && b[0] == b'\n' {
            b = &b[1..];
        } else {
            return false;
        }
    }
    true
}

fn es_linea_titulo(linea: &str) -> bool {
    // «1. LA CREACIÓN», «I. Orígenes...»
    let mut chars = linea.chars().peekable();
    let mut solo_digitos = false;
    let mut solo_romanos = false;
    if let Some(&primero) = chars.peek() {
        if primero.is_ascii_digit() {
            solo_digitos = true;
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
        } else if matches!(primero, 'I' | 'V' | 'X' | 'L' | 'C') {
            solo_romanos = true;
            while chars
                .peek()
                .is_some_and(|c| matches!(c, 'I' | 'V' | 'X' | 'L' | 'C'))
            {
                chars.next();
            }
        }
    }
    if (solo_digitos || solo_romanos) && chars.next() == Some('.')
        && chars.peek().is_some_and(|c| c.is_whitespace()) {
            return true;
        }
    if linea == linea.to_uppercase() {
        return true;
    }
    linea.encode_utf16().count() < 70 && (linea.ends_with('*') || linea.ends_with("*."))
}

// Algunas biblias (p. ej. Biblia de Jerusalén) meten títulos de sección dentro del versículo
// en un bloque que empieza con línea en blanco.
fn quitar_titulos(crudo: &str) -> String {
    let mut lineas: Vec<&str> = crudo
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).trim())
        .filter(|l| !l.is_empty())
        .collect();
    if lineas.len() > 1 {
        lineas.remove(0);
    }
    while lineas.len() > 1 && es_linea_titulo(lineas[0]) {
        lineas.remove(0);
    }
    lineas.join(" ")
}

fn quitar_etiquetas_xml(texto: &str) -> String {
    if !texto.contains('<') {
        return texto.to_string();
    }
    let mut salida = String::with_capacity(texto.len());
    let mut i = 0usize;
    let bytes = texto.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel) = texto[i + 1..].find('>') {
                if rel > 0 {
                    i += rel + 2;
                    continue;
                }
            }
        }
        if let Some(ch) = texto[i..].chars().next() {
            salida.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    salida
}

fn quitar_notas_corchetes(texto: &str) -> String {
    if !texto.contains('[') {
        return texto.to_string();
    }
    let mut salida = String::with_capacity(texto.len());
    let bytes = texto.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b']' {
                i = j + 1;
                continue;
            }
        }
        if let Some(ch) = texto[i..].chars().next() {
            salida.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    salida
}

/// Quita títulos de sección incrustados, etiquetas XML, llamadas de nota `[1]`, asteriscos y espacios sobrantes.
pub fn limpiar_versiculo(crudo: &str) -> String {
    let paso1 = if empieza_con_linea_en_blanco(crudo) {
        quitar_titulos(crudo)
    } else {
        crudo.to_string()
    };
    let paso2 = decodificar_entidades(&quitar_etiquetas_xml(&paso1));
    let paso3 = quitar_notas_corchetes(&paso2);

    // Quita asteriscos y colapsa cualquier secuencia de espacios a uno solo.
    let mut colapsado = String::with_capacity(paso3.len());
    let mut en_espacio = false;
    for ch in paso3.chars() {
        if ch == '*' {
            continue;
        }
        if ch.is_whitespace() {
            en_espacio = true;
        } else {
            if en_espacio && !colapsado.is_empty() {
                colapsado.push(' ');
            }
            en_espacio = false;
            colapsado.push(ch);
        }
    }

    // Quita el espacio antes de signos de puntuación cerrados.
    let mut salida = String::with_capacity(colapsado.len());
    let mut chars = colapsado.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == ' '
            && chars
                .peek()
                .is_some_and(|&sig| matches!(sig, ',' | '.' | ';' | ':' | '!' | '?' | '»' | '”' | ')'))
        {
            continue;
        }
        salida.push(ch);
    }
    salida.trim().to_string()
}

// Marcadores de versículo omitido o unido al anterior: «--» o «(TEXT OMITTED)».
fn es_omitido(texto: &str) -> bool {
    texto
        .chars()
        .all(|c| c.is_whitespace() || matches!(c, '-' | '–' | '—'))
        || texto.eq_ignore_ascii_case("(text omitted)")
}

#[derive(Clone, Copy)]
enum Formato {
    Xmm,
    Xml,
}

fn es_palabra_ascii(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn extraer_atributo<'a>(etiqueta: &'a str, nombre: &str) -> Option<&'a str> {
    let patron = format!("{nombre}=\"");
    let bytes = etiqueta.as_bytes();
    let mut i = 0usize;
    while let Some(rel) = etiqueta[i..].find(&patron) {
        let pos = i + rel;
        if pos == 0 || !es_palabra_ascii(bytes[pos - 1]) {
            let ini = pos + patron.len();
            if let Some(fin_rel) = etiqueta[ini..].find('"') {
                return Some(&etiqueta[ini..ini + fin_rel]);
            }
        }
        i = pos + 1;
    }
    None
}

fn contiene_etiqueta_con_atributo(fuente: &str, etiqueta: &str, atributo: &str) -> bool {
    let inicio_tag = format!("<{etiqueta}");
    let bytes = fuente.as_bytes();
    let mut i = 0usize;
    while let Some(rel) = fuente[i..].find(&inicio_tag) {
        let pos = i + rel;
        let tras = pos + inicio_tag.len();
        if tras < bytes.len() && es_palabra_ascii(bytes[tras]) {
            i = tras;
            continue;
        }
        let Some(fin_rel) = fuente[tras..].find('>') else {
            return false;
        };
        let interior = &fuente[tras..tras + fin_rel];
        if extraer_atributo(interior, atributo).is_some() {
            return true;
        }
        i = tras + fin_rel + 1;
    }
    false
}

fn detectar_formato(fuente: &str) -> Option<Formato> {
    if contiene_etiqueta_con_atributo(fuente, "v", "n") {
        Some(Formato::Xmm)
    } else if contiene_etiqueta_con_atributo(fuente, "verse", "number") {
        Some(Formato::Xml)
    } else {
        None
    }
}

fn coincide_nombre_etiqueta(resto: &str, nombre: &str) -> bool {
    if !resto.starts_with(nombre) {
        return false;
    }
    match resto.as_bytes().get(nombre.len()) {
        None => true,
        Some(&b) => !es_palabra_ascii(b),
    }
}

/// Lee un archivo `.xmm` (OpenLP) o `.xml` numerado y devuelve sus libros ordenados por número.
pub fn leer_biblia(fuente: &str) -> Result<Biblia, ErrorBiblia> {
    let formato = detectar_formato(fuente).ok_or(ErrorBiblia::FormatoNoReconocido)?;
    let (tag_b, tag_c, tag_v, attr, cierre_v) = match formato {
        Formato::Xmm => ("b", "c", "v", "n", "</v>"),
        Formato::Xml => ("book", "chapter", "verse", "number", "</verse>"),
    };

    let mut por_numero: HashMap<u32, Libro> = HashMap::new();
    let mut libro_actual: Option<u32> = None;
    let mut capitulo_actual: Option<usize> = None;
    let mut posicion = 0u32;

    let mut cursor = 0usize;
    while let Some(rel_lt) = fuente[cursor..].find('<') {
        let pos_lt = cursor + rel_lt;
        let despues_lt = &fuente[pos_lt + 1..];

        let tipo = if coincide_nombre_etiqueta(despues_lt, tag_b) {
            Some((0u8, tag_b.len()))
        } else if coincide_nombre_etiqueta(despues_lt, tag_c) {
            Some((1u8, tag_c.len()))
        } else if coincide_nombre_etiqueta(despues_lt, tag_v) {
            Some((2u8, tag_v.len()))
        } else {
            None
        };

        let Some((clase, largo_tag)) = tipo else {
            cursor = pos_lt + 1;
            continue;
        };

        let inicio_attrs = pos_lt + 1 + largo_tag;
        let Some(rel_gt) = fuente[inicio_attrs..].find('>') else {
            break;
        };
        let pos_gt = inicio_attrs + rel_gt;
        let attrs = &fuente[inicio_attrs..pos_gt];
        let autocierre = attrs.ends_with('/');

        match clase {
            0 => {
                // Libro
                let Some(val) = extraer_atributo(attrs, attr) else {
                    cursor = pos_lt + 1;
                    continue;
                };
                if matches!(formato, Formato::Xml) && (val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit())) {
                    cursor = pos_lt + 1;
                    continue;
                }
                posicion += 1;
                let etiqueta = decodificar_entidades(val).trim().to_string();
                let candidato = if !etiqueta.is_empty() && etiqueta.bytes().all(|b| b.is_ascii_digit()) {
                    etiqueta.parse::<u32>().ok()
                } else {
                    buscar_libro(&etiqueta)
                };
                let n = match candidato {
                    Some(num) if num > 0 && !por_numero.contains_key(&num) => num,
                    _ => {
                        if por_numero.contains_key(&posicion) {
                            66 + posicion
                        } else {
                            posicion
                        }
                    }
                };
                let canon = libro_canon(n);
                let nombre = canon
                    .map(|c| c.nombre.to_string())
                    .unwrap_or_else(|| etiqueta.clone());
                let abreviatura = canon
                    .map(|c| c.abreviatura.to_string())
                    .unwrap_or_else(|| etiqueta.chars().take(4).collect());
                por_numero.insert(
                    n,
                    Libro {
                        n,
                        nombre,
                        abreviatura,
                        capitulos: Vec::new(),
                    },
                );
                libro_actual = Some(n);
                capitulo_actual = None;
                cursor = pos_gt + 1;
            }
            1 => {
                // Capítulo
                let Some(val) = extraer_atributo(attrs, attr) else {
                    cursor = pos_lt + 1;
                    continue;
                };
                if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
                    cursor = pos_lt + 1;
                    continue;
                }
                let Ok(num_cap) = val.parse::<u32>() else {
                    cursor = pos_gt + 1;
                    continue;
                };
                if let Some(num_libro) = libro_actual {
                    if let Some(libro) = por_numero.get_mut(&num_libro) {
                        libro.capitulos.push(Capitulo {
                            n: num_cap,
                            versiculos: Vec::new(),
                        });
                        capitulo_actual = Some(libro.capitulos.len() - 1);
                    }
                }
                cursor = pos_gt + 1;
            }
            _ => {
                // Versículo
                let Some(val) = extraer_atributo(attrs, attr) else {
                    cursor = pos_lt + 1;
                    continue;
                };
                if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
                    cursor = pos_lt + 1;
                    continue;
                }
                let (crudo, siguiente_cursor) = if autocierre {
                    ("", pos_gt + 1)
                } else {
                    let Some(rel_cierre) = fuente[pos_gt + 1..].find(cierre_v) else {
                        cursor = pos_lt + 1;
                        continue;
                    };
                    let contenido = &fuente[pos_gt + 1..pos_gt + 1 + rel_cierre];
                    (contenido, pos_gt + 1 + rel_cierre + cierre_v.len())
                };
                cursor = siguiente_cursor;

                let Ok(n) = val.parse::<u32>() else {
                    continue;
                };
                if let (Some(num_libro), Some(idx_cap)) = (libro_actual, capitulo_actual) {
                    if let Some(libro) = por_numero.get_mut(&num_libro) {
                        if let Some(cap) = libro.capitulos.get_mut(idx_cap) {
                            let mut texto = limpiar_versiculo(crudo);
                            // Algunas versiones repiten el número del versículo al inicio del texto.
                            let prefijo = format!("{n} ");
                            if let Some(sin_num) = texto.strip_prefix(&prefijo) {
                                texto = sin_num.to_string();
                            }
                            if !es_omitido(&texto) {
                                cap.versiculos.push(Versiculo { n, texto });
                            }
                        }
                    }
                }
            }
        }
    }

    let mut libros: Vec<Libro> = por_numero
        .into_values()
        .map(|mut b| {
            b.capitulos.retain(|c| !c.versiculos.is_empty());
            b
        })
        .filter(|b| !b.capitulos.is_empty())
        .collect();
    libros.sort_by_key(|b| b.n);
    if libros.is_empty() {
        return Err(ErrorBiblia::SinContenido);
    }
    Ok(Biblia { libros })
}
