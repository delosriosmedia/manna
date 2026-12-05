//! Los 66 libros canónicos, sus abreviaturas, ordinales y búsqueda de libro por nombre.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Metadatos canónicos de un libro bíblico (número 1-66, nombre y abreviatura).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LibroCanon {
    pub n: u32,
    #[serde(rename = "name")]
    pub nombre: &'static str,
    #[serde(rename = "abbr")]
    pub abreviatura: &'static str,
}

/// Los 66 libros en orden canónico: `[nombre, abreviatura, ...otras formas]`.
/// Es la única lista: la comparten la cita rápida (`buscar_libro`) y el detector de citas.
pub const FORMAS_LIBROS: &[&[&str]] = &[
    &["Génesis", "Gn", "gen", "ge", "Gén"],
    &["Éxodo", "Éx", "exo", "exod", "Ex"],
    &["Levítico", "Lv", "lev"],
    &["Números", "Nm", "num", "nu", "Núm"],
    &["Deuteronomio", "Dt", "deut", "deu"],
    &["Josué", "Jos"],
    &["Jueces", "Jue", "jc", "juec"],
    &["Rut", "Rt", "ruth"],
    &["1 Samuel", "1 S", "1sam", "1sa", "1sm"],
    &["2 Samuel", "2 S", "2sam", "2sa", "2sm"],
    &["1 Reyes", "1 R", "1re", "1rey"],
    &["2 Reyes", "2 R", "2re", "2rey"],
    &["1 Crónicas", "1 Cr", "1cro", "1cron"],
    &["2 Crónicas", "2 Cr", "2cro", "2cron"],
    &["Esdras", "Esd"],
    &["Nehemías", "Neh", "ne"],
    &["Ester", "Est"],
    &["Job", "Job", "jb"],
    &["Salmos", "Sal", "salmo", "slm", "sl", "ps"],
    &["Proverbios", "Pr", "prov", "pro", "prv"],
    &["Eclesiastés", "Ec", "ecl", "ecles", "ecle", "qo"],
    &["Cantares", "Cnt", "cant", "cantar", "Cantar de los Cantares"],
    &["Isaías", "Is", "isa"],
    &["Jeremías", "Jer", "jr"],
    &["Lamentaciones", "Lm", "lam"],
    &["Ezequiel", "Ez", "eze", "ezeq"],
    &["Daniel", "Dn", "dan"],
    &["Oseas", "Os", "ose"],
    &["Joel", "Jl"],
    &["Amós", "Am"],
    &["Abdías", "Abd", "ab"],
    &["Jonás", "Jon"],
    &["Miqueas", "Mi", "miq"],
    &["Nahúm", "Nah", "na"],
    &["Habacuc", "Hab"],
    &["Sofonías", "Sof"],
    &["Hageo", "Hag", "ageo"],
    &["Zacarías", "Zac"],
    &["Malaquías", "Mal", "ml"],
    &["Mateo", "Mt", "mat"],
    &["Marcos", "Mr", "mc", "mar", "mrc"],
    &["Lucas", "Lc", "luc"],
    &["Juan", "Jn"],
    &["Hechos", "Hch", "hech", "hec", "Hechos de los Apóstoles"],
    &["Romanos", "Ro", "rom", "rm"],
    &["1 Corintios", "1 Co", "1cor", "1corin"],
    &["2 Corintios", "2 Co", "2cor", "2corin"],
    &["Gálatas", "Gá", "gal", "ga"],
    &["Efesios", "Ef", "efe", "efes"],
    &["Filipenses", "Fil", "flp", "filip"],
    &["Colosenses", "Col"],
    &["1 Tesalonicenses", "1 Ts", "1tes", "1tesal"],
    &["2 Tesalonicenses", "2 Ts", "2tes", "2tesal"],
    &["1 Timoteo", "1 Ti", "1tim", "1tm"],
    &["2 Timoteo", "2 Ti", "2tim", "2tm"],
    &["Tito", "Tit", "tt"],
    &["Filemón", "Flm", "filem"],
    &["Hebreos", "He", "heb", "hebr"],
    &["Santiago", "Stg", "sant", "stgo", "sgo"],
    &["1 Pedro", "1 P", "1pe", "1ped"],
    &["2 Pedro", "2 P", "2pe", "2ped"],
    &["1 Juan", "1 Jn"],
    &["2 Juan", "2 Jn"],
    &["3 Juan", "3 Jn"],
    &["Judas", "Jud"],
    &["Apocalipsis", "Ap", "apoc", "apo"],
];

/// Los 66 libros canónicos con número, nombre y abreviatura.
pub const CANON: [LibroCanon; 66] = construir_canon();

const fn construir_canon() -> [LibroCanon; 66] {
    let mut salida = [LibroCanon {
        n: 0,
        nombre: "",
        abreviatura: "",
    }; 66];
    let mut i = 0;
    while i < 66 {
        salida[i] = LibroCanon {
            n: (i + 1) as u32,
            nombre: FORMAS_LIBROS[i][0],
            abreviatura: FORMAS_LIBROS[i][1],
        };
        i += 1;
    }
    salida
}

/// Abdías, Filemón, 2 Juan, 3 Juan y Judas.
pub const LIBROS_UN_CAPITULO: [u32; 5] = [31, 57, 63, 64, 65];

pub fn es_de_un_capitulo(libro: u32) -> bool {
    LIBROS_UN_CAPITULO.contains(&libro)
}

