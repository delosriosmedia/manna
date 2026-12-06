//! Letras (fuentes) de las presentaciones (`server/modules/slides/fuentes.js`): qué usa un `.pptx`,
//! índice de las instaladas (sistema y Office), gemelas, descarga comprobada y subida manual.

use super::{pptx::leer_zip, rutas::nombre_archivo_seguro};
use crate::{ahora_ms, azar_hex, bloquear, programas};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{self, Cursor, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::UNIX_EPOCH,
};
use url::Url;

pub const MAX_FONT: usize = 32 * 1024 * 1024;
const MAX_TOTAL: u64 = 64 * 1024 * 1024;
const ZIP_LIMIT: usize = 64 * 1024 * 1024;
const CONSULTA_LIMIT: usize = 4 * 1024 * 1024;
const SEGUNDOS_HTTP: u64 = 30;
const OFFLINE: &str = "No se pudo llegar a los repositorios de letras. Comprueba que el equipo principal tiene internet y vuelve a intentarlo.";

// Gemelas de las mismas medidas que usa DeckCraft (`crates/fonts/src/fontdb.rs` de la copia de Manna).
const GEMELAS: [(&str, &str); 10] = [
    ("calibri", "Carlito"),
    ("calibri light", "Carlito"),
    ("cambria", "Caladea"),
    ("cambria math", "Caladea"),
    ("arial", "Liberation Sans"),
    ("helvetica", "Arial"),
    ("times new roman", "Liberation Serif"),
    ("times", "Times New Roman"),
    ("courier new", "Liberation Mono"),
    ("courier", "Courier New"),
];

// Nombres genéricos de página web que no son una letra real.
const NO_ES_LETRA: [&str; 15] = [
    "-apple-system",
    "blinkmacsystemfont",
    "system-ui",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
    "ui-rounded",
    "sans-serif",
    "serif",
    "monospace",
    "cursive",
    "fantasy",
    "emoji",
    "math",
    "fangsong",
];

pub type IndiceLetras = HashMap<String, Vec<PathBuf>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetrasPresentacion {
    pub usadas: Vec<String>,
    pub incrustadas: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reemplazada {
    pub name: String,
    #[serde(rename = "as")]
    pub como: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetrasPara {
    pub archivos: Vec<PathBuf>,
    pub faltantes: Vec<String>,
    pub reemplazadas: Vec<Reemplazada>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlataformaLetras {
    Windows,
    Mac,
    Otro,
}

pub struct EntornoLetras<'a> {
    pub manna_letras: Option<&'a Path>,
    pub windir: Option<&'a Path>,
    pub local_appdata: Option<&'a Path>,
    pub home: &'a Path,
}

/// Reconoce una letra TrueType, OpenType o colección por sus cuatro primeros bytes.
pub fn es_letra(datos: &[u8]) -> bool {
    matches!(
        datos.get(..4),
        Some(
            [0x00, 0x01, 0x00, 0x00]
                | [b'O', b'T', b'T', b'O']
                | [b't', b'r', b'u', b'e']
                | [b't', b't', b'c', b'f']
        )
    )
}

/// Normaliza un nombre de familia para comparar («Chunk Five», «ChunkFive» y «chunk-five» son iguales).
pub fn mismo_nombre(nombre: &str) -> String {
    nombre
        .to_lowercase()
        .chars()
        .filter(|c| !(c.is_whitespace() || *c == '_' || *c == '-'))
        .collect()
}

pub fn compacto(familia: &str) -> String {
    familia.chars().filter(char::is_ascii_alphanumeric).collect()
}

pub fn gemela(nombre: &str) -> Option<&'static str> {
    let baja = nombre.to_lowercase();
    GEMELAS.iter().find(|&&(clave, _)| clave == baja.as_str()).map(|&(_, par)| par)
}

pub fn no_es_letra(nombre: &str) -> bool {
    NO_ES_LETRA.iter().any(|&item| item.eq_ignore_ascii_case(nombre))
}

/// Codifica bytes en base64 estándar (RFC 4648) para entregar las letras a DeckCraft web.
pub fn codificar_base64(datos: &[u8]) -> String {
    const TABLA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b0 = trozo[0];
        let b1 = trozo.get(1).copied().unwrap_or(0);
        let b2 = trozo.get(2).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(char::from(TABLA[((n >> 18) & 0x3f) as usize]));
        out.push(char::from(TABLA[((n >> 12) & 0x3f) as usize]));
        out.push(if trozo.len() > 1 { char::from(TABLA[((n >> 6) & 0x3f) as usize]) } else { '=' });
        out.push(if trozo.len() > 2 { char::from(TABLA[(n & 0x3f) as usize]) } else { '=' });
    }
    out
}

fn es_archivo_letra(nombre: &str) -> bool {
    let Some((_, ext)) = nombre.rsplit_once('.') else {
        return false;
    };
    ext.eq_ignore_ascii_case("ttf")
        || ext.eq_ignore_ascii_case("otf")
        || ext.eq_ignore_ascii_case("ttc")
        || ext.eq_ignore_ascii_case("otc")
}

/// Deshace las entidades XML habituales y numéricas en nombres de familia dentro del `.pptx`.
pub fn desescapar_xml(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(pos) = resto.find('&') {
        out.push_str(&resto[..pos]);
        let tras = &resto[pos + 1..];
        let Some(fin) = tras.find(';') else {
            out.push_str(&resto[pos..]);
            return out;
        };
        let ent = &tras[..fin];
        let reemplazo = if let Some(num) = ent.strip_prefix('#') {
            let codigo = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                (!hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                    .then(|| u32::from_str_radix(hex, 16).ok())
                    .flatten()
            } else {
                (!num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| num.parse::<u32>().ok())
                    .flatten()
            };
            codigo.and_then(char::from_u32)
        } else {
            match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => None,
            }
        };
        if let Some(c) = reemplazo {
            out.push(c);
        } else {
            out.push('&');
            out.push_str(ent);
            out.push(';');
        }
        resto = &tras[fin + 1..];
    }
    out.push_str(resto);
    out
}

// ---- Letras que usa un .pptx ----

fn es_xml_estilo_o_diapositiva(nombre: &str) -> bool {
    for prefijo in ["ppt/slides/", "ppt/slideLayouts/", "ppt/slideMasters/", "ppt/theme/"] {
        if let Some(resto) = nombre.strip_prefix(prefijo) {
            return !resto.contains('/') && resto.len() > 4 && resto.ends_with(".xml");
        }
    }
    false
}

fn es_parte_letras(nombre: &str) -> bool {
    nombre == "ppt/presentation.xml"
        || nombre == "ppt/_rels/presentation.xml.rels"
        || nombre.strip_prefix("ppt/fonts/").is_some_and(|r| !r.is_empty() && !r.contains('/'))
        || es_xml_estilo_o_diapositiva(nombre)
}

fn es_limite_ident(b: Option<u8>) -> bool {
    b.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == b'_'))
}

fn extraer_atributo<'a>(etiqueta: &'a str, nombre: &str) -> Option<&'a str> {
    let bytes = etiqueta.as_bytes();
    let mut desde = 0;
    while let Some(rel) = etiqueta[desde..].find(nombre) {
        let pos = desde + rel;
        let antes_ok = pos == 0 || es_limite_ident(bytes.get(pos - 1).copied());
        let tras = pos + nombre.len();
        if antes_ok && etiqueta[tras..].starts_with("=\"") {
            let inicio = tras + 2;
            let fin = etiqueta[inicio..].find('"')?;
            return Some(&etiqueta[inicio..inicio + fin]);
        }
        desde = pos + 1;
    }
    None
}

fn agregar_familia(destino: &mut BTreeMap<String, String>, cruda: &str) {
    let limpia = desescapar_xml(cruda).trim().to_string();
    if !limpia.is_empty() && !limpia.starts_with('+') {
        destino.insert(limpia.to_lowercase(), limpia);
    }
}

