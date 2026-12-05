//! Detector de citas bíblicas en texto libre (bosquejos, sermones en Word o PDF), sin modelos de lenguaje.
//!
//! 1. Gramática estricta del libro y los números.
//! 2. Comprobación contra los capítulos y versículos que existen en las biblias instaladas.
//! 3. Contexto (horas, cantidades, minúsculas, nombres de persona).
//! 4. Versículos sueltos («v. 18»), deducidos de la cita anterior o del texto principal.
//! 5. Comparación con el texto copiado junto a la cita cuando hay biblias disponibles.

use crate::canon::{libro_canon, ordinal_de, FORMAS_LIBROS};
use crate::referencia::Referencia;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Datos mínimos de las biblias instaladas que necesita el detector de citas.
pub trait FuenteCitas {
    /// Cantidad de versículos de cada capítulo de `libro` (1-66).
    fn forma(&self, libro: u32) -> Option<Vec<u32>>;

    /// Textos de cada versículo de `(libro, capitulo)` en todas las versiones instaladas
    /// (índice `versiculo - 1`). Sin textos, omite la comparación de versículos copiados.
    fn textos_versiculos(&self, _libro: u32, _capitulo: u32) -> Option<Vec<Vec<String>>> {
        None
    }

    /// Identificador de la versión instalada correspondiente a una sigla («RVR1960», «NVI»…).
    fn version_por_sigla(&self, _sigla: &str) -> Option<String> {
        None
    }
}

/// Nivel de certeza de una cita encontrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confianza {
    #[serde(rename = "segura")]
    Segura,
    #[serde(rename = "revisar")]
    Revisar,
}

/// Trozo de la línea original donde aparece la cita o el descarte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contexto {
    #[serde(rename = "before")]
    pub antes: String,
    #[serde(rename = "match")]
    pub coincidencia: String,
    #[serde(rename = "after")]
    pub despues: String,
}

fn es_falso(v: &bool) -> bool {
    !*v
}

/// Tramo de una cita detectada (capítulo entero, rango de versículos o rango de capítulos).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefCita {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "from")]
    pub desde: Option<u32>,
    #[serde(rename = "to")]
    pub hasta: Option<u32>,
    #[serde(rename = "toChapter", skip_serializing_if = "Option::is_none")]
    pub hasta_capitulo: Option<u32>,
    #[serde(rename = "open", default, skip_serializing_if = "es_falso")]
    pub abierta: bool,
    #[serde(rename = "oneChapter", default, skip_serializing_if = "es_falso")]
    pub un_capitulo: bool,
}

/// Versículos sugeridos cuando el documento cita un capítulo entero pero copia algunos versículos debajo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sugerencia {
    #[serde(rename = "from")]
    pub desde: u32,
    #[serde(rename = "to")]
    pub hasta: u32,
}

/// Cita encontrada por el detector antes de agrupar para revisión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitaDetectada {
    pub pos: usize,
    #[serde(rename = "end")]
    pub fin: usize,
    #[serde(rename = "line")]
    pub linea: usize,
    #[serde(rename = "page")]
    pub pagina: usize,
    #[serde(rename = "source")]
    pub fuente: String,
    #[serde(rename = "refs")]
    pub referencias: Vec<RefCita>,
    pub version: Option<String>,
    #[serde(rename = "main")]
    pub principal: bool,
    #[serde(rename = "side")]
    pub de_paso: bool,
    #[serde(rename = "confidence")]
    pub confianza: Confianza,
    #[serde(rename = "reasons")]
    pub motivos: Vec<String>,
    #[serde(rename = "alternative", skip_serializing_if = "Option::is_none")]
    pub alternativa: Option<Vec<RefCita>>,
    #[serde(rename = "text", skip_serializing_if = "Option::is_none")]
    pub texto: Option<String>,
    #[serde(rename = "suggest", skip_serializing_if = "Option::is_none")]
    pub sugerencia: Option<Sugerencia>,
    #[serde(rename = "context")]
    pub contexto: Contexto,
}

/// Candidato descartado por el detector, con el motivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Descartada {
    pub pos: usize,
    #[serde(rename = "line")]
    pub linea: usize,
    #[serde(rename = "page")]
    pub pagina: usize,
    #[serde(rename = "source")]
    pub fuente: String,
    #[serde(rename = "why")]
    pub motivo: String,
    #[serde(rename = "context")]
    pub contexto: Contexto,
}

/// Salida directa de [`detectar_citas`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoDeteccion {
    #[serde(rename = "found")]
    pub encontradas: Vec<CitaDetectada>,
    #[serde(rename = "dropped")]
    pub descartadas: Vec<Descartada>,
}

/// Una opción lista para añadir al orden del culto dentro de una cita en revisión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpcionRevision {
    #[serde(rename = "label")]
    pub etiqueta: String,
    #[serde(rename = "order")]
    pub orden: Vec<Referencia>,
}

/// Cita deduplicada y lista para la pantalla de revisión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementoRevision {
    pub id: String,
    #[serde(rename = "page")]
    pub pagina: usize,
    #[serde(rename = "line")]
    pub linea: usize,
    #[serde(rename = "context")]
    pub contexto: Contexto,
    #[serde(rename = "choices")]
    pub opciones: Vec<OpcionRevision>,
    #[serde(rename = "confidence")]
    pub confianza: Confianza,
    #[serde(rename = "reasons")]
    pub motivos: Vec<String>,
    #[serde(rename = "checked")]
    pub comprobada: bool,
    #[serde(rename = "side")]
    pub de_paso: bool,
    #[serde(rename = "times")]
    pub veces: usize,
    pub version: Option<String>,
    #[serde(rename = "versionId")]
    pub id_version: Option<String>,
}

/// Descarte resumido para la pantalla de revisión.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescartadaRevision {
    #[serde(rename = "page")]
    pub pagina: usize,
    #[serde(rename = "line")]
    pub linea: usize,
    #[serde(rename = "context")]
    pub contexto: Contexto,
    #[serde(rename = "why")]
    pub motivo: String,
}

/// Respuesta completa de `POST /api/bible/citas`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionCitas {
    #[serde(rename = "items")]
    pub elementos: Vec<ElementoRevision>,
    #[serde(rename = "dropped")]
    pub descartadas: Vec<DescartadaRevision>,
    #[serde(rename = "pages")]
    pub paginas: usize,
}

// ---- Tablas léxicas ----

fn es_marca_unicode(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe20}'..='\u{fe2f}'
    )
}

fn plegar_clave(s: &str) -> String {
    let mut salida = String::with_capacity(s.len());
    let mut en_esp = false;
    for ch in s.nfd() {
        if es_marca_unicode(ch) {
            continue;
        }
        for low in ch.to_lowercase() {
            if low.is_whitespace() {
                en_esp = true;
            } else {
                if en_esp {
                    salida.push(' ');
                    en_esp = false;
                }
                salida.push(low);
            }
        }
    }
    if en_esp {
        salida.push(' ');
    }
    if salida.ends_with('.') {
        salida.pop();
    }
    salida
}

// Sin tildes, letra a letra (conserva 1 a 1 la cantidad de caracteres para mapear posiciones al original).
fn a_plano_char(c: char) -> char {
    if ('\u{00C0}'..='\u{017F}').contains(&c) {
        let mut buf = [0u8; 4];
        c.encode_utf8(&mut buf).nfd().next().unwrap_or(c)
    } else {
        c
    }
}

fn a_plano(s: &str) -> String {
    s.chars().map(a_plano_char).collect()
}

struct TablasCitas {
    simples: HashMap<String, u32>,
    numerados: HashMap<String, [Option<u32>; 3]>,
    // Formas en minúsculas sin tildes agrupadas por su primera letra ASCII y ordenadas de más larga a más corta.
    formas_por_inicial: [Vec<Vec<char>>; 26],
    santos: HashSet<&'static str>,
    palabras_comunes: HashSet<&'static str>,
    personas: HashSet<&'static str>,
    cantidades: HashSet<&'static str>,
    verbos_cita: HashSet<&'static str>,
    palabras_cita: HashSet<&'static str>,
    no_plurales: HashSet<&'static str>,
}

fn tablas_citas() -> &'static TablasCitas {
    static TABLAS: OnceLock<TablasCitas> = OnceLock::new();
    TABLAS.get_or_init(|| {
        let mut simples = HashMap::new();
        let mut agrupados: HashMap<String, ([Option<u32>; 3], Vec<String>)> = HashMap::new();
        let mut todas_formas: Vec<String> = Vec::new();

        for (i, formas) in FORMAS_LIBROS.iter().enumerate() {
            let n = (i + 1) as u32;
            let principal = formas[0];
            let mut chars = principal.chars();
            let prefijo_num = match chars.next() {
                Some('1') => Some(0usize),
                Some('2') => Some(1usize),
                Some('3') => Some(2usize),
                _ => None,
            };
            if let Some(ord_idx) = prefijo_num {
                let resto = chars.as_str().trim_start();
                let base = plegar_clave(resto);
                let entrada = agrupados
                    .entry(base)
                    .or_insert_with(|| ([None, None, None], Vec::new()));
                entrada.0[ord_idx] = Some(n);
                for &f in *formas {
                    let sin_num = f
                        .strip_prefix(|c: char| matches!(c, '1' | '2' | '3'))
                        .unwrap_or(f)
                        .trim_start();
                    if !entrada.1.iter().any(|x| x == sin_num) {
                        entrada.1.push(sin_num.to_string());
                    }
                }
            } else {
                for &f in *formas {
                    simples.insert(plegar_clave(f), n);
                    todas_formas.push(a_plano(f));
                }
            }
        }

        let mut numerados = HashMap::new();
        for (_, (libros, formas)) in agrupados {
            for f in formas {
                numerados.insert(plegar_clave(&f), libros);
                todas_formas.push(a_plano(&f));
            }
        }

        let mut unicas: Vec<String> = Vec::new();
        let mut vistas: HashSet<String> = HashSet::new();
        for f in todas_formas {
            let low = f.to_ascii_lowercase();
            if vistas.insert(low.clone()) {
                unicas.push(low);
            }
        }
        unicas.sort_by_key(|f| std::cmp::Reverse(f.chars().count()));

        let mut formas_por_inicial: [Vec<Vec<char>>; 26] = std::array::from_fn(|_| Vec::new());
        for f in unicas {
            let cs: Vec<char> = f.chars().collect();
            if let Some(&primero) = cs.first() {
                if primero.is_ascii_lowercase() {
                    let idx = (primero as u8 - b'a') as usize;
                    formas_por_inicial[idx].push(cs);
                }
            }
        }

        TablasCitas {
            simples,
            numerados,
            formas_por_inicial,
            santos: [
                "juan", "jn", "mateo", "mt", "marcos", "mr", "lucas", "lc", "pedro",
            ]
            .into_iter()
            .collect(),
            palabras_comunes: [
                "hechos", "numeros", "is", "am", "os", "mi", "ro", "he", "col", "sal", "mal",
                "ap", "ez", "pr", "ec", "ga", "jon", "est", "dan", "mar", "luc", "jos", "hab",
                "sant", "ef", "fil", "lam", "cant", "gen", "ex", "jer", "jud", "deu", "tt", "qo",
                "ab", "na", "ne", "nu", "pro", "ps", "ge", "sl", "cantar",
            ]
            .into_iter()
            .collect(),
            personas: [
                "juan", "marcos", "lucas", "mateo", "daniel", "samuel", "rut", "ester", "job",
                "josue", "isaias", "jeremias", "ezequiel", "oseas", "joel", "amos", "abdias",
                "jonas", "miqueas", "nahum", "habacuc", "sofonias", "hageo", "zacarias",
                "malaquias", "nehemias", "esdras", "tito", "timoteo", "pedro", "santiago",
                "judas", "filemon",
            ]
            .into_iter()
            .collect(),
            cantidades: [
                "anos", "ano", "dias", "dia", "meses", "mes", "semanas", "horas", "hora",
                "minutos", "veces", "personas", "hermanos", "hermanas", "ninos", "jovenes",
                "familias", "miembros", "goles", "puntos", "pesos", "dolares", "euros", "kilos",
                "litros", "litro", "metros", "cuadras", "km", "boletos", "cajas", "paquetes",
                "folletos", "puestos", "reglas", "cosas", "mil", "millones",
            ]
            .into_iter()
            .collect(),
            verbos_cita: [
                "dice", "dicen", "decia", "dijo", "se", "nos", "son", "es", "esta", "estan",
                "habla", "hablan", "muestra", "ensena", "relata", "narra", "presenta", "describe",
                "cuenta", "aparece", "aparecen", "explica", "declara", "afirma", "menciona", "hay",
                "que", "donde", "cuando", "leemos", "vemos", "tenemos", "encontramos", "registra",
                "expresa", "advierte", "promete", "el", "la", "los", "las",
            ]
            .into_iter()
            .collect(),
            palabras_cita: [
                "al", "a", "y", "ss", "vers", "versiculo", "versiculos", "cap", "capitulo", "rvr",
                "nvi", "lbla", "ntv", "dhh",
            ]
            .into_iter()
            .collect(),
            no_plurales: [
                "nos", "les", "los", "las", "es", "mas", "pues", "tras", "entonces", "ademas",
                "dios", "jesus", "cristo", "antes", "despues", "jesucristo",
            ]
            .into_iter()
            .collect(),
        }
    })
}