/// Devuelve el libro canónico para un número 1-66.
pub fn libro_canon(n: u32) -> Option<LibroCanon> {
    if (1..=66).contains(&n) {
        Some(CANON[(n - 1) as usize])
    } else {
        None
    }
}

/// Minúsculas sin tildes (conservando espacios y signos).
pub fn normalizar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    for ch in texto.nfd() {
        if ('\u{0300}'..='\u{036f}').contains(&ch) {
            continue;
        }
        for low in ch.to_lowercase() {
            salida.push(low);
        }
    }
    salida
}

fn clave(texto: &str) -> String {
    normalizar(texto)
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect()
}

// Ordenados de mayor a menor longitud para probar los más largos antes que los cortos.
const ORDINALES: &[(&str, u32)] = &[
    ("primera", 1),
    ("primero", 1),
    ("segunda", 2),
    ("segundo", 2),
    ("tercera", 3),
    ("tercero", 3),
    ("primer", 1),
    ("tercer", 3),
    ("1era", 1),
    ("1ero", 1),
    ("3era", 3),
    ("3ero", 3),
    ("1ra", 1),
    ("1ro", 1),
    ("1er", 1),
    ("2da", 2),
    ("2do", 2),
    ("3ra", 3),
    ("3ro", 3),
    ("3er", 3),
    ("iii", 3),
    ("1ª", 1),
    ("1º", 1),
    ("2ª", 2),
    ("2º", 2),
    ("3ª", 3),
    ("3º", 3),
    ("1a", 1),
    ("1o", 1),
    ("2a", 2),
    ("2o", 2),
    ("3a", 3),
    ("3o", 3),
    ("ii", 2),
    ("1", 1),
    ("2", 2),
    ("3", 3),
    ("i", 1),
];

const ORDINALES_PEGADOS: &[(&str, u32)] = &[
    ("1era", 1),
    ("1ero", 1),
    ("3era", 3),
    ("3ero", 3),
    ("1ra", 1),
    ("1ro", 1),
    ("2da", 2),
    ("2do", 2),
    ("3ra", 3),
    ("3ro", 3),
    ("1ª", 1),
    ("1º", 1),
    ("2ª", 2),
    ("2º", 2),
    ("3ª", 3),
    ("3º", 3),
];

/// Traduce un ordinal ya normalizado («1ra», «iii», «primera»…) a 1, 2 o 3.
pub fn ordinal_de(texto: &str) -> Option<u32> {
    let normal = normalizar(texto);
    ORDINALES
        .iter()
        .find(|&&(k, _)| k == normal)
        .map(|&(_, n)| n)
}

struct IndiceCanon {
    exactas: HashMap<String, u32>,
    claves_nombre: Vec<(String, u32)>,
}

fn indice_canon() -> &'static IndiceCanon {
    static INDICE: OnceLock<IndiceCanon> = OnceLock::new();
    INDICE.get_or_init(|| {
        let mut exactas = HashMap::new();
        for (i, formas) in FORMAS_LIBROS.iter().enumerate() {
            let n = (i + 1) as u32;
            for &forma in *formas {
                exactas.entry(clave(forma)).or_insert(n);
            }
        }
        let claves_nombre = CANON
            .iter()
            .map(|b| (clave(b.nombre), b.n))
            .collect();
        IndiceCanon {
            exactas,
            claves_nombre,
        }
    })
}

fn reemplazar_prefijo_ordinal(plano: &str) -> String {
    let resto = plano.trim_start();

    // Rama 1: ordinal con punto opcional y al menos un espacio, más «de» o «a» opcional.
    for &(ord, num) in ORDINALES {
        if let Some(tras_ord) = resto.strip_prefix(ord) {
            let tras_punto = tras_ord.strip_prefix('.').unwrap_or(tras_ord);
            let tras_esp = tras_punto.trim_start();
            if tras_esp.len() < tras_punto.len() {
                let final_resto = if let Some(d) = tras_esp.strip_prefix("de") {
                    let d2 = d.trim_start();
                    if d2.len() < d.len() { d2 } else { tras_esp }
                } else if let Some(a) = tras_esp.strip_prefix('a') {
                    let a2 = a.trim_start();
                    if a2.len() < a.len() { a2 } else { tras_esp }
                } else {
                    tras_esp
                };
                return format!("{num} {final_resto}");
            }
        }
    }

    // Rama 2: ordinal con sufijo («1ra», «1ª»…) aunque vaya pegado al libro sin espacio.
    for &(ord, num) in ORDINALES_PEGADOS {
        if let Some(tras_ord) = resto.strip_prefix(ord) {
            let tras_punto = tras_ord.strip_prefix('.').unwrap_or(tras_ord);
            let final_resto = tras_punto.trim_start();
            return format!("{num} {final_resto}");
        }
    }

    plano.to_string()
}

/// Devuelve el número de libro (1-66) para un nombre, abreviatura o prefijo sin tildes.
pub fn buscar_libro(entrada: &str) -> Option<u32> {
    let plano = reemplazar_prefijo_ordinal(&normalizar(entrada));
    let k: String = plano
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect();
    if k.is_empty() {
        return None;
    }
    let idx = indice_canon();
    if let Some(&n) = idx.exactas.get(&k) {
        return Some(n);
    }
    if k.chars().count() < 2 {
        return None;
    }
    idx.claves_nombre
        .iter()
        .find(|(nombre, _)| nombre.starts_with(&k))
        .map(|&(_, n)| n)
}