fn extraer_typefaces_xml(xml: &str, destino: &mut BTreeMap<String, String>) {
    let bytes = xml.as_bytes();
    let mut desde = 0;
    while let Some(rel) = xml[desde..].find("<a:") {
        let pos = desde + rel;
        let tras_pref = pos + 3;
        let mut largo_nombre = None;
        for etq in ["latin", "sym", "buFont"] {
            if xml[tras_pref..].starts_with(etq)
                && es_limite_ident(bytes.get(tras_pref + etq.len()).copied())
            {
                largo_nombre = Some(etq.len());
                break;
            }
        }
        if let Some(ln) = largo_nombre {
            let cuerpo_inicio = tras_pref + ln;
            if let Some(cierre) = xml[cuerpo_inicio..].find('>') {
                let etiqueta = &xml[cuerpo_inicio..cuerpo_inicio + cierre];
                if let Some(tipo) = extraer_atributo(etiqueta, "typeface") {
                    agregar_familia(destino, tipo);
                }
                desde = cuerpo_inicio + cierre + 1;
                continue;
            }
        }
        desde = tras_pref;
    }
}

fn extraer_relaciones(xml: &str) -> HashMap<String, String> {
    let mut rels = HashMap::new();
    let bytes = xml.as_bytes();
    let mut desde = 0;
    while let Some(rel) = xml[desde..].find("<Relationship") {
        let pos = desde + rel;
        let tras = pos + "<Relationship".len();
        if es_limite_ident(bytes.get(tras).copied()) {
            if let Some(cierre) = xml[tras..].find('>') {
                let etiqueta = &xml[tras..tras + cierre];
                if let (Some(id), Some(target)) = (
                    extraer_atributo(etiqueta, "Id").filter(|s| !s.is_empty()),
                    extraer_atributo(etiqueta, "Target").filter(|s| !s.is_empty()),
                ) {
                    rels.insert(id.to_string(), format!("ppt/{target}"));
                }
                desde = tras + cierre + 1;
                continue;
            }
        }
        desde = tras;
    }
    rels
}

fn extraer_rids(bloque: &str) -> Vec<&str> {
    let mut ids = Vec::new();
    let bytes = bloque.as_bytes();
    let mut desde = 0;
    while let Some(rel) = bloque[desde..].find("r:id=\"") {
        let pos = desde + rel;
        let antes_ok = pos == 0 || es_limite_ident(bytes.get(pos - 1).copied());
        let inicio = pos + "r:id=\"".len();
        if antes_ok {
            if let Some(fin) = bloque[inicio..].find('"') {
                let valor = &bloque[inicio..inicio + fin];
                if !valor.is_empty() {
                    ids.push(valor);
                }
                desde = inicio + fin + 1;
                continue;
            }
        }
        desde = inicio;
    }
    ids
}

fn extraer_font_incrustada(bloque: &str) -> Option<&str> {
    let bytes = bloque.as_bytes();
    let mut desde = 0;
    while let Some(rel) = bloque[desde..].find("<p:font") {
        let pos = desde + rel;
        let tras = pos + "<p:font".len();
        if es_limite_ident(bytes.get(tras).copied()) {
            let cierre = bloque[tras..].find('>')?;
            return extraer_atributo(&bloque[tras..tras + cierre], "typeface");
        }
        desde = tras;
    }
    None
}

fn eot_sin_comprimir(datos: &[u8]) -> bool {
    // Marca 4 en el byte 12 (MicroType Express): las miniaturas de DeckCraft original no la leen.
    datos.len() > 16 && (u32::from_le_bytes([datos[12], datos[13], datos[14], datos[15]]) & 4) == 0
}

fn extraer_incrustadas(
    xml: &str,
    rels: &HashMap<String, String>,
    partes: &HashMap<String, Vec<u8>>,
    destino: &mut BTreeMap<String, String>,
) {
    let mut desde = 0;
    while let Some(rel) = xml[desde..].find("<p:embeddedFont") {
        let pos = desde + rel;
        let tras = pos + "<p:embeddedFont".len();
        let siguiente = xml.as_bytes().get(tras).copied();
        if matches!(siguiente, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r')) {
            if let Some(inicio_bloque) = xml[tras..].find('>') {
                let contenido = tras + inicio_bloque + 1;
                if let Some(fin_bloque) = xml[contenido..].find("</p:embeddedFont>") {
                    let bloque = &xml[contenido..contenido + fin_bloque];
                    let rids = extraer_rids(bloque);
                    let todas_validas = !rids.is_empty()
                        && rids.iter().all(|id| {
                            rels.get(*id)
                                .and_then(|ruta| partes.get(ruta))
                                .is_some_and(|datos| eot_sin_comprimir(datos))
                        });
                    if todas_validas {
                        if let Some(tipo) = extraer_font_incrustada(bloque) {
                            agregar_familia(destino, tipo);
                        }
                    }
                    desde = contenido + fin_bloque + "</p:embeddedFont>".len();
                    continue;
                }
            }
        }
        desde = tras;
    }
}

/// Letras que usa una presentación (tema, diapositivas, diseños y patrones) y las incrustadas sin comprimir.
pub fn letras_presentacion(archivo: &Path) -> Result<LetrasPresentacion, String> {
    let partes = leer_zip(archivo, es_parte_letras)?;
    let mut nombres_ordenados: Vec<&String> = partes.keys().collect();
    nombres_ordenados.sort();
    let mut usadas = BTreeMap::new();
    for nombre in nombres_ordenados {
        if !es_xml_estilo_o_diapositiva(nombre) {
            continue;
        }
        if let Some(datos) = partes.get(nombre) {
            extraer_typefaces_xml(&String::from_utf8_lossy(datos), &mut usadas);
        }
    }
    let rels = partes
        .get("ppt/_rels/presentation.xml.rels")
        .map(|d| extraer_relaciones(&String::from_utf8_lossy(d)))
        .unwrap_or_default();
    let mut incrustadas = BTreeMap::new();
    if let Some(pres) = partes.get("ppt/presentation.xml") {
        extraer_incrustadas(&String::from_utf8_lossy(pres), &rels, &partes, &mut incrustadas);
    }
    let mut lista_usadas: Vec<String> = usadas.into_values().collect();
    lista_usadas.sort();
    let mut lista_incrustadas: Vec<String> = incrustadas.into_values().collect();
    lista_incrustadas.sort();
    Ok(LetrasPresentacion { usadas: lista_usadas, incrustadas: lista_incrustadas })
}

// ---- Nombres de familia desde la tabla `name` ----