// ---- Ayudantes sobre `&[char]` ----

fn es_espacio_horiz(c: char) -> bool {
    c.is_whitespace() && c != '\n'
}

fn es_letra(c: char) -> bool {
    c.is_alphabetic()
}

fn es_letra_o_num(c: char) -> bool {
    c.is_alphabetic() || c.is_numeric()
}

fn es_minuscula_ll(c: char) -> bool {
    c.is_lowercase() && !matches!(c, 'ª' | 'º')
}

fn es_palabra_ascii(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn es_guion(c: char) -> bool {
    matches!(c, '-' | '–' | '—')
}

fn coincide_ci(slice: &[char], pos: usize, patron: &str) -> Option<usize> {
    let mut i = pos;
    for pc in patron.chars() {
        let &sc = slice.get(i)?;
        if !sc.eq_ignore_ascii_case(&pc)
            && sc.to_lowercase().next() != pc.to_lowercase().next() {
                return None;
            }
        i += 1;
    }
    Some(i)
}

fn coincide_ci_chars(slice: &[char], pos: usize, patron: &[char]) -> Option<usize> {
    if pos + patron.len() > slice.len() {
        return None;
    }
    for (k, &pc) in patron.iter().enumerate() {
        let sc = slice[pos + k];
        if sc.to_ascii_lowercase() != pc {
            return None;
        }
    }
    Some(pos + patron.len())
}

fn saltar_espacios(slice: &[char], pos: &mut usize) {
    while *pos < slice.len() && slice[*pos].is_whitespace() {
        *pos += 1;
    }
}

fn saltar_horiz(slice: &[char], pos: &mut usize) {
    while *pos < slice.len() && es_espacio_horiz(slice[*pos]) {
        *pos += 1;
    }
}

fn leer_digitos_1_a_3(slice: &[char], pos: &mut usize) -> Option<(u32, bool)> {
    let ini = *pos;
    let mut cuenta = 0usize;
    while *pos < slice.len() && cuenta < 3 && slice[*pos].is_ascii_digit() {
        *pos += 1;
        cuenta += 1;
    }
    if cuenta == 0 {
        return None;
    }
    let empieza_cero = slice[ini] == '0';
    let mut val = 0u32;
    for &c in &slice[ini..*pos] {
        val = val * 10 + (c as u32 - '0' as u32);
    }
    Some((val, empieza_cero))
}

fn no_sigue_digito(slice: &[char], pos: usize) -> bool {
    !slice.get(pos).is_some_and(char::is_ascii_digit)
}

fn cumple_fin(slice: &[char], pos: usize) -> bool {
    if let Some(&c) = slice.get(pos) {
        if c.is_ascii_digit() {
            return false;
        }
        if matches!(c, ':' | '.') && slice.get(pos + 1).is_some_and(char::is_ascii_digit) {
            return false;
        }
    }
    true
}

// ---- Coincidencia de libro (`BOOK_RE`) ----

#[derive(Debug, Clone)]
struct CoincidenciaLibro {
    inicio: usize,
    fin: usize,
    ord: Option<String>,
    santo: Option<String>,
    libro: String,
    primera_letra: char,
}

// Orden exacto de la alternativa `ord` en `citas.js`.
const ORDINALES_RE: &[(&str, bool)] = &[
    ("1ra", false),
    ("1era", false),
    ("2da", false),
    ("3ra", false),
    ("3era", false),
    ("1ª", false),
    ("1º", false),
    ("1a", false),
    ("1o", false),
    ("1", false),
    ("2ª", false),
    ("2º", false),
    ("2a", false),
    ("2o", false),
    ("2", false),
    ("3ª", false),
    ("3º", false),
    ("3a", false),
    ("3o", false),
    ("3", false),
    ("iii", true),
    ("ii", true),
    ("i", true),
    ("primera", false),
    ("primero", false),
    ("primer", false),
    ("segunda", false),
    ("segundo", false),
    ("tercera", false),
    ("tercero", false),
    ("tercer", false),
];

fn intentar_forma_libro(slice: &[char], pos: usize) -> Option<(String, usize)> {
    let &primero = slice.get(pos)?;
    let low = primero.to_ascii_lowercase();
    if !low.is_ascii_lowercase() {
        return None;
    }
    let idx = (low as u8 - b'a') as usize;
    let tabla = tablas_citas();
    for forma in &tabla.formas_por_inicial[idx] {
        if let Some(fin_forma) = coincide_ci_chars(slice, pos, forma) {
            // Punto opcional seguido de `(?![\p{L}])` (con retroceso si tras el punto viene una letra).
            let mut fin = fin_forma;
            if slice.get(fin_forma) == Some(&'.')
                && !slice.get(fin_forma + 1).copied().is_some_and(es_letra) {
                    fin = fin_forma + 1;
                }
            if !slice.get(fin).copied().is_some_and(es_letra) {
                let libro_str: String = slice[pos..fin_forma].iter().collect();
                return Some((libro_str, fin));
            }
        }
    }
    None
}

fn intentar_santo_y_libro(
    slice: &[char],
    pos: usize,
) -> Option<(Option<String>, String, usize, char)> {
    // Se intenta con «san» / «s.» primero (codicioso), como en `BOOK_RE`.
    let santo_fin = coincide_ci(slice, pos, "san").or_else(|| coincide_ci(slice, pos, "s."));
    if let Some(sf) = santo_fin {
        let mut p = sf;
        saltar_espacios(slice, &mut p);
        if let Some((libro, fin)) = intentar_forma_libro(slice, p) {
            let santo_str: String = slice[pos..sf].iter().collect();
            return Some((Some(santo_str), libro, fin, slice[pos]));
        }
    }
    let (libro, fin) = intentar_forma_libro(slice, pos)?;
    Some((None, libro, fin, slice[pos]))
}

fn intentar_libro_en(slice: &[char], pos: usize) -> Option<CoincidenciaLibro> {
    if pos >= slice.len() {
        return None;
    }
    if pos > 0 && es_letra_o_num(slice[pos - 1]) {
        return None;
    }

    // Descarte rápido: toda coincidencia empieza por dígito 1-3 o letra ASCII.
    let c0 = slice[pos];
    if !(matches!(c0, '1' | '2' | '3') || c0.is_ascii_alphabetic()) {
        return None;
    }

    // 1. Intentar con ordinal delante (codicioso).
    for &(ord_pat, exige_limite) in ORDINALES_RE {
        if let Some(ord_fin) = coincide_ci(slice, pos, ord_pat) {
            if exige_limite
                && !slice
                    .get(ord_fin)
                    .is_some_and(|c| c.is_whitespace() || *c == '.')
            {
                continue;
            }
            let mut p = ord_fin;
            if slice.get(p) == Some(&'.') {
                p += 1;
            }
            saltar_espacios(slice, &mut p);
            let sin_prep = p;
            // Opcional `(?:de\s+|a\s+)`
            let con_prep = coincide_ci(slice, p, "de")
                .or_else(|| coincide_ci(slice, p, "a"))
                .and_then(|q| {
                    let mut r = q;
                    saltar_espacios(slice, &mut r);
                    if r > q { Some(r) } else { None }
                });
            if let Some(p_prep) = con_prep {
                if let Some((santo, libro, fin, _)) = intentar_santo_y_libro(slice, p_prep) {
                    let ord_str: String = slice[pos..ord_fin].iter().collect();
                    return Some(CoincidenciaLibro {
                        inicio: pos,
                        fin,
                        ord: Some(ord_str),
                        santo,
                        libro,
                        primera_letra: slice[pos],
                    });
                }
            }
            if let Some((santo, libro, fin, _)) = intentar_santo_y_libro(slice, sin_prep) {
                let ord_str: String = slice[pos..ord_fin].iter().collect();
                return Some(CoincidenciaLibro {
                    inicio: pos,
                    fin,
                    ord: Some(ord_str),
                    santo,
                    libro,
                    primera_letra: slice[pos],
                });
            }
        }
    }

    // 2. Sin ordinal.
    let (santo, libro, fin, primera_letra) = intentar_santo_y_libro(slice, pos)?;
    Some(CoincidenciaLibro {
        inicio: pos,
        fin,
        ord: None,
        santo,
        libro,
        primera_letra,
    })
}

fn libro_de(m: &CoincidenciaLibro) -> Option<u32> {
    let t = tablas_citas();
    let clave = plegar_clave(&m.libro);
    if m.santo.is_some() && !t.santos.contains(clave.as_str()) {
        return None;
    }
    let ord = match &m.ord {
        Some(o) => {
            let limpia = plegar_clave(o).replace('.', "");
            ordinal_de(&limpia)
        }
        None => None,
    };
    if let Some(o) = ord {
        if let Some(libros) = t.numerados.get(&clave) {
            return libros.get((o - 1) as usize).copied().flatten();
        }
        // «2 Romanos»: no existe.
        return None;
    }
    if clave == "juan" || clave == "jn" {
        return Some(43);
    }
    // «Corintios 13» sin número: no se sabe cuál.
    if t.numerados.contains_key(&clave) && !t.simples.contains_key(&clave) {
        return None;
    }
    t.simples.get(&clave).copied()
}

// ---- Cola numérica (`tail`, `moreVerses`, `RANGE_RE`) ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EstiloCola {
    Largo,
    Fuerte,
    Coma,
    Espacio,
    Capitulo,
    Cero,
}

#[derive(Debug, Clone)]
struct ParteCola {
    capitulo: u32,
    desde: Option<u32>,
    hasta: Option<u32>,
    hasta_capitulo: Option<u32>,
    abierta: bool,
    un_capitulo: bool,
}

struct ResultadoCola {
    partes: Vec<ParteCola>,
    fin: usize,
    estilo: EstiloCola,
    tiene_punto_y_coma: bool,
}

fn leer_rango(rest: &[char], at: &mut usize) -> Option<(u32, Option<u32>)> {
    let guardado = *at;
    let mut p = *at;
    saltar_horiz(rest, &mut p);
    if p >= rest.len() {
        return None;
    }
    let sep_ok = if es_guion(rest[p]) {
        p += 1;
        true
    } else if p > guardado {
        // `[^\S\n]+al[^\S\n]+` o `[^\S\n]+a[^\S\n]+` (minúsculas)
        if rest.get(p) == Some(&'a')
            && rest.get(p + 1) == Some(&'l')
            && rest.get(p + 2).copied().is_some_and(es_espacio_horiz)
        {
            p += 2;
            saltar_horiz(rest, &mut p);
            true
        } else if rest.get(p) == Some(&'a')
            && rest.get(p + 1).copied().is_some_and(es_espacio_horiz)
        {
            p += 1;
            saltar_horiz(rest, &mut p);
            true
        } else {
            false
        }
    } else {
        false
    };
    if !sep_ok {
        return None;
    }
    saltar_espacios(rest, &mut p);
    let (primero, _) = leer_digitos_1_a_3(rest, &mut p)?;
    // Opcional `[:.](\d{1,3})`
    let mut segundo = None;
    if p < rest.len() && matches!(rest[p], ':' | '.') {
        let mut q = p + 1;
        if let Some((v2, _)) = leer_digitos_1_a_3(rest, &mut q) {
            if cumple_fin(rest, q) {
                segundo = Some(v2);
                p = q;
            }
        }
    }
    if !cumple_fin(rest, p) {
        return None;
    }
    *at = p;
    Some((primero, segundo))
}

fn leer_mas_versiculos(
    rest: &[char],
    mut at: usize,
    mut capitulo: u32,
    partes: &mut Vec<ParteCola>,
) -> (usize, bool) {
    let mut tiene_semi = false;
    loop {
        // 1. Otro capítulo del mismo libro: `; 3:19`, `, 28:1-3`.
        let mut p = at;
        saltar_horiz(rest, &mut p);
        if p < rest.len() && matches!(rest[p], ';' | ',') {
            p += 1;
            saltar_horiz(rest, &mut p);
            if let Some((c_nuevo, _)) = leer_digitos_1_a_3(rest, &mut p) {
                saltar_horiz(rest, &mut p);
                if p < rest.len() && matches!(rest[p], ':' | '.') {
                    p += 1;
                    saltar_horiz(rest, &mut p);
                    if let Some((v_ini, _)) = leer_digitos_1_a_3(rest, &mut p) {
                        let mut v_fin = v_ini;
                        let tras_ini = p;
                        saltar_horiz(rest, &mut p);
                        if p < rest.len() && es_guion(rest[p]) {
                            p += 1;
                            saltar_espacios(rest, &mut p);
                            if let Some((vf, _)) = leer_digitos_1_a_3(rest, &mut p) {
                                if no_sigue_digito(rest, p) {
                                    v_fin = vf;
                                } else {
                                    p = tras_ini;
                                }
                            } else {
                                p = tras_ini;
                            }
                        } else {
                            p = tras_ini;
                        }
                        if no_sigue_digito(rest, p) {
                            capitulo = c_nuevo;
                            partes.push(ParteCola {
                                capitulo,
                                desde: Some(v_ini),
                                hasta: Some(v_fin),
                                hasta_capitulo: None,
                                abierta: false,
                                un_capitulo: false,
                            });
                            at = p;
                            continue;
                        }
                    }
                }
            }
        }

        // 2. `; 29-34` sin capítulo.
        let mut p = at;
        saltar_horiz(rest, &mut p);
        if p < rest.len() && rest[p] == ';' {
            p += 1;
            saltar_horiz(rest, &mut p);
            if let Some((v_ini, _)) = leer_digitos_1_a_3(rest, &mut p) {
                saltar_horiz(rest, &mut p);
                if p < rest.len() && es_guion(rest[p]) {
                    p += 1;
                    saltar_espacios(rest, &mut p);
                    if let Some((v_fin, _)) = leer_digitos_1_a_3(rest, &mut p) {
                        if cumple_fin(rest, p) {
                            partes.push(ParteCola {
                                capitulo,
                                desde: Some(v_ini),
                                hasta: Some(v_fin),
                                hasta_capitulo: None,
                                abierta: false,
                                un_capitulo: false,
                            });
                            tiene_semi = true;
                            at = p;
                            continue;
                        }
                    }
                }
            }
        }

        // 3. `, 31`, `, 28, 31-39`, ` y 32`.
        let mut p = at;
        saltar_horiz(rest, &mut p);
        let sep_coma = if p < rest.len() && rest[p] == ',' {
            p += 1;
            true
        } else if p > at && rest.get(p) == Some(&'y') {
            p += 1;
            true
        } else {
            false
        };
        if sep_coma {
            saltar_horiz(rest, &mut p);
            if let Some((v_ini, _)) = leer_digitos_1_a_3(rest, &mut p) {
                let tras_ini = p;
                let mut v_fin = v_ini;
                let mut matched_fin = false;
                saltar_horiz(rest, &mut p);
                if p < rest.len() && es_guion(rest[p]) {
                    p += 1;
                    saltar_espacios(rest, &mut p);
                    if let Some((vf, _)) = leer_digitos_1_a_3(rest, &mut p) {
                        if cumple_fin(rest, p) {
                            v_fin = vf;
                            matched_fin = true;
                        }
                    }
                }
                if !matched_fin {
                    p = tras_ini;
                }
                if cumple_fin(rest, p) {
                    partes.push(ParteCola {
                        capitulo,
                        desde: Some(v_ini),
                        hasta: Some(v_fin),
                        hasta_capitulo: None,
                        abierta: false,
                        un_capitulo: false,
                    });
                    at = p;
                    continue;
                }
            }
        }

        return (at, tiene_semi);
    }
}

fn leer_abierta_ss(rest: &[char], at: &mut usize) -> bool {
    let mut p = *at;
    saltar_espacios(rest, &mut p);
    let fin_kw = if let Some(q) = coincide_ci(rest, p, "ss") {
        Some(q)
    } else if let Some(q) = coincide_ci(rest, p, "y") {
        let mut r = q;
        saltar_espacios(rest, &mut r);
        if r > q {
            coincide_ci(rest, r, "sigs")
                .or_else(|| coincide_ci(rest, r, "sig"))
                .or_else(|| coincide_ci(rest, r, "ss"))
        } else {
            None
        }
    } else {
        None
    };
    let Some(mut q) = fin_kw else {
        return false;
    };
    if rest.get(q).copied().is_some_and(es_palabra_ascii) {
        return false;
    }
    if rest.get(q) == Some(&'.') {
        q += 1;
    }
    *at = q;
    true
}

fn lookahead_cap_dos_puntos_verso(rest: &[char], mut p: usize) -> bool {
    saltar_espacios(rest, &mut p);
    if leer_digitos_1_a_3(rest, &mut p).is_none() {
        return false;
    }
    saltar_espacios(rest, &mut p);
    if !matches!(rest.get(p), Some(':' | '.')) {
        return false;
    }
    p += 1;
    saltar_espacios(rest, &mut p);
    rest.get(p).is_some_and(char::is_ascii_digit)
}

fn lookahead_espacio_verso(rest: &[char], mut p: usize) -> bool {
    saltar_horiz(rest, &mut p);
    let Some(&c) = rest.get(p) else {
        return true;
    };
    if matches!(c, '\n' | '.' | ',' | ';' | ')') {
        return true;
    }
    if matches!(c, '-' | '–') {
        let mut q = p + 1;
        saltar_espacios(rest, &mut q);
        return rest.get(q).is_some_and(char::is_ascii_digit);
    }
    if c == 'y' {
        let mut q = p + 1;
        saltar_espacios(rest, &mut q);
        return q > p + 1 && rest.get(q).is_some_and(char::is_ascii_digit);
    }
    if c == 'a' && rest.get(p + 1) == Some(&'l') {
        let mut q = p + 2;
        saltar_espacios(rest, &mut q);
        return q > p + 2 && rest.get(q).is_some_and(char::is_ascii_digit);
    }
    false
}