fn leer_en<R: Read + Seek>(r: &mut R, tamano: u64, desde: u64, largo: usize) -> Option<Vec<u8>> {
    if desde.checked_add(largo as u64).is_none_or(|fin| fin > tamano) {
        return None;
    }
    r.seek(SeekFrom::Start(desde)).ok()?;
    let mut buf = vec![0u8; largo];
    r.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn leer_u16_be(datos: &[u8], i: usize) -> Option<u16> {
    let b: [u8; 2] = datos.get(i..i + 2)?.try_into().ok()?;
    Some(u16::from_be_bytes(b))
}

fn leer_u32_be(datos: &[u8], i: usize) -> Option<u32> {
    let b: [u8; 4] = datos.get(i..i + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(b))
}

fn nombres_letra_de_lector<R: Read + Seek>(r: &mut R, tamano: u64) -> Vec<String> {
    let Some(cabeza) = leer_en(r, tamano, 0, 12) else {
        return Vec::new();
    };
    let inicios: Vec<u64> = if &cabeza[0..4] == b"ttcf" {
        let total = leer_u32_be(&cabeza, 8).unwrap_or(0).min(64) as usize;
        match leer_en(r, tamano, 12, 4 * total) {
            Some(lista) => lista.as_chunks::<4>().0.iter().map(|c| u64::from(u32::from_be_bytes(*c))).collect(),
            None => Vec::new(),
        }
    } else {
        vec![0]
    };

    let mut nombres = Vec::new();
    let mut vistos = HashSet::new();
    for inicio in inicios {
        let Some(pos_cuenta) = inicio.checked_add(4) else { continue };
        let Some(cuenta_bytes) = leer_en(r, tamano, pos_cuenta, 2) else { continue };
        let cuenta = usize::from(leer_u16_be(&cuenta_bytes, 0).unwrap_or(0));
        let Some(pos_tablas) = inicio.checked_add(12) else { continue };
        let Some(tablas) = leer_en(r, tamano, pos_tablas, cuenta.saturating_mul(16)) else {
            continue;
        };
        let mut entrada_name = None;
        for i in 0..cuenta {
            let at = i * 16;
            if tablas.get(at..at + 4) == Some(b"name".as_slice()) {
                entrada_name = Some(at);
                break;
            }
        }
        let Some(idx) = entrada_name else { continue };
        let tabla_off = u64::from(leer_u32_be(&tablas, idx + 8).unwrap_or(0));
        let tabla_len = leer_u32_be(&tablas, idx + 12).unwrap_or(0).min(256 * 1024) as usize;
        if tabla_len < 6 {
            continue;
        }
        let Some(tabla) = leer_en(r, tamano, tabla_off, tabla_len) else { continue };
        let num_reg = usize::from(leer_u16_be(&tabla, 2).unwrap_or(0));
        let cadenas = usize::from(leer_u16_be(&tabla, 4).unwrap_or(0));
        for i in 0..num_reg {
            let at = 6 + i * 12;
            if at + 12 > tabla.len() {
                break;
            }
            let plataforma = leer_u16_be(&tabla, at).unwrap_or(0);
            let id = leer_u16_be(&tabla, at + 6).unwrap_or(0);
            let largo = usize::from(leer_u16_be(&tabla, at + 8).unwrap_or(0));
            let offset = usize::from(leer_u16_be(&tabla, at + 10).unwrap_or(0));
            if id != 1 && id != 16 {
                continue;
            }
            let Some(cad_ini) = cadenas.checked_add(offset) else { continue };
            let Some(cad_fin) = cad_ini.checked_add(largo) else { continue };
            let Some(tramo) = tabla.get(cad_ini..cad_fin) else { continue };
            // Windows y Unicode, en UTF-16 big-endian; Mac, en una letra por byte.
            let texto = if plataforma == 1 {
                tramo.iter().map(|&b| char::from(b)).collect::<String>()
            } else {
                let (pares, resto) = tramo.as_chunks::<2>();
                if !resto.is_empty() {
                    continue;
                }
                let u16s: Vec<u16> = pares.iter().map(|p| u16::from_be_bytes(*p)).collect();
                String::from_utf16_lossy(&u16s)
            };
            let limpio = texto.trim();
            if !limpio.is_empty() {
                let baja = limpio.to_lowercase();
                if vistos.insert(baja.clone()) {
                    nombres.push(baja);
                }
            }
        }
    }
    nombres
}

/// Los nombres de familia (tabla `name`, registros 1 y 16) de un archivo `.ttf`, `.otf`, `.ttc` u `.otc`.
pub fn nombres_letra(archivo: &Path) -> Vec<String> {
    let Ok(mut f) = File::open(archivo) else {
        return Vec::new();
    };
    let Ok(tamano) = f.metadata().map(|m| m.len()) else {
        return Vec::new();
    };
    nombres_letra_de_lector(&mut f, tamano)
}

pub fn nombres_letra_bytes(datos: &[u8]) -> Vec<String> {
    let mut cursor = Cursor::new(datos);
    nombres_letra_de_lector(&mut cursor, datos.len() as u64)
}

// ---- Carpetas del sistema, índice en caché y Office en Mac ----

fn plataforma_actual() -> PlataformaLetras {
    if cfg!(windows) {
        PlataformaLetras::Windows
    } else if cfg!(target_os = "macos") {
        PlataformaLetras::Mac
    } else {
        PlataformaLetras::Otro
    }
}

#[cfg(windows)]
fn carpeta_usuario_actual() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let disco = std::env::var("HOMEDRIVE").ok()?;
            let ruta = std::env::var("HOMEPATH").ok()?;
            (!disco.is_empty() && !ruta.is_empty()).then(|| PathBuf::from(format!("{disco}{ruta}")))
        })
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn carpeta_usuario_actual() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_default()
}

pub fn carpetas_letras_para(plataforma: PlataformaLetras, ent: &EntornoLetras<'_>) -> Vec<PathBuf> {
    if let Some(prueba) = ent.manna_letras.filter(|p| !p.as_os_str().is_empty()) {
        return vec![prueba.to_path_buf()];
    }
    match plataforma {
        PlataformaLetras::Windows => {
            let local = ent
                .local_appdata
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| ent.home.join("AppData").join("Local"), Path::to_path_buf);
            let windir = ent
                .windir
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| PathBuf::from(r"C:\Windows"), Path::to_path_buf);
            vec![
                windir.join("Fonts"),
                local.join("Microsoft").join("Windows").join("Fonts"),
                local.join("Microsoft").join("FontCache").join("4").join("CloudFonts"),
            ]
        }
        PlataformaLetras::Mac => vec![
            PathBuf::from("/System/Library/Fonts"),
            PathBuf::from("/Library/Fonts"),
            ent.home.join("Library").join("Fonts"),
            ent.home
                .join("Library")
                .join("Group Containers")
                .join("UBF8T346G9.Office")
                .join("FontCache")
                .join("4")
                .join("CloudFonts"),
            PathBuf::from("/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts"),
            PathBuf::from("/Applications/Microsoft Word.app/Contents/Resources/DFonts"),
            PathBuf::from("/Applications/Microsoft Excel.app/Contents/Resources/DFonts"),
        ],
        PlataformaLetras::Otro => vec![
            PathBuf::from("/usr/share/fonts"),
            PathBuf::from("/usr/local/share/fonts"),
            ent.home.join(".fonts"),
            ent.home.join(".local").join("share").join("fonts"),
        ],
    }
}

pub fn carpeta_letras_usuario_para(plataforma: PlataformaLetras, ent: &EntornoLetras<'_>) -> PathBuf {
    if let Some(prueba) = ent.manna_letras.filter(|p| !p.as_os_str().is_empty()) {
        return prueba.to_path_buf();
    }
    match plataforma {
        PlataformaLetras::Windows => {
            let local = ent
                .local_appdata
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| ent.home.join("AppData").join("Local"), Path::to_path_buf);
            local.join("Microsoft").join("Windows").join("Fonts")
        }
        PlataformaLetras::Mac => ent.home.join("Library").join("Fonts"),
        PlataformaLetras::Otro => ent.home.join(".local").join("share").join("fonts"),
    }
}

pub fn carpetas_letras() -> Vec<PathBuf> {
    let manna = std::env::var_os("MANNA_LETRAS").filter(|v| !v.is_empty()).map(PathBuf::from);
    let windir = std::env::var_os("WINDIR").filter(|v| !v.is_empty()).map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = carpeta_usuario_actual();
    let ent = EntornoLetras {
        manna_letras: manna.as_deref(),
        windir: windir.as_deref(),
        local_appdata: local.as_deref(),
        home: &home,
    };
    carpetas_letras_para(plataforma_actual(), &ent)
}

pub fn carpeta_letras_usuario() -> PathBuf {
    let manna = std::env::var_os("MANNA_LETRAS").filter(|v| !v.is_empty()).map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = carpeta_usuario_actual();
    let ent = EntornoLetras {
        manna_letras: manna.as_deref(),
        windir: None,
        local_appdata: local.as_deref(),
        home: &home,
    };
    carpeta_letras_usuario_para(plataforma_actual(), &ent)
}

fn archivos_de_letras(dir: &Path, profundidad: u8, salida: &mut Vec<PathBuf>, bloqueadas: &mut Vec<PathBuf>) {
    let entradas = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(err) => {
            if err.kind() == io::ErrorKind::PermissionDenied {
                bloqueadas.push(dir.to_path_buf());
            }
            return;
        }
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if entrada.file_type().is_ok_and(|t| t.is_dir()) {
            if profundidad > 0 {
                archivos_de_letras(&ruta, profundidad - 1, salida, bloqueadas);
            }
        } else if entrada.file_name().to_str().is_some_and(es_archivo_letra) {
            salida.push(ruta);
        }
    }
}

fn indexar_carpetas(dirs: &[PathBuf]) -> (IndiceLetras, Vec<PathBuf>) {
    let mut archivos = Vec::new();
    let mut bloqueadas = Vec::new();
    for dir in dirs {
        archivos_de_letras(dir, 3, &mut archivos, &mut bloqueadas);
    }
    let mut indice: IndiceLetras = HashMap::new();
    for archivo in archivos {
        for nombre in nombres_letra(&archivo) {
            indice.entry(mismo_nombre(&nombre)).or_default().push(archivo.clone());
        }
    }
    (indice, bloqueadas)
}

struct CacheLetras {
    sello: Option<Vec<(PathBuf, u128)>>,
    indice: Arc<IndiceLetras>,
    bloqueadas: Vec<PathBuf>,
}

fn cache() -> &'static Mutex<CacheLetras> {
    static CACHE: OnceLock<Mutex<CacheLetras>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(CacheLetras {
            sello: None,
            indice: Arc::new(HashMap::new()),
            bloqueadas: Vec::new(),
        })
    })
}

fn sello_carpetas(dirs: &[PathBuf]) -> Vec<(PathBuf, u128)> {
    dirs.iter()
        .map(|d| {
            let ms = fs::metadata(d)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |dur| dur.as_nanos());
            (d.clone(), ms)
        })
        .collect()
}

pub fn invalidar_cache() {
    bloquear(cache()).sello = None;
}

pub fn letras_instaladas_en(dirs: &[PathBuf]) -> Arc<IndiceLetras> {
    let sello = sello_carpetas(dirs);
    {
        let c = bloquear(cache());
        if c.sello.as_ref() == Some(&sello) {
            return Arc::clone(&c.indice);
        }
    }
    let (indice, bloqueadas) = indexar_carpetas(dirs);
    let indice = Arc::new(indice);
    let mut c = bloquear(cache());
    c.sello = Some(sello);
    c.indice = Arc::clone(&indice);
    c.bloqueadas = bloqueadas;
    indice
}

pub fn letras_instaladas() -> Arc<IndiceLetras> {
    letras_instaladas_en(&carpetas_letras())
}

/// Si el sistema no dejó leer las letras que baja Office (en Mac, sin permiso).
pub fn office_bloqueado() -> bool {
    bloquear(cache()).bloqueadas.iter().any(|dir| {
        let texto = dir.to_string_lossy().to_ascii_lowercase();
        texto.contains("ubf8t346g9.office") || texto.contains("fontcache")
    })
}

/// Carpeta de una letra que Office bajó en Mac; solo vale una subcarpeta directa de `CloudFonts`.
pub fn carpeta_office(familia: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if !nombre_archivo_seguro(familia) {
        return None;
    }
    let cloud = dirs
        .iter()
        .find(|dir| dir.to_string_lossy().contains("UBF8T346G9.Office"))?;
    let carpeta = cloud.join(familia);
    (carpeta.parent() == Some(cloud.as_path()) && fs::metadata(&carpeta).is_ok_and(|m| m.is_dir()))
        .then_some(carpeta)
}

#[cfg(target_os = "macos")]
pub fn mostrar_en_finder(carpetas: &[PathBuf]) {
    programas::abrir_en_finder(carpetas);
}

#[cfg(not(target_os = "macos"))]
pub fn mostrar_en_finder(_carpetas: &[PathBuf]) {}

/// Archivos instalados necesarios para la presentación, las letras que faltan y las vistas con gemela.
pub fn letras_para(archivo: &Path, indice: &IndiceLetras) -> Result<LetrasPara, String> {
    let info = letras_presentacion(archivo)?;
    let dentro: HashSet<String> = info.incrustadas.iter().map(|n| mismo_nombre(n)).collect();
    let ausentes: Vec<String> = info
        .usadas
        .iter()
        .filter(|nombre| {
            let clave = mismo_nombre(nombre);
            !indice.contains_key(&clave) && !dentro.contains(&clave) && !no_es_letra(nombre)
        })
        .cloned()
        .collect();
    let mut reemplazadas = Vec::new();
    let mut faltantes = Vec::new();
    for nombre in ausentes {
        if let Some(par) = gemela(&nombre) {
            reemplazadas.push(Reemplazada { name: nombre, como: par.to_string() });
        } else {
            faltantes.push(nombre);
        }
    }

    let mut rutas_unicas = Vec::new();
    let mut vistas_ruta = HashSet::new();
    for nombre in info.usadas.iter().map(String::as_str).chain(reemplazadas.iter().map(|r| r.como.as_str())) {
        if let Some(lista) = indice.get(&mismo_nombre(nombre)) {
            for ruta in lista {
                if vistas_ruta.insert(ruta.clone()) {
                    rutas_unicas.push(ruta.clone());
                }
            }
        }
    }

    let mut archivos = Vec::new();
    let mut vistos = HashSet::new();
    let mut total = 0u64;
    for ruta in rutas_unicas {
        let tam = fs::metadata(&ruta).map(|m| m.len()).unwrap_or(0);
        let base = ruta
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let clave = format!("{base}:{tam}");
        if tam == 0 || tam > MAX_FONT as u64 || total.saturating_add(tam) > MAX_TOTAL || !vistos.insert(clave) {
            continue;
        }
        total += tam;
        archivos.push(ruta);
    }

    Ok(LetrasPara { archivos, faltantes, reemplazadas })
}

// ---- Descarga de repositorios libres e instalación ----