fn leer_cola(flat: &[char], i: usize) -> Option<ResultadoCola> {
    let fin_vent = (i + 200).min(flat.len());
    let rest = &flat[i..fin_vent];
    let mut at = 0usize;
    let mut partes = Vec::new();

    // 1. Forma larga: «capítulo 3 versículo 16», «Cap. 13: 1 - 3», «, Capitulo 5, versículos 14 y 15».
    {
        let mut p = at;
        saltar_espacios(rest, &mut p);
        if rest.get(p) == Some(&',') {
            p += 1;
            saltar_espacios(rest, &mut p);
        }
        let kw = coincide_ci(rest, p, "capitulo")
            .or_else(|| coincide_ci(rest, p, "cap."))
            .or_else(|| coincide_ci(rest, p, "cap"));
        if let Some(mut q) = kw {
            saltar_espacios(rest, &mut q);
            if let Some((capitulo, _)) = leer_digitos_1_a_3(rest, &mut q) {
                if no_sigue_digito(rest, q) {
                    at = q;
                    // Intentar versículo tras la forma larga.
                    let mut vp = at;
                    let v_match = {
                        let mut a = vp;
                        saltar_espacios(rest, &mut a);
                        let ramo1 = if matches!(rest.get(a), Some(':' | '.')) {
                            a += 1;
                            saltar_espacios(rest, &mut a);
                            Some(a)
                        } else {
                            None
                        };
                        let ramo2 = {
                            let mut b = vp;
                            saltar_espacios(rest, &mut b);
                            if rest.get(b) == Some(&',') {
                                b += 1;
                                saltar_espacios(rest, &mut b);
                            }
                            coincide_ci(rest, b, "versiculos")
                                .or_else(|| coincide_ci(rest, b, "versiculo"))
                                .or_else(|| coincide_ci(rest, b, "vers."))
                                .or_else(|| coincide_ci(rest, b, "vers"))
                                .or_else(|| coincide_ci(rest, b, "vv."))
                                .or_else(|| coincide_ci(rest, b, "v."))
                                .map(|mut c| {
                                    saltar_espacios(rest, &mut c);
                                    c
                                })
                        };
                        ramo1.or(ramo2).and_then(|mut c| {
                            let (v_num, _) = leer_digitos_1_a_3(rest, &mut c)?;
                            if no_sigue_digito(rest, c) {
                                vp = c;
                                Some(v_num)
                            } else {
                                None
                            }
                        })
                    };
                    let Some(v_num) = v_match else {
                        partes.push(ParteCola {
                            capitulo,
                            desde: None,
                            hasta: None,
                            hasta_capitulo: None,
                            abierta: false,
                            un_capitulo: false,
                        });
                        return Some(ResultadoCola {
                            partes,
                            fin: i + at,
                            estilo: EstiloCola::Largo,
                            tiene_punto_y_coma: false,
                        });
                    };
                    at = vp;
                    let r = leer_rango(rest, &mut at);
                    let hasta = r.map_or(v_num, |(v2, _)| v2);
                    partes.push(ParteCola {
                        capitulo,
                        desde: Some(v_num),
                        hasta: Some(hasta),
                        hasta_capitulo: None,
                        abierta: false,
                        un_capitulo: false,
                    });
                    let (nuevo_at, semi) = leer_mas_versiculos(rest, at, capitulo, &mut partes);
                    return Some(ResultadoCola {
                        partes,
                        fin: i + nuevo_at,
                        estilo: EstiloCola::Largo,
                        tiene_punto_y_coma: semi,
                    });
                }
            }
        }
    }

    // 2. Dos puntos o paréntesis entre el libro y la cita («Heb: 13:5-6», «Mateo (26:51-52)»).
    {
        let mut p = at;
        saltar_espacios(rest, &mut p);
        if matches!(rest.get(p), Some(':' | '(')) && lookahead_cap_dos_puntos_verso(rest, p + 1) {
            at = p + 1;
        }
    }

    // Primer número (capítulo).
    let mut p = at;
    saltar_espacios(rest, &mut p);
    let (capitulo, _) = leer_digitos_1_a_3(rest, &mut p)?;
    if !no_sigue_digito(rest, p) {
        return None;
    }
    at = p;

    let mut estilo = EstiloCola::Fuerte;
    // Capítulo:versículo (`3:16`, `3.16`, `18 :24`) o, con duda, `3, 16` / `8 2`.
    let mut verso: Option<(u32, bool)> = {
        let mut q = at;
        saltar_horiz(rest, &mut q);
        if rest.get(q) == Some(&':') {
            q += 1;
            saltar_horiz(rest, &mut q);
            if let Some(res) = leer_digitos_1_a_3(rest, &mut q) {
                if no_sigue_digito(rest, q) {
                    at = q;
                    Some(res)
                } else {
                    None
                }
            } else {
                None
            }
        } else if rest.get(at) == Some(&'.') {
            let mut r = at + 1;
            if let Some(res) = leer_digitos_1_a_3(rest, &mut r) {
                if no_sigue_digito(rest, r) {
                    at = r;
                    Some(res)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };

    if verso.is_none() {
        let guardado = at;
        let mut q = at;
        saltar_horiz(rest, &mut q);
        if rest.get(q) == Some(&',') {
            q += 1;
            saltar_horiz(rest, &mut q);
            if let Some(res) = leer_digitos_1_a_3(rest, &mut q) {
                if cumple_fin(rest, q) {
                    let mut check = q;
                    saltar_espacios(rest, &mut check);
                    if !rest.get(check).is_some_and(char::is_ascii_digit) {
                        at = q;
                        estilo = EstiloCola::Coma;
                        verso = Some(res);
                    }
                }
            }
        }
        if verso.is_none() {
            at = guardado;
            let mut q = at;
            saltar_horiz(rest, &mut q);
            if q > at {
                if let Some(res) = leer_digitos_1_a_3(rest, &mut q) {
                    if no_sigue_digito(rest, q) && lookahead_espacio_verso(rest, q) {
                        at = q;
                        estilo = EstiloCola::Espacio;
                        verso = Some(res);
                    }
                }
            }
        }
    }

    let Some((desde, empieza_cero)) = verso else {
        // Solo capítulo o tramo de capítulos («Mt 5–7»).
        let mut q = at;
        saltar_espacios(rest, &mut q);
        let mut hasta_capitulo = None;
        if q < rest.len() && es_guion(rest[q]) {
            q += 1;
            saltar_espacios(rest, &mut q);
            if let Some((hc, _)) = leer_digitos_1_a_3(rest, &mut q) {
                if cumple_fin(rest, q) {
                    hasta_capitulo = Some(hc);
                    at = q;
                }
            }
        }
        partes.push(ParteCola {
            capitulo,
            desde: None,
            hasta: None,
            hasta_capitulo,
            abierta: false,
            un_capitulo: false,
        });
        return Some(ResultadoCola {
            partes,
            fin: i + at,
            estilo: EstiloCola::Capitulo,
            tiene_punto_y_coma: false,
        });
    };

    if empieza_cero {
        // «9:00» es una hora.
        return Some(ResultadoCola {
            partes: Vec::new(),
            fin: i + at,
            estilo: EstiloCola::Cero,
            tiene_punto_y_coma: false,
        });
    }

    let mut hasta = desde;
    let mut hasta_capitulo = None;
    if let Some((r1, r2)) = leer_rango(rest, &mut at) {
        if let Some(v2) = r2 {
            hasta_capitulo = Some(r1);
            hasta = v2;
        } else {
            hasta = r1;
        }
    }
    let abierta = leer_abierta_ss(rest, &mut at);
    partes.push(ParteCola {
        capitulo,
        desde: Some(desde),
        hasta: Some(hasta),
        hasta_capitulo,
        abierta,
        un_capitulo: false,
    });
    let (nuevo_at, semi) = leer_mas_versiculos(rest, at, capitulo, &mut partes);
    Some(ResultadoCola {
        partes,
        fin: i + nuevo_at,
        estilo,
        tiene_punto_y_coma: semi,
    })
}

fn fusionar_partes(partes: Vec<ParteCola>) -> Vec<ParteCola> {
    let mut salida: Vec<ParteCola> = Vec::new();
    for p in partes {
        let fusionar = salida.last().is_some_and(|ult| {
            p.desde.is_some()
                && ult.desde.is_some()
                && ult.hasta_capitulo.is_none()
                && p.hasta_capitulo.is_none()
                && !ult.abierta
                && ult.capitulo == p.capitulo
                && p.desde == ult.hasta.map(|h| h + 1)
        });
        if fusionar {
            if let Some(ult) = salida.last_mut() {
                ult.hasta = p.hasta;
            }
        } else {
            salida.push(p);
        }
    }
    salida
}

fn fusionar_refs(refs: Vec<RefCita>) -> Vec<RefCita> {
    let mut salida: Vec<RefCita> = Vec::new();
    for p in refs {
        let fusionar = salida.last().is_some_and(|ult| {
            p.desde.is_some()
                && ult.desde.is_some()
                && ult.hasta_capitulo.is_none()
                && p.hasta_capitulo.is_none()
                && !ult.abierta
                && ult.libro == p.libro
                && ult.capitulo == p.capitulo
                && p.desde == ult.hasta.map(|h| h + 1)
        });
        if fusionar {
            if let Some(ult) = salida.last_mut() {
                ult.hasta = p.hasta;
            }
        } else {
            salida.push(p);
        }
    }
    salida
}

// ---- Pruebas de contexto ----

fn recortar_fin(slice: &[char]) -> &[char] {
    let mut fin = slice.len();
    while fin > 0 && slice[fin - 1].is_whitespace() {
        fin -= 1;
    }
    &slice[..fin]
}

fn termina_ci(slice: &[char], sufijo: &str, limite_izq: bool) -> bool {
    let pat: Vec<char> = sufijo.chars().collect();
    if slice.len() < pat.len() {
        return false;
    }
    let ini = slice.len() - pat.len();
    if limite_izq && ini > 0 && es_palabra_ascii(slice[ini - 1]) {
        return false;
    }
    coincide_ci(slice, ini, sufijo).is_some()
}

fn parece_hora_despues(after: &[char]) -> bool {
    let mut p = 0usize;
    saltar_espacios(after, &mut p);
    let fin = (|| {
        // `a.? ?m.?` o `p.? ?m.?`
        if let Some(&c) = after.get(p) {
            if c.eq_ignore_ascii_case(&'a') || c.eq_ignore_ascii_case(&'p') {
                let mut q = p + 1;
                if after.get(q) == Some(&'.') {
                    q += 1;
                }
                if after.get(q) == Some(&' ') {
                    q += 1;
                }
                if after.get(q).is_some_and(|ch| ch.eq_ignore_ascii_case(&'m')) {
                    q += 1;
                    if after.get(q) == Some(&'.') {
                        q += 1;
                    }
                    return Some(q);
                }
            }
        }
        // `hrs?.?` o `horas`
        if let Some(q) = coincide_ci(after, p, "horas") {
            return Some(q);
        }
        if let Some(mut q) = coincide_ci(after, p, "hrs").or_else(|| coincide_ci(after, p, "hr")) {
            if after.get(q) == Some(&'.') {
                q += 1;
            }
            return Some(q);
        }
        // `de la (manana|tarde|noche)`
        if let Some(q) = coincide_ci(after, p, "de la ") {
            if let Some(r) = coincide_ci(after, q, "manana")
                .or_else(|| coincide_ci(after, q, "tarde"))
                .or_else(|| coincide_ci(after, q, "noche"))
            {
                return Some(r);
            }
        }
        None
    })();
    fin.is_some_and(|q| !after.get(q).copied().is_some_and(es_letra))
}

fn parece_hora_antes(before: &[char]) -> bool {
    let rec = recortar_fin(before);
    termina_ci(rec, "las", false)
}

fn palabra_siguiente_minuscula(after: &[char]) -> Option<String> {
    let mut p = 0usize;
    saltar_horiz(after, &mut p);
    let ini = p;
    while p < after.len() && es_minuscula_ll(after[p]) {
        p += 1;
    }
    if p > ini {
        Some(after[ini..p].iter().collect())
    } else {
        None
    }
}

fn en_antes(before: &[char]) -> bool {
    let rec = recortar_fin(before);
    termina_ci(rec, "en", true)
        || termina_ci(rec, "de", true)
        || termina_ci(rec, "del", true)
        || termina_ci(rec, "leer", false)
        || termina_ci(rec, "lea", false)
        || termina_ci(rec, "leamos", false)
        || termina_ci(rec, "busquemos en", false)
        || termina_ci(rec, "vease", false)
        || termina_ci(rec, "cf.", false)
        || termina_ci(rec, "cf", false)
}

fn termina_el_del_en_de(before: &[char]) -> bool {
    let rec = recortar_fin(before);
    termina_ci(rec, "el", false)
        || termina_ci(rec, "del", false)
        || termina_ci(rec, "en", false)
        || termina_ci(rec, "de", false)
}

fn tiene_introduccion_capitulo(before: &[char], after: &[char]) -> bool {
    let rec = recortar_fin(before);
    if rec.last().is_some_and(|c| matches!(c, '(' | ';' | ':'))
        || termina_ci(rec, "lecturas", false)
        || termina_ci(rec, "lectura", false)
        || termina_ci(rec, "leer", false)
        || termina_ci(rec, "lea", false)
        || termina_ci(rec, "texto", false)
        || termina_ci(rec, "cf.", false)
        || termina_ci(rec, "cf", false)
        || termina_ci(rec, "vease", false)
        || termina_ci(rec, "véase", false)
        || termina_ci(rec, "ver", false)
        || termina_ci(rec, "en", true)
    {
        return true;
    }
    let mut p = 0usize;
    saltar_espacios(after, &mut p);
    if p >= after.len() || matches!(after[p], ')' | ';' | ',') {
        return true;
    }
    if matches!(after[p], '.' | ')') {
        p += 1;
        saltar_espacios(after, &mut p);
        if p >= after.len()
            || after[p].is_uppercase()
            || after[p] == '-'
            || after[p].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

fn es_cita_de_paso(before: &[char]) -> bool {
    // Rama 1: `\(\s*(?:cf\.?\s*)?$`
    let mut rec = recortar_fin(before);
    if termina_ci(rec, "cf.", false) {
        rec = recortar_fin(&rec[..rec.len() - 3]);
    } else if termina_ci(rec, "cf", false) {
        rec = recortar_fin(&rec[..rec.len() - 2]);
    }
    if rec.last() == Some(&'(') {
        return true;
    }

    // Rama 2: `[”"»]\s*\(?\s*(?:--?\s*)?(?:s\.\s*)?$`
    let mut r = recortar_fin(before);
    if termina_ci(r, "s.", false) {
        r = recortar_fin(&r[..r.len() - 2]);
    }
    if r.len() >= 2 && r[r.len() - 2] == '-' && r[r.len() - 1] == '-' {
        r = recortar_fin(&r[..r.len() - 2]);
    } else if r.last() == Some(&'-') {
        r = recortar_fin(&r[..r.len() - 1]);
    }
    if r.last() == Some(&'(') {
        r = recortar_fin(&r[..r.len() - 1]);
    }
    matches!(r.last(), Some('”' | '"' | '»'))
}

fn es_inicio_linea_principal(line_before: &[char]) -> bool {
    // 1. `^[\s\-•∙*·]*(?:[\p{L}\d]{1,3}[.)]\s*)*$`
    let mut p = 0usize;
    while p < line_before.len()
        && (line_before[p].is_whitespace() || matches!(line_before[p], '-' | '•' | '∙' | '*' | '·'))
    {
        p += 1;
    }
    let mut solo_numeracion = true;
    while p < line_before.len() {
        let ini = p;
        while p < line_before.len() && (es_letra(line_before[p]) || line_before[p].is_ascii_digit())
        {
            p += 1;
        }
        let cant = p - ini;
        if (1..=3).contains(&cant) && matches!(line_before.get(p), Some('.' | ')')) {
            p += 1;
            saltar_espacios(line_before, &mut p);
        } else {
            solo_numeracion = false;
            break;
        }
    }
    if solo_numeracion {
        return true;
    }

    // 2. `(?:texto(?:\s+(?:biblico|clave|base))?|lecturas?|introduccion|cita(?:\s+biblica)?|pasaje)\s*[:.\-–]*\s*$`
    let mut r = recortar_fin(line_before);
    while !r.is_empty() && matches!(r[r.len() - 1], ':' | '.' | '-' | '–') {
        r = &r[..r.len() - 1];
    }
    r = recortar_fin(r);
    let sufijo_con_esp = |slice: &[char], a: &str, b: &str| -> bool {
        if !termina_ci(slice, b, false) {
            return false;
        }
        let antes_b = &slice[..slice.len() - b.chars().count()];
        let sin_esp = recortar_fin(antes_b);
        sin_esp.len() < antes_b.len() && termina_ci(sin_esp, a, false)
    };
    if termina_ci(r, "texto", false)
        || sufijo_con_esp(r, "texto", "biblico")
        || sufijo_con_esp(r, "texto", "clave")
        || sufijo_con_esp(r, "texto", "base")
        || termina_ci(r, "lecturas", false)
        || termina_ci(r, "lectura", false)
        || termina_ci(r, "introduccion", false)
        || termina_ci(r, "cita", false)
        || sufijo_con_esp(r, "cita", "biblica")
        || termina_ci(r, "pasaje", false)
    {
        return true;
    }

    // 3. `(?:leer|lea|leamos|busquemos en(?: el)?|vamos a)\s*$`
    let rec = recortar_fin(line_before);
    termina_ci(rec, "leer", false)
        || termina_ci(rec, "lea", false)
        || termina_ci(rec, "leamos", false)
        || termina_ci(rec, "busquemos en el", false)
        || termina_ci(rec, "busquemos en", false)
        || termina_ci(rec, "vamos a", false)
}

const SIGLAS_VERSION: &[&str] = &[
    "RVR 1960", "RVR1960", "RV 1960", "RV1960", "RV1909", "RV60", "RVR", "RVA", "NVI", "LBLA",
    "NBLA", "NTV", "DHH", "TLA", "PDT", "RVC", "NBV", "BLP", "JBS",
];

fn leer_version_despues(after: &[char]) -> Option<String> {
    let mut p = 0usize;
    saltar_espacios(after, &mut p);
    if after.get(p) == Some(&'(') {
        p += 1;
        saltar_espacios(after, &mut p);
    }
    for &sigla in SIGLAS_VERSION {
        if let Some(fin) = coincide_ci(after, p, sigla) {
            if !after.get(fin).copied().is_some_and(es_palabra_ascii) {
                return Some(sigla.replace(' ', ""));
            }
        }
    }
    None
}

// ---- Texto copiado junto a la cita ----

fn palabras_largas(texto: &str) -> Vec<String> {
    let plano = a_plano(texto).to_lowercase();
    let mut salida = Vec::new();
    let mut actual = String::new();
    for c in plano.chars() {
        if es_letra(c) {
            actual.push(c);
        } else {
            if actual.chars().count() >= 4 {
                salida.push(std::mem::take(&mut actual));
            } else {
                actual.clear();
            }
        }
    }
    if actual.chars().count() >= 4 {
        salida.push(actual);
    }
    salida
}

fn extraer_copiado(after: &[char], before: &[char], estricto: bool) -> HashSet<String> {
    let mut trozos: Vec<String> = Vec::new();

    // Comillas justo después de la cita.
    {
        let mut p = 0usize;
        while p < after.len()
            && (after[p].is_whitespace()
                || matches!(after[p], '(' | ')' | '—' | '–' | ':' | '.' | ',' | '-'))
        {
            p += 1;
        }
        if matches!(after.get(p), Some('"' | '“' | '«')) {
            let ini = p + 1;
            let mut q = ini;
            while q < after.len() && !matches!(after[q], '"' | '”' | '»') && q - ini <= 600 {
                q += 1;
            }
            if q < after.len() && matches!(after[q], '"' | '”' | '»') && q - ini >= 12 {
                trozos.push(after[ini..q].iter().collect());
            }
        }
    }

    // Comillas justo antes de la cita.
    {
        let mut r = recortar_fin(before);
        if termina_ci(r, "s.", false) {
            r = &r[..r.len() - 2];
        }
        while !r.is_empty()
            && (r[r.len() - 1].is_whitespace()
                || matches!(
                    r[r.len() - 1],
                    '.' | ',' | ';' | ':' | ')' | '(' | '—' | '–' | '-'
                ))
        {
            r = &r[..r.len() - 1];
        }
        if !r.is_empty() && matches!(r[r.len() - 1], '"' | '”' | '»') {
            let cierre = r.len() - 1;
            if let Some(apertura) = before[..cierre]
                .iter()
                .rposition(|c| matches!(c, '"' | '“' | '«'))
            {
                if cierre - apertura > 12 {
                    trozos.push(before[apertura + 1..cierre].iter().collect());
                }
            }
        }
    }

    // Líneas de debajo que empiezan por número de versículo («12 Quién podrá…», «18: Y dijo…»).
    for linea in after.split(|&c| c == '\n') {
        let mut p = 0usize;
        saltar_horiz(linea, &mut p);
        if leer_digitos_1_a_3(linea, &mut p).is_none() {
            continue;
        }
        if p >= linea.len() || !(linea[p] == ':' || es_espacio_horiz(linea[p])) {
            continue;
        }
        p += 1;
        saltar_horiz(linea, &mut p);
        if p < linea.len() && es_letra(linea[p]) && linea.len() - p >= 11 {
            trozos.push(linea[p..].iter().collect());
        }
    }

    if !estricto {
        let lim = after.len().min(300);
        trozos.push(after[..lim].iter().collect());
    }

    let unido = trozos.join(" ");
    palabras_largas(&unido).into_iter().collect()
}

// ---- Preprocesado del texto ----

fn preprocesar_texto(crudo: &str) -> String {
    let nfc: String = crudo.nfc().collect();
    // Una ligadura que el PDF no sabe escribir («ti» de Calibri) llega como carácter nulo.
    let limpio = nfc.replace('\0', "ti").replace('\r', "");

    // Quita espacios horizontales junto a los saltos de línea sin tocar `\f`.
    let es_horiz_sin_f = |c: char| c.is_whitespace() && c != '\n' && c != '\u{000C}';
    let piezas: Vec<&str> = limpio.split('\n').collect();
    let mut con_saltos = String::with_capacity(limpio.len());
    let total = piezas.len();
    for (idx, pieza) in piezas.into_iter().enumerate() {
        if idx > 0 {
            con_saltos.push('\n');
        }
        let mut s = pieza;
        if idx > 0 {
            s = s.trim_start_matches(es_horiz_sin_f);
        }
        if idx + 1 < total {
            s = s.trim_end_matches(es_horiz_sin_f);
        }
        con_saltos.push_str(s);
    }

    // Une palabras partidas por guion al final de línea si la línea siguiente empieza en minúscula.
    let chars: Vec<char> = con_saltos.chars().collect();
    let mut salida = String::with_capacity(con_saltos.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '-'
            && i + 2 < chars.len()
            && chars[i + 1] == '\n'
            && es_minuscula_ll(chars[i + 2])
        {
            i += 2;
            continue;
        }
        salida.push(chars[i]);
        i += 1;
    }
    salida
}

fn colapsar_espacios_linea(chars: &[char]) -> String {
    let mut salida = String::with_capacity(chars.len());
    let mut en_esp = false;
    for &c in chars {
        if c.is_whitespace() {
            en_esp = true;
        } else {
            if en_esp {
                salida.push(' ');
                en_esp = false;
            }
            salida.push(c);
        }
    }
    if en_esp {
        salida.push(' ');
    }
    salida
}

fn construir_contexto(texto_chars: &[char], a: usize, b: usize) -> Contexto {
    let n = texto_chars.len();
    let a = a.min(n);
    let b = b.min(n).max(a);
    let ini_antes = a.saturating_sub(90);
    let fin_despues = (b + 90).min(n);
    let antes_slice = &texto_chars[ini_antes..a];
    let despues_slice = &texto_chars[b..fin_despues];

    let antes = if let Some(corte) = antes_slice.iter().rposition(|&c| c == '\n' || c == '\u{000c}')
    {
        colapsar_espacios_linea(&antes_slice[corte + 1..])
    } else if a > 90 {
        let s = colapsar_espacios_linea(antes_slice);
        if let Some(pos_esp) = s.find(' ') {
            format!("…{}", &s[pos_esp + 1..])
        } else {
            s
        }
    } else {
        colapsar_espacios_linea(antes_slice)
    };

    let coincidencia = colapsar_espacios_linea(&texto_chars[a..b]);

    let despues = if let Some(corte) = despues_slice
        .iter()
        .position(|&c| c == '\n' || c == '\u{000c}')
    {
        colapsar_espacios_linea(&despues_slice[..corte])
    } else if b + 90 < n {
        let s = colapsar_espacios_linea(despues_slice);
        if let Some(pos_esp) = s.rfind(' ') {
            format!("{}…", &s[..pos_esp])
        } else {
            s
        }
    } else {
        colapsar_espacios_linea(despues_slice)
    };

    Contexto {
        antes,
        coincidencia,
        despues,
    }
}

// ---- Detector principal ----

struct MotorCitas<'a, F: FuenteCitas> {
    fuente: &'a F,
    formas_cache: HashMap<u32, Option<Vec<u32>>>,
    textos_cache: HashMap<(u32, u32), Option<Vec<Vec<String>>>>,
    palabras_memo: HashMap<String, Vec<String>>,
}

impl<'a, F: FuenteCitas> MotorCitas<'a, F> {
    fn nuevo(fuente: &'a F) -> Self {
        Self {
            fuente,
            formas_cache: HashMap::new(),
            textos_cache: HashMap::new(),
            palabras_memo: HashMap::new(),
        }
    }

    fn capitulos(&mut self, libro: u32) -> u32 {
        let forma = self
            .formas_cache
            .entry(libro)
            .or_insert_with(|| self.fuente.forma(libro));
        forma.as_ref().map_or(0, |v| v.len() as u32)
    }

    fn contar_versiculos(&mut self, libro: u32, capitulo: u32) -> u32 {
        if capitulo == 0 {
            return 0;
        }
        let forma = self
            .formas_cache
            .entry(libro)
            .or_insert_with(|| self.fuente.forma(libro));
        forma
            .as_ref()
            .and_then(|v| v.get((capitulo - 1) as usize).copied())
            .unwrap_or(0)
    }

    fn es_valida(&mut self, libro: u32, p: &RefCita) -> bool {
        let ultimo = self.capitulos(libro);
        if ultimo == 0 || p.capitulo < 1 || p.capitulo > ultimo {
            return false;
        }
        if let Some(hc) = p.hasta_capitulo {
            if hc <= p.capitulo || hc > ultimo {
                return false;
            }
        }
        let Some(desde) = p.desde else {
            return true;
        };
        if desde < 1 || desde > self.contar_versiculos(libro, p.capitulo) {
            return false;
        }
        let hasta = p.hasta.unwrap_or(desde);
        if let Some(hc) = p.hasta_capitulo {
            hasta >= 1 && hasta <= self.contar_versiculos(libro, hc)
        } else {
            hasta >= desde && hasta <= self.contar_versiculos(libro, p.capitulo)
        }
    }

    fn textos_de(&mut self, libro: u32, capitulo: u32) -> Option<Vec<Vec<String>>> {
        self.textos_cache
            .entry((libro, capitulo))
            .or_insert_with(|| self.fuente.textos_versiculos(libro, capitulo))
            .clone()
    }

    fn parecido(&mut self, libro: u32, capitulo: u32, versiculo: u32, bolsa: &HashSet<String>) -> f64 {
        if versiculo == 0 {
            return 0.0;
        }
        let Some(cap) = self.textos_de(libro, capitulo) else {
            return 0.0;
        };
        let Some(textos) = cap.get((versiculo - 1) as usize) else {
            return 0.0;
        };
        let mut mejor = 0.0f64;
        for t in textos {
            let palabras = self
                .palabras_memo
                .entry(t.clone())
                .or_insert_with(|| palabras_largas(t));
            if palabras.len() < 3 {
                continue;
            }
            let aciertos = palabras.iter().filter(|w| bolsa.contains(*w)).count();
            let razon = aciertos as f64 / palabras.len() as f64;
            if razon > mejor {
                mejor = razon;
            }
        }
        mejor
    }

    fn versiculos_en(&mut self, libro: u32, capitulo: u32, bolsa: &HashSet<String>) -> Vec<u32> {
        let n = self.contar_versiculos(libro, capitulo);
        let cap = self.textos_de(libro, capitulo);
        let mut aciertos = Vec::new();
        for v in 1..=n {
            let largo = cap
                .as_ref()
                .and_then(|c| c.get((v - 1) as usize))
                .is_some_and(|textos| {
                    textos.iter().any(|t| {
                        self.palabras_memo
                            .entry(t.clone())
                            .or_insert_with(|| palabras_largas(t))
                            .len()
                            >= 6
                    })
                });
            let umbral = if largo { 0.7 } else { 1.0 };
            if self.parecido(libro, capitulo, v, bolsa) >= umbral {
                aciertos.push(v);
            }
        }
        aciertos
    }
}

/// Detecta todas las citas bíblicas (y los descartes con su motivo) en un texto libre.
pub fn detectar_citas(fuente: &impl FuenteCitas, crudo: &str) -> ResultadoDeteccion {
    let texto = preprocesar_texto(crudo);
    let texto_chars: Vec<char> = texto.chars().collect();
    let flat: Vec<char> = texto_chars.iter().copied().map(a_plano_char).collect();
    let n_chars = flat.len();

    // Índices de saltos de línea y página una sola vez para no recorrer desde el inicio en cada cita.
    let mut saltos_linea = Vec::new();
    let mut saltos_pagina = Vec::new();
    for (idx, &ch) in texto_chars.iter().enumerate() {
        if ch == '\n' {
            saltos_linea.push(idx);
        } else if ch == '\u{000c}' {
            saltos_pagina.push(idx);
        }
    }
    let linea_en = |pos: usize| saltos_linea.partition_point(|&x| x < pos) + 1;
    let pagina_en = |pos: usize| saltos_pagina.partition_point(|&x| x < pos) + 1;
    let original = |a: usize, b: usize| -> String {
        let a = a.min(n_chars);
        let b = b.min(n_chars).max(a);
        let s: String = texto_chars[a..b].iter().collect();
        s.trim().to_string()
    };

    let mut motor = MotorCitas::nuevo(fuente);
    let tabla = tablas_citas();
    let mut encontradas: Vec<CitaDetectada> = Vec::new();
    let mut descartadas: Vec<Descartada> = Vec::new();

    let contexto_vacio = || Contexto {
        antes: String::new(),
        coincidencia: String::new(),
        despues: String::new(),
    };

    // 1. Pasada principal: nombres y abreviaturas de libros seguidos de capítulos/versículos.
    let mut scan = 0usize;
    while scan < n_chars {
        let Some(m) = intentar_libro_en(&flat, scan) else {
            scan += 1;
            continue;
        };
        scan = m.fin;

        let Some(libro) = libro_de(&m) else {
            continue;
        };
        let Some(mut cola) = leer_cola(&flat, m.fin) else {
            continue;
        };

        let pos = m.inicio;
        let after = &flat[cola.fin..(cola.fin + 30).min(n_chars)];
        let before = &flat[pos.saturating_sub(50)..pos];
        let clave = plegar_clave(&m.libro);
        let es_comun = tabla.palabras_comunes.contains(clave.as_str()) && m.ord.is_none();
        let es_persona =
            tabla.personas.contains(clave.as_str()) && m.ord.is_none() && m.santo.is_none();
        let mayuscula = m.primera_letra.is_uppercase() || m.primera_letra.is_ascii_digit();

        if cola.estilo == EstiloCola::Cero {
            descartadas.push(Descartada {
                pos,
                linea: linea_en(pos),
                pagina: 1,
                fuente: original(pos, cola.fin),
                motivo: "parece una hora (versículo 00)".to_string(),
                contexto: contexto_vacio(),
            });
            continue;
        }

        cola.partes = fusionar_partes(cola.partes);
        if motor.capitulos(libro) == 1 {
            cola.partes = cola
                .partes
                .into_iter()
                .map(|p| {
                    if p.desde.is_none() {
                        ParteCola {
                            capitulo: 1,
                            desde: Some(p.capitulo),
                            hasta: Some(p.hasta_capitulo.unwrap_or(p.capitulo)),
                            hasta_capitulo: None,
                            abierta: false,
                            un_capitulo: true,
                        }
                    } else {
                        p
                    }
                })
                .collect();
        }

        let refs: Vec<RefCita> = cola
            .partes
            .iter()
            .map(|p| RefCita {
                libro,
                capitulo: p.capitulo,
                desde: p.desde,
                hasta: p.hasta,
                hasta_capitulo: p.hasta_capitulo,
                abierta: p.abierta,
                un_capitulo: p.un_capitulo,
            })
            .collect();

        let malas: Vec<&RefCita> = refs.iter().filter(|r| !motor.es_valida(libro, r)).collect();
        if !malas.is_empty() {
            let lista = malas
                .iter()
                .map(|r| match r.desde {
                    Some(d) => format!("{}:{d}", r.capitulo),
                    None => format!("{}", r.capitulo),
                })
                .collect::<Vec<_>>()
                .join(", ");
            descartadas.push(Descartada {
                pos,
                linea: linea_en(pos),
                pagina: 1,
                fuente: original(pos, cola.fin),
                motivo: format!("no existe en la Biblia ({lista})"),
                contexto: contexto_vacio(),
            });
            continue;
        }

        if parece_hora_despues(after) || parece_hora_antes(before) {
            descartadas.push(Descartada {
                pos,
                linea: linea_en(pos),
                pagina: 1,
                fuente: original(pos, cola.fin),
                motivo: "parece una hora".to_string(),
                contexto: contexto_vacio(),
            });
            continue;
        }

        let mut motivos = Vec::new();
        let palabra = palabra_siguiente_minuscula(after);
        let solo_numero = cola.estilo == EstiloCola::Capitulo;
        let hay_en_antes = en_antes(before);

        if solo_numero {
            if let Some(ref pal) = palabra {
                if !tabla.palabras_cita.contains(pal.as_str()) {
                    let verbal =
                        tabla.verbos_cita.contains(pal.as_str()) || pal.ends_with("mos");
                    let plural =
                        pal.ends_with('s') && !tabla.no_plurales.contains(pal.as_str());
                    if tabla.cantidades.contains(pal.as_str())
                        || (!verbal && !hay_en_antes && (es_persona || es_comun || plural))
                    {
                        descartadas.push(Descartada {
                            pos,
                            linea: linea_en(pos),
                            pagina: 1,
                            fuente: original(pos, cola.fin),
                            motivo: format!("le sigue «{pal}»: parece una cantidad o una fecha"),
                            contexto: contexto_vacio(),
                        });
                        continue;
                    }
                    if !(verbal && hay_en_antes) || es_persona || es_comun {
                        motivos.push(format!("le sigue «{pal}»: ¿es la cita?"));
                    }
                }
            }
        }

        if !mayuscula {
            if (es_comun || es_persona) && solo_numero && !hay_en_antes {
                descartadas.push(Descartada {
                    pos,
                    linea: linea_en(pos),
                    pagina: 1,
                    fuente: original(pos, cola.fin),
                    motivo: "en minúsculas, dentro de una frase".to_string(),
                    contexto: contexto_vacio(),
                });
                continue;
            }
            if !(es_comun || es_persona) && solo_numero && !termina_el_del_en_de(before) {
                descartadas.push(Descartada {
                    pos,
                    linea: linea_en(pos),
                    pagina: 1,
                    fuente: original(pos, cola.fin),
                    motivo: "en minúsculas, dentro de una frase".to_string(),
                    contexto: contexto_vacio(),
                });
                continue;
            }
            if es_comun || es_persona {
                motivos.push("en minúsculas".to_string());
            }
        }

        if solo_numero && !refs[0].un_capitulo && motivos.is_empty()
            && !tiene_introduccion_capitulo(before, after) {
                motivos.push(
                    if es_persona || es_comun {
                        "capítulo entero de un libro que también es un nombre"
                    } else {
                        "capítulo entero sin más contexto"
                    }
                    .to_string(),
                );
            }

        if cola.estilo == EstiloCola::Coma {
            motivos.push("«3, 16»: se entendió capítulo 3, versículo 16".to_string());
        }
        if cola.estilo == EstiloCola::Espacio {
            let cap = refs[0].capitulo;
            let des = refs[0].desde.unwrap_or(0);
            motivos.push(format!(
                "«{cap} {des}»: se entendió capítulo {cap}, versículo {des}"
            ));
        }
        if cola.tiene_punto_y_coma {
            motivos.push(
                "«; 29-34» sin capítulo: se entendieron versículos del mismo capítulo".to_string(),
            );
        }
        if refs.iter().any(|r| r.abierta) {
            motivos.push("«ss» (y siguientes): ¿hasta dónde?".to_string());
        }

        let linea_antes = match before.iter().rposition(|&c| c == '\n') {
            Some(idx) => &before[idx + 1..],
            None => before,
        };
        let de_paso = es_cita_de_paso(before);
        let principal = !de_paso && es_inicio_linea_principal(linea_antes);
        let version = leer_version_despues(after);
        let confianza = if motivos.is_empty() {
            Confianza::Segura
        } else {
            Confianza::Revisar
        };

        encontradas.push(CitaDetectada {
            pos,
            fin: cola.fin,
            linea: linea_en(pos),
            pagina: 1,
            fuente: original(pos, cola.fin),
            referencias: refs,
            version,
            principal,
            de_paso,
            confianza,
            motivos,
            alternativa: None,
            texto: None,
            sugerencia: None,
            contexto: contexto_vacio(),
        });
    }

    // 2. Capítulo antes del libro: «cap. 3 de Colosenses», «el capítulo 13 de 1 Corintios».
    let mut scan = 0usize;
    while scan < n_chars {
        if scan > 0 && es_letra(flat[scan - 1]) {
            scan += 1;
            continue;
        }
        let kw = coincide_ci(&flat, scan, "capitulo")
            .or_else(|| coincide_ci(&flat, scan, "cap."))
            .or_else(|| coincide_ci(&flat, scan, "cap"));
        let Some(mut p) = kw else {
            scan += 1;
            continue;
        };
        saltar_espacios(&flat, &mut p);
        let Some((cap, _)) = leer_digitos_1_a_3(&flat, &mut p) else {
            scan += 1;
            continue;
        };
        let tras_num = p;
        saltar_espacios(&flat, &mut p);
        if p == tras_num {
            scan += 1;
            continue;
        }
        let Some(mut q) = coincide_ci(&flat, p, "del").or_else(|| coincide_ci(&flat, p, "de"))
        else {
            scan += 1;
            continue;
        };
        let tras_de = q;
        saltar_espacios(&flat, &mut q);
        if q == tras_de {
            scan += 1;
            continue;
        }

        // Prefijo opcional: «la carta a los », «epístola a », «el libro de », «evangelio de ».
        let fin_prefijo = {
            let mut r = q;
            // Rama carta/epístola
            let rama1 = (|| {
                let mut a = r;
                if let Some(mut b) = coincide_ci(&flat, a, "la") {
                    let b0 = b;
                    saltar_espacios(&flat, &mut b);
                    if b > b0 {
                        a = b;
                    }
                }
                let mut b = coincide_ci(&flat, a, "carta")
                    .or_else(|| coincide_ci(&flat, a, "epistola"))?;
                let b0 = b;
                saltar_espacios(&flat, &mut b);
                if b == b0 {
                    return None;
                }
                if let Some(mut c) = coincide_ci(&flat, b, "a") {
                    let c0 = c;
                    saltar_espacios(&flat, &mut c);
                    if c > c0 {
                        b = c;
                    }
                }
                if let Some(mut c) = coincide_ci(&flat, b, "los") {
                    let c0 = c;
                    saltar_espacios(&flat, &mut c);
                    if c > c0 {
                        b = c;
                    }
                }
                Some(b)
            })();
            // Rama libro/evangelio
            let rama2 = (|| {
                let mut a = r;
                if let Some(mut b) = coincide_ci(&flat, a, "el") {
                    let b0 = b;
                    saltar_espacios(&flat, &mut b);
                    if b > b0 {
                        a = b;
                    }
                }
                let mut b = coincide_ci(&flat, a, "libro")
                    .or_else(|| coincide_ci(&flat, a, "evangelio"))?;
                let b0 = b;
                saltar_espacios(&flat, &mut b);
                if b == b0 {
                    return None;
                }
                let mut c = coincide_ci(&flat, b, "de")?;
                let c0 = c;
                saltar_espacios(&flat, &mut c);
                if c == c0 {
                    return None;
                }
                Some(c)
            })();
            if let Some(b) = rama1.or(rama2) {
                r = b;
            }
            r
        };

        let r_start = scan;
        scan = fin_prefijo;
        let Some(m) = intentar_libro_en(&flat, fin_prefijo) else {
            continue;
        };
        let Some(libro) = libro_de(&m) else {
            continue;
        };
        let r_cita = RefCita {
            libro,
            capitulo: cap,
            desde: None,
            hasta: None,
            hasta_capitulo: None,
            abierta: false,
            un_capitulo: false,
        };
        if !motor.es_valida(libro, &r_cita) {
            continue;
        }
        let fin = m.fin;
        if encontradas.iter().any(|c| c.pos < fin && r_start < c.fin) {
            continue;
        }
        encontradas.push(CitaDetectada {
            pos: r_start,
            fin,
            linea: linea_en(r_start),
            pagina: 1,
            fuente: original(r_start, fin),
            referencias: vec![r_cita],
            version: None,
            principal: true,
            de_paso: false,
            confianza: Confianza::Segura,
            motivos: Vec::new(),
            alternativa: None,
            texto: None,
            sugerencia: None,
            contexto: contexto_vacio(),
        });
    }
    encontradas.sort_by_key(|c| c.pos);

    // 3. Sin libro, entre paréntesis: «(25:22)», «(cf 12 :5-11, 17-19)».
    let mut sueltas_paren: Vec<CitaDetectada> = Vec::new();
    let mut scan = 0usize;
    while scan < n_chars {
        if flat[scan] != '(' {
            scan += 1;
            continue;
        }
        let r_start = scan;
        let mut p = scan + 1;
        saltar_espacios(&flat, &mut p);
        if let Some(mut q) = coincide_ci(&flat, p, "cf.")
            .or_else(|| coincide_ci(&flat, p, "cf"))
        {
            saltar_espacios(&flat, &mut q);
            p = q;
        } else if let Some(mut q) = coincide_ci(&flat, p, "ver")
            .or_else(|| coincide_ci(&flat, p, "vease"))
            .or_else(|| coincide_ci(&flat, p, "véase"))
        {
            let q0 = q;
            saltar_espacios(&flat, &mut q);
            if q > q0 {
                p = q;
            }
        }
        // Lookahead `(?=\d{1,3}\s*:\s*\d)`
        let mut lk = p;
        let hay_cv = leer_digitos_1_a_3(&flat, &mut lk).is_some() && {
            saltar_espacios(&flat, &mut lk);
            flat.get(lk) == Some(&':') && {
                lk += 1;
                saltar_espacios(&flat, &mut lk);
                flat.get(lk).is_some_and(char::is_ascii_digit)
            }
        };
        if !hay_cv {
            scan += 1;
            continue;
        }
        let at = p;
        scan = at;
        if encontradas.iter().any(|c| c.pos <= at && at < c.fin) {
            continue;
        }
        let Some(prev) = encontradas.iter().rfind(|c| c.fin <= r_start) else {
            continue;
        };
        let Some(cola) = leer_cola(&flat, at) else {
            continue;
        };
        if cola.estilo != EstiloCola::Fuerte {
            continue;
        }
        let libro = prev.referencias[0].libro;
        let refs: Vec<RefCita> = cola
            .partes
            .iter()
            .map(|pt| RefCita {
                libro,
                capitulo: pt.capitulo,
                desde: pt.desde,
                hasta: pt.hasta,
                hasta_capitulo: pt.hasta_capitulo,
                abierta: pt.abierta,
                un_capitulo: pt.un_capitulo,
            })
            .collect();
        if !refs.iter().all(|x| motor.es_valida(libro, x)) {
            continue;
        }
        sueltas_paren.push(CitaDetectada {
            pos: at,
            fin: cola.fin,
            linea: linea_en(at),
            pagina: 1,
            fuente: original(at, cola.fin),
            referencias: refs,
            version: None,
            principal: false,
            de_paso: true,
            confianza: Confianza::Revisar,
            motivos: vec![format!("sin libro: se entendió el de «{}»", prev.fuente)],
            alternativa: None,
            texto: None,
            sugerencia: None,
            contexto: contexto_vacio(),
        });
    }
    encontradas.extend(sueltas_paren);
    encontradas.sort_by_key(|c| c.pos);

    // 4. Versículos relativos: «v. 18», «vv. 20-22», «versículos 4,7 y 8», «versículo 29 de Marcos 7».
    let mut relativas: Vec<CitaDetectada> = Vec::new();
    let mut scan = 0usize;
    while scan < n_chars {
        if scan > 0 && es_letra(flat[scan - 1]) {
            scan += 1;
            continue;
        }
        let kw = coincide_ci(&flat, scan, "versiculos")
            .or_else(|| coincide_ci(&flat, scan, "versiculo"))
            .or_else(|| coincide_ci(&flat, scan, "vers."))
            .or_else(|| coincide_ci(&flat, scan, "vv."))
            .or_else(|| coincide_ci(&flat, scan, "v."));
        let Some(mut p) = kw else {
            scan += 1;
            continue;
        };
        let r_start = scan;
        saltar_horiz(&flat, &mut p);
        let Some((n1, _)) = leer_digitos_1_a_3(&flat, &mut p) else {
            scan += 1;
            continue;
        };
        let mut lista: Vec<(u32, u32)> = vec![(n1, n1)];
        loop {
            let guardado = p;
            saltar_horiz(&flat, &mut p);
            if p >= n_chars {
                p = guardado;
                break;
            }
            let (sep_es_rango, avance) = if flat[p] == ',' {
                (false, Some(p + 1))
            } else if es_guion(flat[p]) {
                (true, Some(p + 1))
            } else if let Some(q) = coincide_ci(&flat, p, "al") {
                (true, Some(q))
            } else if flat[p].eq_ignore_ascii_case(&'y') {
                (false, Some(p + 1))
            } else if flat[p].eq_ignore_ascii_case(&'a') {
                (true, Some(p + 1))
            } else {
                (false, None)
            };
            let Some(mut q) = avance else {
                p = guardado;
                break;
            };
            saltar_horiz(&flat, &mut q);
            if let Some((num, _)) = leer_digitos_1_a_3(&flat, &mut q) {
                if no_sigue_digito(&flat, q) {
                    if sep_es_rango {
                        if let Some(ult) = lista.last_mut() {
                            ult.1 = num;
                        }
                    } else {
                        lista.push((num, num));
                    }
                    p = q;
                    continue;
                }
            }
            p = guardado;
            break;
        }

        let fin = p;
        scan = fin;
        if encontradas.iter().any(|c| c.pos <= r_start && r_start < c.fin) {
            continue;
        }

        let armar = |libro: u32, capitulo: u32| -> Vec<RefCita> {
            fusionar_refs(
                lista
                    .iter()
                    .map(|&(d, h)| RefCita {
                        libro,
                        capitulo,
                        desde: Some(d),
                        hasta: Some(h),
                        hasta_capitulo: None,
                        abierta: false,
                        un_capitulo: false,
                    })
                    .collect(),
            )
        };

        // Con el libro detrás: «versículo 29 de Marcos 7», «del capítulo 8 de Lucas».
        let cola_libro = {
            let vent = &flat[fin..(fin + 40).min(n_chars)];
            let mut q = 0usize;
            saltar_espacios(vent, &mut q);
            if q == 0 {
                None
            } else {
                let mut cap_explicito = None;
                if let Some(mut r) = coincide_ci(vent, q, "del") {
                    let r0 = r;
                    saltar_espacios(vent, &mut r);
                    if r > r0 {
                        if let Some(mut s) = coincide_ci(vent, r, "capitulo")
                            .or_else(|| coincide_ci(vent, r, "cap."))
                            .or_else(|| coincide_ci(vent, r, "cap"))
                        {
                            saltar_espacios(vent, &mut s);
                            if let Some((c_num, _)) = leer_digitos_1_a_3(vent, &mut s) {
                                let s0 = s;
                                saltar_espacios(vent, &mut s);
                                if s > s0 {
                                    cap_explicito = Some(c_num);
                                    q = s;
                                }
                            }
                        }
                    }
                }
                coincide_ci(vent, q, "de")
                    .or_else(|| coincide_ci(vent, q, "en"))
                    .and_then(|mut r| {
                        let r0 = r;
                        saltar_espacios(vent, &mut r);
                        if r == r0 {
                            return None;
                        }
                        // Opcional `el libro de `
                        if let Some(mut s) = coincide_ci(vent, r, "el") {
                            let s0 = s;
                            saltar_espacios(vent, &mut s);
                            if s > s0 {
                                if let Some(mut t) = coincide_ci(vent, s, "libro") {
                                    let t0 = t;
                                    saltar_espacios(vent, &mut t);
                                    if t > t0 {
                                        if let Some(mut u) = coincide_ci(vent, t, "de") {
                                            let u0 = u;
                                            saltar_espacios(vent, &mut u);
                                            if u > u0 {
                                                r = u;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Some((cap_explicito, fin + r))
                    })
            }
        };

        let mut resuelta_con_libro = false;
        if let Some((cap_explicito, pos_libro)) = cola_libro {
            if let Some(m) = intentar_libro_en(&flat, pos_libro) {
                if let Some(libro) = libro_de(&m) {
                    let mut p_cap = m.fin;
                    saltar_espacios(&flat, &mut p_cap);
                    let cap_despues = leer_digitos_1_a_3(&flat, &mut p_cap).and_then(|(c, _)| {
                        if !no_sigue_digito(&flat, p_cap) {
                            return None;
                        }
                        let mut chk = p_cap;
                        saltar_espacios(&flat, &mut chk);
                        if matches!(flat.get(chk), Some(':' | '.')) {
                            chk += 1;
                            saltar_espacios(&flat, &mut chk);
                            if flat.get(chk).is_some_and(char::is_ascii_digit) {
                                return None;
                            }
                        }
                        Some((c, p_cap))
                    });
                    let capitulo = cap_explicito
                        .or_else(|| cap_despues.map(|(c, _)| c))
                        .or_else(|| (motor.capitulos(libro) == 1).then_some(1));
                    if let Some(cap) = capitulo {
                        let refs = armar(libro, cap);
                        let nuevo_fin = if cap_explicito.is_some() {
                            m.fin
                        } else {
                            cap_despues.map_or(m.fin, |(_, f)| f)
                        };
                        if refs.iter().all(|x| motor.es_valida(x.libro, x)) {
                            // La cita del libro que se leyó por separado es la misma: fuera.
                            encontradas.retain(|c| !(c.pos < nuevo_fin && c.fin > r_start));
                            encontradas.push(CitaDetectada {
                                pos: r_start,
                                fin: nuevo_fin,
                                linea: linea_en(r_start),
                                pagina: 1,
                                fuente: original(r_start, nuevo_fin),
                                referencias: refs,
                                version: None,
                                principal: true,
                                de_paso: false,
                                confianza: Confianza::Segura,
                                motivos: Vec::new(),
                                alternativa: None,
                                texto: None,
                                sugerencia: None,
                                contexto: contexto_vacio(),
                            });
                            encontradas.sort_by_key(|c| c.pos);
                            resuelta_con_libro = true;
                        }
                    }
                }
            }
        }
        if resuelta_con_libro {
            continue;
        }

        // Sin libro: deducido de la cita anterior o del último «Texto:» / «Leer».
        let prev_idx = encontradas.iter().rposition(|c| c.fin <= r_start);
        let ancla_idx = encontradas
            .iter()
            .rposition(|c| c.fin <= r_start && c.principal);
        let Some(p_idx) = prev_idx else {
            descartadas.push(Descartada {
                pos: r_start,
                linea: linea_en(r_start),
                pagina: 1,
                fuente: original(r_start, fin),
                motivo: "versículo suelto sin una cita antes".to_string(),
                contexto: contexto_vacio(),
            });
            continue;
        };

        let mut candidatos: Vec<(usize, Vec<RefCita>)> = Vec::new();
        for idx_opt in [ancla_idx, Some(p_idx)] {
            let Some(idx) = idx_opt else { continue };
            let Some(ult_ref) = encontradas[idx].referencias.last() else {
                continue;
            };
            let refs = armar(ult_ref.libro, ult_ref.hasta_capitulo.unwrap_or(ult_ref.capitulo));
            if !refs.iter().all(|x| motor.es_valida(x.libro, x)) {
                continue;
            }
            let clave_par = (refs[0].libro, refs[0].capitulo);
            if !candidatos
                .iter()
                .any(|(_, rs)| (rs[0].libro, rs[0].capitulo) == clave_par)
            {
                candidatos.push((idx, refs));
            }
        }

        if candidatos.is_empty() {
            descartadas.push(Descartada {
                pos: r_start,
                linea: linea_en(r_start),
                pagina: 1,
                fuente: original(r_start, fin),
                motivo: "ese versículo no existe en el capítulo de la cita anterior".to_string(),
                contexto: contexto_vacio(),
            });
            continue;
        }

        let prev_de_paso = encontradas[p_idx].de_paso;
        let elegida_pos = if prev_de_paso {
            ancla_idx
                .and_then(|ai| candidatos.iter().position(|(idx, _)| *idx == ai))
                .unwrap_or(0)
        } else {
            candidatos
                .iter()
                .position(|(idx, _)| *idx == p_idx)
                .unwrap_or(0)
        };
        let (elegida_idx, elegida_refs) = candidatos[elegida_pos].clone();
        let otra = candidatos
            .iter()
            .enumerate()
            .find(|(k, _)| *k != elegida_pos)
            .map(|(_, par)| par.clone());

        let motivo = match &otra {
            Some((otra_idx, _)) => format!(
                "deducido de «{}» (¿o de «{}»?)",
                encontradas[elegida_idx].fuente, encontradas[*otra_idx].fuente
            ),
            None => format!("deducido de «{}»", encontradas[elegida_idx].fuente),
        };
        relativas.push(CitaDetectada {
            pos: r_start,
            fin,
            linea: linea_en(r_start),
            pagina: 1,
            fuente: original(r_start, fin),
            referencias: elegida_refs,
            version: None,
            principal: false,
            de_paso: false,
            confianza: Confianza::Revisar,
            motivos: vec![motivo],
            alternativa: otra.map(|(_, rs)| rs),
            texto: None,
            sugerencia: None,
            contexto: contexto_vacio(),
        });
    }
    encontradas.extend(relativas);
    encontradas.sort_by_key(|c| c.pos);

    // 5. Comparación con el texto copiado junto a la cita.
    let limites: Vec<(usize, usize)> = encontradas.iter().map(|c| (c.pos, c.fin)).collect();
    for k in 0..encontradas.len() {
        let next_pos = limites.get(k + 1).map_or(n_chars, |&(p, _)| p);
        let prev_fin = if k > 0 { limites[k - 1].1 } else { 0 };
        let c_pos = limites[k].0;
        let c_fin = limites[k].1;

        let after = &flat[c_fin..next_pos.min(c_fin + 700)];
        let before = &flat[prev_fin.max(c_pos.saturating_sub(400))..c_pos];
        let bolsa = extraer_copiado(after, before, false);
        let bolsa_estricta = extraer_copiado(after, before, true);

        let primera = encontradas[k].referencias[0].clone();
        let mut listados: Vec<(u32, u32)> = Vec::new();
        for x in &encontradas[k].referencias {
            if let Some(d) = x.desde {
                let h = if x.hasta_capitulo.is_some() {
                    d
                } else {
                    x.hasta.unwrap_or(d)
                };
                for v in d..=h {
                    listados.push((x.capitulo, v));
                }
            }
        }

        if !listados.is_empty() && listados.len() <= 12 {
            let mut mejor = 0.0f64;
            for &(ch, v) in &listados {
                let p = motor.parecido(primera.libro, ch, v, &bolsa);
                if p > mejor {
                    mejor = p;
                }
            }
            if mejor >= 0.6 {
                encontradas[k].texto = Some("coincide".to_string());
                continue;
            }
            let alt_nota = match &encontradas[k].alternativa {
                Some(alt_refs) => {
                    let mut max_a = 0.0f64;
                    for x in alt_refs {
                        if let Some(d) = x.desde {
                            if motor.versiculos_en(x.libro, x.capitulo, &bolsa).contains(&d) {
                                let sc = motor.parecido(x.libro, x.capitulo, d, &bolsa);
                                if sc > max_a {
                                    max_a = sc;
                                }
                            }
                        }
                    }
                    max_a
                }
                None => 0.0,
            };
            if alt_nota >= 0.7 && alt_nota > mejor + 0.3 {
                if let Some(alt_refs) = encontradas[k].alternativa.clone() {
                    encontradas[k].referencias = alt_refs;
                    encontradas[k].motivos =
                        vec!["deducido por el texto copiado, que es de este pasaje".to_string()];
                    encontradas[k].texto = Some("coincide".to_string());
                    continue;
                }
            }
            let aciertos = motor.versiculos_en(primera.libro, primera.capitulo, &bolsa_estricta);
            if !aciertos.is_empty()
                && !aciertos
                    .iter()
                    .any(|&v| listados.iter().any(|&(ch, x)| ch == primera.capitulo && x == v))
            {
                let lista_v = aciertos
                    .iter()
                    .take(3)
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                let aviso = format!("el texto copiado es del versículo {lista_v}");
                encontradas[k].texto = Some(aviso.clone());
                encontradas[k].confianza = Confianza::Revisar;
                encontradas[k].motivos.push(aviso);
            }
        } else if primera.desde.is_none() && primera.hasta_capitulo.is_none() {
            let aciertos = motor.versiculos_en(primera.libro, primera.capitulo, &bolsa);
            if !aciertos.is_empty() && aciertos.len() <= 8 {
                if let (Some(&min_v), Some(&max_v)) = (aciertos.iter().min(), aciertos.iter().max())
                {
                    encontradas[k].sugerencia = Some(Sugerencia {
                        desde: min_v,
                        hasta: max_v,
                    });
                    encontradas[k].confianza = Confianza::Revisar;
                    let desc = if min_v == max_v {
                        format!("el versículo {min_v}")
                    } else {
                        format!("los versículos {min_v}-{max_v}")
                    };
                    encontradas[k]
                        .motivos
                        .push(format!("el texto que sigue es de {desc}: ¿solo esos?"));
                }
            }
        }
    }

    descartadas.sort_by_key(|d| d.pos);

    for c in &mut encontradas {
        c.pagina = pagina_en(c.pos);
        c.contexto = construir_contexto(&texto_chars, c.pos, c.fin);
    }
    for d in &mut descartadas {
        let fin_d = d.pos + d.fuente.chars().count();
        d.pagina = pagina_en(d.pos);
        d.contexto = construir_contexto(&texto_chars, d.pos, fin_d);
    }

    ResultadoDeteccion {
        encontradas,
        descartadas,
    }
}

/// Etiqueta legible de una referencia detectada («Juan 3:16-18», «Mateo 5–7», «Hebreos 11:1 y siguientes»).
pub fn etiqueta_cita(r: &RefCita) -> String {
    let nombre = libro_canon(r.libro).map_or("", |b| b.nombre);
    let Some(desde) = r.desde else {
        return match r.hasta_capitulo {
            Some(hc) => format!("{nombre} {}–{hc}", r.capitulo),
            None => format!("{nombre} {}", r.capitulo),
        };
    };
    let hasta = r.hasta.unwrap_or(desde);
    if let Some(hc) = r.hasta_capitulo {
        return format!("{nombre} {}:{desde}–{hc}:{hasta}", r.capitulo);
    }
    let rango = if hasta > desde {
        format!("-{hasta}")
    } else {
        String::new()
    };
    let sufijo = if r.abierta { " y siguientes" } else { "" };
    format!("{nombre} {}:{desde}{rango}{sufijo}", r.capitulo)
}

/// Despliega una cita en las referencias por capítulo que se añaden al orden del culto.
pub fn referencias_orden<F>(r: &RefCita, mut contar: F) -> Vec<Referencia>
where
    F: FnMut(u32, u32) -> u32,
{
    let pieza = |capitulo: u32, desde: u32, hasta: u32| Referencia {
        libro: r.libro,
        capitulo,
        versiculo_inicio: desde,
        versiculo_fin: hasta,
    };
    let Some(desde) = r.desde else {
        let ultimo = r.hasta_capitulo.unwrap_or(r.capitulo);
        return (r.capitulo..=ultimo)
            .map(|c| pieza(c, 1, contar(r.libro, c)))
            .collect();
    };
    let hasta = r.hasta.unwrap_or(desde);
    let Some(hc) = r.hasta_capitulo else {
        let fin = if r.abierta {
            contar(r.libro, r.capitulo)
        } else {
            hasta
        };
        return vec![pieza(r.capitulo, desde, fin)];
    };
    (r.capitulo..=hc)
        .enumerate()
        .map(|(k, c)| {
            let v_ini = if k == 0 { desde } else { 1 };
            let v_fin = if c == hc { hasta } else { contar(r.libro, c) };
            pieza(c, v_ini, v_fin)
        })
        .collect()
}

/// Agrupa las citas detectadas para la pantalla de revisión (una vez cada cita, con sus opciones y páginas).
pub fn revisar_citas(fuente: &impl FuenteCitas, texto: &str) -> RevisionCitas {
    let ResultadoDeteccion {
        encontradas,
        descartadas,
    } = detectar_citas(fuente, texto);

    let mut cache_formas: HashMap<u32, Option<Vec<u32>>> = HashMap::new();
    let mut contar = |libro: u32, capitulo: u32| -> u32 {
        if capitulo == 0 {
            return 0;
        }
        let forma = cache_formas
            .entry(libro)
            .or_insert_with(|| fuente.forma(libro));
        forma
            .as_ref()
            .and_then(|v| v.get((capitulo - 1) as usize).copied())
            .unwrap_or(0)
    };

    let mut opcion = |refs: &[RefCita]| -> OpcionRevision {
        let etiqueta = refs.iter().map(etiqueta_cita).collect::<Vec<_>>().join(" · ");
        let mut orden = Vec::new();
        for r in refs {
            orden.extend(referencias_orden(r, &mut contar));
        }
        OpcionRevision { etiqueta, orden }
    };

    let mut elementos: Vec<ElementoRevision> = Vec::new();
    let mut vistas: HashMap<String, usize> = HashMap::new();
    let mut max_pagina = 1usize;

    for c in &encontradas {
        if c.pagina > max_pagina {
            max_pagina = c.pagina;
        }
        let mut opciones = Vec::new();
        if let Some(sug) = c.sugerencia {
            let mut r0 = c.referencias[0].clone();
            r0.desde = Some(sug.desde);
            r0.hasta = Some(sug.hasta);
            opciones.push(opcion(&[r0]));
        }
        opciones.push(opcion(&c.referencias));
        if c.referencias.iter().any(|r| r.abierta) {
            let cerradas: Vec<RefCita> = c
                .referencias
                .iter()
                .map(|r| {
                    let mut copia = r.clone();
                    copia.abierta = false;
                    copia
                })
                .collect();
            opciones.push(opcion(&cerradas));
        }
        if let Some(ref alt) = c.alternativa {
            opciones.push(opcion(alt));
        }

        let mut motivos = c.motivos.clone();
        let total_versos: u32 = opciones[0]
            .orden
            .iter()
            .map(|r| r.versiculo_fin.saturating_sub(r.versiculo_inicio) + 1)
            .sum();
        if total_versos > 40 {
            motivos.push(format!("son {total_versos} versículos"));
        }

        let clave = opciones[0].etiqueta.clone();
        if let Some(&idx) = vistas.get(&clave) {
            let gemelo = &mut elementos[idx];
            gemelo.veces += 1;
            if c.confianza == Confianza::Segura && gemelo.confianza != Confianza::Segura {
                gemelo.confianza = Confianza::Segura;
                gemelo.motivos.clear();
            }
            continue;
        }

        let id = format!("c{}", elementos.len() + 1);
        let id_version = c
            .version
            .as_deref()
            .and_then(|s| fuente.version_por_sigla(s));
        let idx = elementos.len();
        elementos.push(ElementoRevision {
            id,
            pagina: c.pagina,
            linea: c.linea,
            contexto: c.contexto.clone(),
            opciones,
            confianza: c.confianza,
            motivos,
            comprobada: c.texto.as_deref() == Some("coincide"),
            de_paso: c.de_paso,
            veces: 1,
            version: c.version.clone(),
            id_version,
        });
        vistas.insert(clave, idx);
    }

    let descartadas_rev: Vec<DescartadaRevision> = descartadas
        .into_iter()
        .map(|d| {
            if d.pagina > max_pagina {
                max_pagina = d.pagina;
            }
            DescartadaRevision {
                pagina: d.pagina,
                linea: d.linea,
                contexto: d.contexto,
                motivo: d.motivo,
            }
        })
        .collect();

    RevisionCitas {
        elementos,
        descartadas: descartadas_rev,
        paginas: max_pagina,
    }
}