fn codificar_componente_uri(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    for b in texto.as_bytes() {
        let segura = b.is_ascii_alphanumeric()
            || matches!(*b, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')');
        if segura {
            out.push(char::from(*b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Posibles nombres de carpeta en Fontsource y Font Squirrel («ChunkFive» → `chunk-five`, `chunkfive`).
pub fn slugs(familia: &str) -> Vec<String> {
    let mut separada = String::with_capacity(familia.len() + 4);
    let mut prev: Option<char> = None;
    for c in familia.chars() {
        if prev.is_some_and(|p| p.is_ascii_lowercase()) && c.is_ascii_uppercase() {
            separada.push(' ');
        }
        separada.push(c);
        prev = Some(c);
    }
    let mut salida = Vec::new();
    let mut vistos = HashSet::new();
    for variante in [separada.as_str(), familia] {
        let baja = variante.to_lowercase();
        let mut palabras = Vec::new();
        let mut actual = String::new();
        for c in baja.chars() {
            if c.is_ascii_alphanumeric() {
                actual.push(c);
            } else if !actual.is_empty() {
                palabras.push(std::mem::take(&mut actual));
            }
        }
        if !actual.is_empty() {
            palabras.push(actual);
        }
        if palabras.is_empty() {
            continue;
        }
        for candidato in [palabras.join("-"), palabras.join("")] {
            if !candidato.is_empty() && vistos.insert(candidato.clone()) {
                salida.push(candidato);
            }
        }
    }
    salida
}

fn origen_de(url_prueba: Option<&str>, real: &str) -> Option<String> {
    match url_prueba {
        Some(test) => Url::parse(test).ok().map(|u| u.origin().ascii_serialization()),
        None => Some(real.to_string()),
    }
}

fn url_en_repositorio(url_prueba: Option<&str>, real: &str, parte: &str) -> String {
    match url_prueba {
        Some(test) => format!("{}/{parte}", test.trim_end_matches('/')),
        None => real.to_string(),
    }
}

pub fn url_permitida(url: &str, origen_permitido: &str) -> bool {
    if !url.strip_prefix(origen_permitido).is_some_and(|r| r.starts_with('/')) {
        return false;
    }
    Url::parse(url).is_ok_and(|u| u.origin().ascii_serialization() == origen_permitido)
}

fn extraer_url_css(bloque: &str) -> Option<&str> {
    let mut desde = 0;
    while let Some(rel) = bloque[desde..].find("url(") {
        let inicio = desde + rel + 4;
        let resto = &bloque[inicio..];
        let fin = resto
            .find(|c: char| c == ')' || c.is_ascii_whitespace())
            .unwrap_or(resto.len());
        let candidata = &resto[..fin];
        if candidata.starts_with("https://") || candidata.starts_with("http://") {
            return Some(candidata);
        }
        desde = inicio;
    }
    None
}

fn tiene_propiedad_css(bloque: &str, propiedad: &str, valor: &str) -> bool {
    let mut desde = 0;
    while let Some(rel) = bloque[desde..].find(propiedad) {
        let tras = bloque[desde + rel + propiedad.len()..].trim_start();
        if tras.starts_with(valor) {
            return true;
        }
        desde += rel + propiedad.len();
    }
    false
}

/// Extrae `(nombre_archivo, url)` válidos del CSS2 de Google Fonts, rechazando otros orígenes.
pub fn parsear_css_google(css: &str, familia: &str, origen_permitido: &str) -> Vec<(String, String)> {
    let base = compacto(familia);
    let mut salida = Vec::new();
    for bloque in css.split("@font-face").skip(1) {
        let Some(url) = extraer_url_css(bloque) else { continue };
        if !url_permitida(url, origen_permitido) {
            continue;
        }
        let negrita = tiene_propiedad_css(bloque, "font-weight:", "700");
        let cursiva = tiene_propiedad_css(bloque, "font-style:", "italic");
        let estilo = match (negrita, cursiva) {
            (true, true) => "BoldItalic",
            (true, false) => "Bold",
            (false, true) => "Italic",
            (false, false) => "Regular",
        };
        salida.push((format!("{base}-{estilo}.ttf"), url.to_string()));
    }
    salida
}

/// Extrae `(nombre_archivo, url)` del juego `latin` en Fontsource, rechazando otros orígenes.
pub fn parsear_fontsource(json: &Value, familia: &str, origen_permitido: &str) -> Vec<(String, String)> {
    let base = compacto(familia);
    let mut salida = Vec::new();
    let Some(variantes) = json["variants"].as_object() else {
        return salida;
    };
    for (peso, estilos) in variantes {
        let peso_limpio = compacto(peso);
        if peso_limpio.is_empty() {
            continue;
        }
        let Some(mapa_estilos) = estilos.as_object() else { continue };
        for (estilo, juegos) in mapa_estilos {
            // El juego «latin» basta para el español; con más, Windows vería dos letras con el mismo nombre.
            let Some(url) = juegos["latin"]["url"]["ttf"].as_str() else { continue };
            if !url_permitida(url, origen_permitido) {
                continue;
            }
            let sufijo = if estilo == "italic" { "Italic" } else { "" };
            salida.push((format!("{base}-{peso_limpio}{sufijo}.ttf"), url.to_string()));
        }
    }
    salida
}

fn pedir_url(url: &str, limite: usize, permitir_http_local: bool) -> Result<programas::RespuestaHttp, String> {
    programas::consultar_http(url, limite, SEGUNDOS_HTTP, permitir_http_local)
        .map_err(|_| OFFLINE.to_string())
}

fn descargar_bytes(url: &str, limite: usize, permitir_http_local: bool) -> Result<Vec<u8>, String> {
    let res = pedir_url(url, limite, permitir_http_local)?;
    if (200..=299).contains(&res.estado) && !res.excedido && res.cuerpo.len() <= limite {
        Ok(res.cuerpo)
    } else {
        Ok(Vec::new())
    }
}

fn fuente_google(familia: &str, prueba: Option<&str>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let local = prueba.is_some();
    let Some(origen) = origen_de(prueba, "https://fonts.gstatic.com") else {
        return Ok(Vec::new());
    };
    let url = format!(
        "{}/css2?family={}:ital,wght@0,400;0,700;1,400;1,700",
        url_en_repositorio(prueba, "https://fonts.googleapis.com", "google"),
        codificar_componente_uri(familia)
    );
    let res = pedir_url(&url, CONSULTA_LIMIT, local)?;
    if res.estado == 400 {
        return Ok(Vec::new());
    }
    if !(200..=299).contains(&res.estado) {
        return Err(format!("Google Fonts no contesta ahora (respuesta {}).", res.estado));
    }
    if res.excedido {
        return Ok(Vec::new());
    }
    let css = String::from_utf8_lossy(&res.cuerpo);
    let mut archivos = Vec::new();
    for (nombre, enlace) in parsear_css_google(&css, familia, &origen) {
        let datos = descargar_bytes(&enlace, MAX_FONT, local)?;
        archivos.push((nombre, datos));
    }
    Ok(archivos)
}

fn fuente_fontsource(familia: &str, prueba: Option<&str>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let local = prueba.is_some();
    let Some(origen) = origen_de(prueba, "https://cdn.jsdelivr.net") else {
        return Ok(Vec::new());
    };
    let base = url_en_repositorio(prueba, "https://api.fontsource.org/v1/fonts", "fontsource");
    for slug in slugs(familia) {
        let res = pedir_url(&format!("{base}/{slug}"), CONSULTA_LIMIT, local)?;
        if !(200..=299).contains(&res.estado) || res.excedido {
            continue;
        }
        let Ok(json) = serde_json::from_slice::<Value>(&res.cuerpo) else { continue };
        let mut archivos = Vec::new();
        for (nombre, enlace) in parsear_fontsource(&json, familia, &origen) {
            let datos = descargar_bytes(&enlace, MAX_FONT, local)?;
            archivos.push((nombre, datos));
        }
        if !archivos.is_empty() {
            return Ok(archivos);
        }
    }
    Ok(Vec::new())
}

struct LimpiarCarpeta(PathBuf);

impl Drop for LimpiarCarpeta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fuente_squirrel(familia: &str, prueba: Option<&str>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let local = prueba.is_some();
    let base = url_en_repositorio(prueba, "https://www.fontsquirrel.com", "fontsquirrel");
    for slug in slugs(familia) {
        let info = pedir_url(&format!("{base}/api/familyinfo/{slug}"), CONSULTA_LIMIT, local)?;
        let lista = if (200..=299).contains(&info.estado) && !info.excedido {
            serde_json::from_slice::<Value>(&info.cuerpo).ok()
        } else {
            None
        };
        if !lista.as_ref().and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
            continue;
        }
        let paquete = descargar_bytes(&format!("{base}/fonts/download/{slug}"), ZIP_LIMIT, local)?;
        if paquete.is_empty() {
            continue;
        }
        let trabajo = std::env::temp_dir().join(format!("manna-letras-{}", azar_hex(6)));
        let _limpiar = LimpiarCarpeta(trabajo.clone());
        if fs::create_dir_all(&trabajo).is_err() {
            return Ok(Vec::new());
        }
        let zip_ruta = trabajo.join("letras.zip");
        if fs::write(&zip_ruta, &paquete).is_err() {
            return Ok(Vec::new());
        }
        let Ok(partes) = leer_zip(&zip_ruta, |nombre| es_archivo_letra(nombre) && !nombre.contains("__MACOSX")) else {
            return Ok(Vec::new());
        };
        let mut archivos: Vec<(String, Vec<u8>)> = partes
            .into_iter()
            .filter_map(|(nombre, datos)| {
                let base = nombre.rsplit(['/', '\\']).next().unwrap_or("").to_string();
                nombre_archivo_seguro(&base).then_some((base, datos))
            })
            .collect();
        archivos.sort_by(|a, b| a.0.cmp(&b.0));
        return Ok(archivos);
    }
    Ok(Vec::new())
}

#[cfg(windows)]
fn registrar_en_sistema(destino: &Path) {
    if std::env::var_os("MANNA_LETRAS").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let Some(stem) = destino.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    programas::registrar_letra_windows(&format!("{stem} (TrueType)"), destino);
}

#[cfg(not(windows))]
fn registrar_en_sistema(_destino: &Path) {}

/// Valida cada archivo candidato (es letra, tope, mismo nombre interno y ruta segura) y lo guarda en `dir`.
pub fn guardar_candidatos_letra(
    familia: &str,
    candidatos: Vec<(String, Vec<u8>)>,
    dir: &Path,
    registrar: bool,
) -> Vec<PathBuf> {
    let objetivo = mismo_nombre(familia);
    let mut guardados = Vec::new();
    for (nombre, datos) in candidatos {
        if !es_letra(&datos) || datos.len() > MAX_FONT {
            continue;
        }
        // Con otro nombre dentro (otra familia del mismo paquete) no la encontraría nadie.
        if !nombres_letra_bytes(&datos).iter().any(|n| mismo_nombre(n) == objetivo) {
            continue;
        }
        if !nombre_archivo_seguro(&nombre) {
            continue;
        }
        let destino = dir.join(&nombre);
        if destino.parent() != Some(dir) {
            continue;
        }
        if fs::create_dir_all(dir).is_err() || fs::write(&destino, &datos).is_err() {
            continue;
        }
        if registrar {
            registrar_en_sistema(&destino);
        }
        guardados.push(destino);
    }
    guardados
}

type FuenteLetras = fn(&str, Option<&str>) -> Result<Vec<(String, Vec<u8>)>, String>;

/// Busca e instala una familia desde Google Fonts, Fontsource o Font Squirrel en `dir`.
pub fn instalar_letra(familia: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
    if compacto(familia).is_empty() {
        return Ok(Vec::new());
    }
    let prueba = std::env::var("MANNA_LETRAS_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let fuentes: [FuenteLetras; 3] = [fuente_google, fuente_fontsource, fuente_squirrel];
    let mut fallo: Option<String> = None;
    for fuente in fuentes {
        let archivos = match fuente(familia, prueba.as_deref()) {
            Ok(a) => a,
            Err(err) => {
                fallo = Some(err);
                continue;
            }
        };
        let guardados = guardar_candidatos_letra(familia, archivos, dir, true);
        if !guardados.is_empty() {
            invalidar_cache();
            return Ok(guardados);
        }
    }
    if let Some(err) = fallo {
        return Err(err);
    }
    Ok(Vec::new())
}

fn base36(mut n: u64) -> String {
    const DIGITOS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(DIGITOS[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_else(|_| "0".into())
}

fn agregar_letra_con(archivo: &Path, dir: &Path, registrar: bool) -> io::Result<Vec<String>> {
    if fs::metadata(archivo)?.len() > MAX_FONT as u64 {
        return Ok(Vec::new());
    }
    let datos = fs::read(archivo)?;
    if !es_letra(&datos) || datos.len() > MAX_FONT {
        return Ok(Vec::new());
    }
    let familias = nombres_letra_bytes(&datos);
    if familias.is_empty() {
        return Ok(Vec::new());
    }
    let ext = match datos.get(..4) {
        Some([b'O', b'T', b'T', b'O']) => ".otf",
        Some([b't', b't', b'c', b'f']) => ".ttc",
        _ => ".ttf",
    };
    let limpio = compacto(&familias[0]);
    let prefijo = if limpio.is_empty() { "Letra" } else { &limpio };
    let marca = base36(ahora_ms());
    let mut nombre = format!("{prefijo}-{marca}{ext}");
    if dir.join(&nombre).exists() {
        nombre = format!("{prefijo}-{marca}-{}{ext}", azar_hex(3));
    }
    if !nombre_archivo_seguro(&nombre) {
        return Ok(Vec::new());
    }
    let destino = dir.join(&nombre);
    fs::create_dir_all(dir)?;
    fs::write(&destino, &datos)?;
    if registrar {
        registrar_en_sistema(&destino);
    }
    invalidar_cache();
    Ok(familias)
}

/// Instala una letra subida manualmente por el administrador; devuelve sus familias o `[]` si no es válida.
pub fn agregar_letra(archivo: &Path, dir: &Path) -> io::Result<Vec<String>> {
    agregar_letra_con(archivo, dir, true)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json as valor;

    fn crear_ttf_minimo(familia: &str) -> Vec<u8> {
        let utf16: Vec<u8> = familia
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let mut name = vec![0u8; 18 + utf16.len()];
        let cabecera_name: [u16; 9] = [0, 1, 18, 3, 1, 0x0409, 1, utf16.len() as u16, 0];
        for (i, val) in cabecera_name.iter().enumerate() {
            name[i * 2..i * 2 + 2].copy_from_slice(&val.to_be_bytes());
        }
        name[18..].copy_from_slice(&utf16);

        let mut head = vec![0u8; 28];
        head[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        head[4..6].copy_from_slice(&1u16.to_be_bytes());
        head[12..16].copy_from_slice(b"name");
        head[20..24].copy_from_slice(&28u32.to_be_bytes());
        head[24..28].copy_from_slice(&(name.len() as u32).to_be_bytes());
        head.extend_from_slice(&name);
        head
    }

    fn armar_zip(entradas: &[(&str, &[u8])]) -> Vec<u8> {
        let mut partes = Vec::new();
        let mut central = Vec::new();
        for &(nombre, datos) in entradas {
            let offset = partes.len() as u32;
            let nb = nombre.as_bytes();
            let tam = datos.len() as u32;
            let mut local = vec![0u8; 30];
            local[0..4].copy_from_slice(&0x0403_4b50u32.to_le_bytes());
            local[4..6].copy_from_slice(&20u16.to_le_bytes());
            local[18..22].copy_from_slice(&tam.to_le_bytes());
            local[22..26].copy_from_slice(&tam.to_le_bytes());
            local[26..28].copy_from_slice(&(nb.len() as u16).to_le_bytes());
            partes.extend_from_slice(&local);
            partes.extend_from_slice(nb);
            partes.extend_from_slice(datos);

            let mut entry = vec![0u8; 46];
            entry[0..4].copy_from_slice(&0x0201_4b50u32.to_le_bytes());
            entry[4..6].copy_from_slice(&20u16.to_le_bytes());
            entry[6..8].copy_from_slice(&20u16.to_le_bytes());
            entry[20..24].copy_from_slice(&tam.to_le_bytes());
            entry[24..28].copy_from_slice(&tam.to_le_bytes());
            entry[28..30].copy_from_slice(&(nb.len() as u16).to_le_bytes());
            entry[42..46].copy_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(&entry);
            central.extend_from_slice(nb);
        }
        let cd_offset = partes.len() as u32;
        let cd_size = central.len() as u32;
        let mut fin = vec![0u8; 22];
        fin[0..4].copy_from_slice(&0x0605_4b50u32.to_le_bytes());
        fin[8..10].copy_from_slice(&(entradas.len() as u16).to_le_bytes());
        fin[10..12].copy_from_slice(&(entradas.len() as u16).to_le_bytes());
        fin[12..16].copy_from_slice(&cd_size.to_le_bytes());
        fin[16..20].copy_from_slice(&cd_offset.to_le_bytes());
        partes.extend_from_slice(&central);
        partes.extend_from_slice(&fin);
        partes
    }

    fn crear_eot(comprimida: bool) -> Vec<u8> {
        let mut b = vec![0u8; 82];
        b[8..12].copy_from_slice(&0x0002_0001u32.to_le_bytes());
        b[12..16].copy_from_slice(&(if comprimida { 4u32 } else { 0u32 }).to_le_bytes());
        b[34..36].copy_from_slice(&0x504cu16.to_le_bytes());
        b
    }

    fn dir_prueba(etiqueta: &str) -> (PathBuf, LimpiarCarpeta) {
        let dir = std::env::temp_dir().join(format!("manna-letras-test-{etiqueta}-{}", azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        (dir.clone(), LimpiarCarpeta(dir))
    }

    #[test]
    fn lee_letras_de_pptx_e_incrustadas() {
        let (dir, _limpiar) = dir_prueba("pptx");
        let eot_libre = crear_eot(false);
        let eot_comp = crear_eot(true);
        let pres_xml = concat!(
            r#"<p:presentation><p:embeddedFontLst>"#,
            r#"<p:embeddedFont><p:font typeface="Letra de Dentro"/><p:regular r:id="rIdFont1"/></p:embeddedFont>"#,
            r#"<p:embeddedFont><p:font typeface="Letra Comprimida"/><p:regular r:id="rIdFont2"/></p:embeddedFont>"#,
            r#"</p:embeddedFontLst></p:presentation>"#,
        );
        let rels_xml = concat!(
            r#"<Relationships>"#,
            r#"<Relationship Id="rIdFont1" Type="font" Target="fonts/font1.fntdata"/>"#,
            r#"<Relationship Id="rIdFont2" Type="font" Target="fonts/font2.fntdata"/>"#,
            r#"</Relationships>"#,
        );
        let theme_xml = r#"<a:theme><a:latin typeface="Arial"/><a:latin typeface="+mj-lt"/></a:theme>"#;
        let slide1 = r#"<p:sld><a:latin typeface="Letra de Prueba"/><a:sym typeface="A &amp; B"/><a:buFont typeface="Vinieta"/></p:sld>"#;
        let layout1 = r#"<p:sldLayout><a:latin typeface="Letra de Dentro"/></p:sldLayout>"#;
        let master1 = r#"<p:sldMaster><a:latin typeface="Letra Comprimida"/></p:sldMaster>"#;
        let pptx = armar_zip(&[
            ("ppt/presentation.xml", pres_xml.as_bytes()),
            ("ppt/_rels/presentation.xml.rels", rels_xml.as_bytes()),
            ("ppt/fonts/font1.fntdata", &eot_libre),
            ("ppt/fonts/font2.fntdata", &eot_comp),
            ("ppt/theme/theme1.xml", theme_xml.as_bytes()),
            ("ppt/slides/slide1.xml", slide1.as_bytes()),
            ("ppt/slideLayouts/slideLayout1.xml", layout1.as_bytes()),
            ("ppt/slideMasters/slideMaster1.xml", master1.as_bytes()),
        ]);
        let ruta = dir.join("muestra.pptx");
        fs::write(&ruta, pptx).unwrap();

        let info = letras_presentacion(&ruta).unwrap();
        assert_eq!(
            info.usadas,
            vec!["A & B", "Arial", "Letra Comprimida", "Letra de Dentro", "Letra de Prueba", "Vinieta"]
        );
        assert_eq!(info.incrustadas, vec!["Letra de Dentro"]);
    }

    // Instala de verdad en la carpeta de letras del usuario y la apunta en HKCU: solo en el Windows de GitHub, que se borra al
    // terminar (nunca en el PC de alguien), y deja todo como estaba.
    #[cfg(windows)]
    #[test]
    fn en_windows_instala_la_letra_en_el_usuario_y_la_apunta_en_el_registro() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() || std::env::var_os("MANNA_LETRAS").is_some() {
            return;
        }
        let familia = format!("Manna Prueba {}", crate::azar_hex(4));
        let dir = carpeta_letras_usuario();
        let guardadas = guardar_candidatos_letra(&familia, vec![(format!("{}.ttf", compacto(&familia)), crear_ttf_minimo(&familia))], &dir, true);
        assert_eq!(guardadas.len(), 1);
        let archivo = &guardadas[0];
        let valor_reg = format!("{} (TrueType)", archivo.file_stem().and_then(|s| s.to_str()).unwrap());
        let clave = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts";
        let consulta = std::process::Command::new("reg").args(["query", clave, "/v", &valor_reg]).output().unwrap();
        let salida = String::from_utf8_lossy(&consulta.stdout).to_string();
        invalidar_cache();
        let vista = letras_instaladas().contains_key(&mismo_nombre(&familia));
        let _ = std::process::Command::new("reg").args(["delete", clave, "/v", &valor_reg, "/f"]).output();
        let _ = fs::remove_file(archivo);
        invalidar_cache();
        assert!(archivo.starts_with(&dir) && dir.ends_with(r"Microsoft\Windows\Fonts"), "en la carpeta del usuario: {}", archivo.display());
        assert!(consulta.status.success() && salida.contains(&*archivo.to_string_lossy()), "apuntada en HKCU: {salida}");
        assert!(vista, "Manna la ve como instalada");
    }

    #[test]
    fn lee_nombre_de_familia_y_comprueba_es_letra() {
        let (dir, _limpiar) = dir_prueba("nombres");
        let ttf = crear_ttf_minimo("Letra de Prueba");
        assert!(es_letra(&ttf));
        assert!(es_letra(b"OTTO\x00\x00"));
        assert!(es_letra(b"true\x00\x00"));
        assert!(es_letra(b"ttcf\x00\x00"));
        assert!(!es_letra(b"esto no es una letra"));
        assert!(!es_letra(b"%PDF-1.7"));
        assert!(!es_letra(b""));

        let ruta = dir.join("una.ttf");
        fs::write(&ruta, &ttf).unwrap();
        assert_eq!(nombres_letra(&ruta), vec!["letra de prueba"]);

        let rota = dir.join("rota.ttf");
        fs::write(&rota, b"no es una letra").unwrap();
        assert!(nombres_letra(&rota).is_empty());

        // Colección .ttc con dos letras dentro.
        let ttf2 = crear_ttf_minimo("Segunda Familia");
        let off1 = 20u32;
        let off2 = off1 + ttf.len() as u32;
        let mut ttc = Vec::new();
        ttc.extend_from_slice(b"ttcf");
        ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        ttc.extend_from_slice(&2u32.to_be_bytes());
        ttc.extend_from_slice(&off1.to_be_bytes());
        ttc.extend_from_slice(&off2.to_be_bytes());
        let mut ttf1_ajustado = ttf.clone();
        ttf1_ajustado[20..24].copy_from_slice(&(off1 + 28).to_be_bytes());
        let mut ttf2_ajustado = ttf2.clone();
        ttf2_ajustado[20..24].copy_from_slice(&(off2 + 28).to_be_bytes());
        ttc.extend_from_slice(&ttf1_ajustado);
        ttc.extend_from_slice(&ttf2_ajustado);
        assert_eq!(nombres_letra_bytes(&ttc), vec!["letra de prueba", "segunda familia"]);
    }

    #[test]
    fn fonts_for_con_gemela_no_es_letra_e_incrustada() {
        let (dir, _limpiar) = dir_prueba("fonts-for");
        let dir_letras = dir.join("instaladas");
        fs::create_dir_all(&dir_letras).unwrap();
        fs::write(dir_letras.join("arial.ttf"), crear_ttf_minimo("Arial")).unwrap();
        // Copia idéntica (mismo nombre y tamaño en subcarpeta): debe salir una sola vez.
        fs::create_dir_all(dir_letras.join("copia")).unwrap();
        fs::write(dir_letras.join("copia").join("arial.ttf"), crear_ttf_minimo("Arial")).unwrap();

        let eot_libre = crear_eot(false);
        let pres_xml = r#"<p:presentation><p:embeddedFontLst><p:embeddedFont><p:font typeface="Incrustada"/><p:regular r:id="rIdFont1"/></p:embeddedFont></p:embeddedFontLst></p:presentation>"#;
        let rels_xml = r#"<Relationships><Relationship Id="rIdFont1" Type="font" Target="fonts/font1.fntdata"/></Relationships>"#;
        let slide1 = concat!(
            r#"<p:sld>"#,
            r#"<a:latin typeface="Helvetica"/>"#,
            r#"<a:latin typeface="system-ui"/>"#,
            r#"<a:latin typeface="ui-sans-serif"/>"#,
            r#"<a:latin typeface="Helvetica Neue"/>"#,
            r#"<a:latin typeface="Incrustada"/>"#,
            r#"</p:sld>"#,
        );
        let ruta = dir.join("web.pptx");
        fs::write(
            &ruta,
            armar_zip(&[
                ("ppt/presentation.xml", pres_xml.as_bytes()),
                ("ppt/_rels/presentation.xml.rels", rels_xml.as_bytes()),
                ("ppt/fonts/font1.fntdata", &eot_libre),
                ("ppt/slides/slide1.xml", slide1.as_bytes()),
            ]),
        )
        .unwrap();

        let (indice, _) = indexar_carpetas(std::slice::from_ref(&dir_letras));
        let res = letras_para(&ruta, &indice).unwrap();
        assert_eq!(res.faltantes, vec!["Helvetica Neue"]);
        assert_eq!(
            res.reemplazadas,
            vec![Reemplazada { name: "Helvetica".into(), como: "Arial".into() }]
        );
        let nombres: Vec<String> = res
            .archivos
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(nombres, vec!["arial.ttf"]);
    }

    #[test]
    fn rechaza_otro_sitio_otro_nombre_y_rutas_malas_al_instalar() {
        let css = concat!(
            "@font-face { font-weight: 400; font-style: normal; src: url(https://fonts.gstatic.com/s/ok.ttf); }\n",
            "@font-face { font-weight: 700; font-style: italic; src: url(https://fonts.gstatic.com/s/ok-bi.ttf); }\n",
            "@font-face { font-weight: 400; font-style: normal; src: url(https://sitio-ajeno.ejemplo/mal.ttf); }\n",
            "@font-face { font-weight: 400; font-style: normal; src: url(https://fonts.gstatic.com.ajeno.ejemplo/mal.ttf); }\n",
            "@font-face { font-weight: 400; font-style: normal; src: url(http://fonts.gstatic.com/s/inseguro.ttf); }\n",
        );
        let de_google = parsear_css_google(css, "Mi Letra", "https://fonts.gstatic.com");
        assert_eq!(
            de_google,
            vec![
                ("MiLetra-Regular.ttf".into(), "https://fonts.gstatic.com/s/ok.ttf".into()),
                ("MiLetra-BoldItalic.ttf".into(), "https://fonts.gstatic.com/s/ok-bi.ttf".into()),
            ]
        );

        let fs_json = valor!({
            "variants": {
                "400": {
                    "normal": { "latin": { "url": { "ttf": "https://cdn.jsdelivr.net/npm/a/400.ttf" } } },
                    "italic": { "latin": { "url": { "ttf": "https://otro-sitio.ejemplo/400i.ttf" } } }
                },
                "../mal": {
                    "normal": { "latin": { "url": { "ttf": "https://cdn.jsdelivr.net/npm/a/mal.ttf" } } }
                }
            }
        });
        let de_fontsource = parsear_fontsource(&fs_json, "Chunk Five", "https://cdn.jsdelivr.net");
        assert_eq!(
            de_fontsource,
            vec![
                ("ChunkFive-400.ttf".into(), "https://cdn.jsdelivr.net/npm/a/400.ttf".into()),
                ("ChunkFive-mal.ttf".into(), "https://cdn.jsdelivr.net/npm/a/mal.ttf".into()),
            ]
        );

        let (dir, _limpiar) = dir_prueba("instalar");
        let destino = dir.join("usuario");
        let guardados = guardar_candidatos_letra(
            "Chunk Five",
            vec![
                ("otra.ttf".into(), crear_ttf_minimo("Otra Familia")),
                ("no-es-letra.ttf".into(), b"texto plano".to_vec()),
                ("../escape.ttf".into(), crear_ttf_minimo("Chunk Five")),
                ("ChunkFive-400.ttf".into(), crear_ttf_minimo("ChunkFive")),
            ],
            &destino,
            false,
        );
        assert_eq!(guardados, vec![destino.join("ChunkFive-400.ttf")]);
        assert!(!destino.join("otra.ttf").exists());
        assert!(!dir.join("escape.ttf").exists());
    }

    #[test]
    fn agrega_letra_manual_carpetas_sistema_office_y_utilidades() {
        let (dir, _limpiar) = dir_prueba("manual");
        let destino = dir.join("subidas");
        let subida = dir.join("entrada");
        fs::write(&subida, crear_ttf_minimo("Letra Comercial")).unwrap();
        assert_eq!(agregar_letra_con(&subida, &destino, false).unwrap(), vec!["letra comercial"]);
        fs::write(&subida, b"esto no es una letra").unwrap();
        assert!(agregar_letra_con(&subida, &destino, false).unwrap().is_empty());
        assert_eq!(fs::read_dir(&destino).unwrap().count(), 1);

        let home_win = Path::new(r"C:\Users\Ana");
        let ent_win = EntornoLetras {
            manna_letras: None,
            windir: Some(Path::new(r"C:\Windows")),
            local_appdata: Some(Path::new(r"C:\Users\Ana\AppData\Local")),
            home: home_win,
        };
        let dirs_win = carpetas_letras_para(PlataformaLetras::Windows, &ent_win);
        assert_eq!(dirs_win.len(), 3);
        assert!(dirs_win[2].to_string_lossy().contains("CloudFonts"));
        assert!(carpeta_letras_usuario_para(PlataformaLetras::Windows, &ent_win)
            .to_string_lossy()
            .contains("Fonts"));

        let ent_prueba = EntornoLetras {
            manna_letras: Some(Path::new("/tmp/letras")),
            windir: None,
            local_appdata: None,
            home: Path::new("/Users/ana"),
        };
        assert_eq!(
            carpetas_letras_para(PlataformaLetras::Mac, &ent_prueba),
            vec![PathBuf::from("/tmp/letras")]
        );
        assert_eq!(
            carpeta_letras_usuario_para(PlataformaLetras::Mac, &ent_prueba),
            PathBuf::from("/tmp/letras")
        );

        let cloud = dir.join("UBF8T346G9.Office").join("CloudFonts");
        fs::create_dir_all(cloud.join("Jumble")).unwrap();
        fs::create_dir_all(dir.join("UBF8T346G9.Office").join("Otra")).unwrap();
        fs::write(cloud.join("archivo"), b"").unwrap();
        let dirs = vec![PathBuf::from("/Library/Fonts"), cloud.clone()];
        assert_eq!(carpeta_office("Jumble", &dirs), Some(cloud.join("Jumble")));
        for malo in ["No Esta", "archivo", "..", ".", "../Otra", "Jumble/x"] {
            assert_eq!(carpeta_office(malo, &dirs), None, "{malo}");
        }

        assert_eq!(slugs("ChunkFive"), vec!["chunk-five", "chunkfive"]);
        assert_eq!(slugs("Ostrich Sans"), vec!["ostrich-sans", "ostrichsans"]);
        assert_eq!(codificar_base64(b"foo"), "Zm9v");
        assert_eq!(codificar_base64(b"fo"), "Zm8=");
        assert_eq!(codificar_base64(b"f"), "Zg==");
        assert_eq!(codificar_base64(&[0x00, 0x01, 0x00, 0x00]), "AAEAAA==");
        assert_eq!(desescapar_xml("A &amp; &#66; &#x43;"), "A & B C");
    }
}
