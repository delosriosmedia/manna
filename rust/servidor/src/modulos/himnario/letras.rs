//! Lectura de letras del himnario (`server/modules/hymns/lyrics.js`): admite archivos `.md` y `.txt`
//! escritos a mano o exportados desde Word, con categorías, títulos numerados y partes.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parte {
    #[serde(rename = "label")]
    pub etiqueta: String,
    #[serde(rename = "lines")]
    pub lineas: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HimnoLeido {
    pub numero: u32,
    pub titulo: String,
    pub partes: Vec<Parte>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoriaLeida {
    pub nombre: String,
    pub numeros: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvisoLetra {
    pub linea: Option<usize>,
    pub numero: Option<u32>,
    pub problema: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LetrasLeidas {
    pub libro: Option<String>,
    pub categorias: Vec<CategoriaLeida>,
    pub himnos: Vec<HimnoLeido>,
    pub avisos: Vec<AvisoLetra>,
}

const PREFIJOS_PARTE: [&str; 14] = [
    "estrofa",
    "coro",
    "estribillo",
    "puente",
    "final",
    "introducción",
    "introduccion",
    "pre-coro",
    "precoro",
    "verso",
    "antífona",
    "antifona",
    "interludio",
    "bis",
];

// Quita las barras que añade la exportación de Word (`\*`, `\#`, `1\.` y `\` al final) y colapsa espacios.
fn limpiar(linea: &str) -> String {
    let sin_barra_final = linea.strip_suffix('\\').unwrap_or(linea);
    let mut desescapada = String::with_capacity(sin_barra_final.len());
    let mut chars = sin_barra_final.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(sig) = chars.next_if(char::is_ascii_punctuation) {
                desescapada.push(sig);
                continue;
            }
        }
        desescapada.push(c);
    }
    colapsar_espacios(&desescapada)
}

fn colapsar_espacios(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut en_espacio = false;
    for c in texto.chars() {
        if c.is_whitespace() {
            en_espacio = true;
        } else {
            if en_espacio && !salida.is_empty() {
                salida.push(' ');
            }
            en_espacio = false;
            salida.push(c);
        }
    }
    salida
}

fn es_separador(texto: &str) -> bool {
    let mut chars = texto.chars();
    let Some(primero) = chars.next() else { return false };
    if !matches!(primero, '-' | '*' | '_') {
        return false;
    }
    let mut cuenta = 1usize;
    for c in chars {
        if c == primero {
            cuenta += 1;
        } else if !c.is_whitespace() {
            return false;
        }
    }
    cuenta >= 3
}

fn encabezado(texto: &str) -> Option<(usize, &str)> {
    let marcas = texto.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&marcas) {
        return None;
    }
    let resto = &texto[marcas..];
    let primero = resto.chars().next()?;
    if !primero.is_whitespace() {
        return None;
    }
    let titulo = resto.trim_start().trim_end_matches('#').trim_end();
    Some((marcas, titulo))
}

fn numerado(texto: &str) -> Option<(u32, &str)> {
    let digitos = texto.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&digitos) {
        return None;
    }
    let numero = texto[..digitos].parse::<u32>().ok()?;
    let resto = texto[digitos..].trim_start();
    let sep = resto.chars().next()?;
    if !matches!(sep, '.' | ')' | '-' | '\u{2013}' | ':') {
        return None;
    }
    let tras_sep = &resto[sep.len_utf8()..];
    let espacio = tras_sep.chars().next()?;
    if !espacio.is_whitespace() {
        return None;
    }
    let titulo = tras_sep.trim_start();
    (!titulo.is_empty()).then_some((numero, titulo))
}

fn negrita(texto: &str) -> Option<&str> {
    let base = texto.strip_suffix(':').unwrap_or(texto);
    if let Some(dentro) = base.strip_prefix("**").and_then(|s| s.strip_suffix("**")) {
        let limpio = dentro.trim();
        if !limpio.is_empty() && !limpio.contains('*') {
            return Some(limpio);
        }
    }
    if let Some(dentro) = base.strip_prefix("__").and_then(|s| s.strip_suffix("__")) {
        let limpio = dentro.trim();
        if !limpio.is_empty() && !limpio.contains('_') {
            return Some(limpio);
        }
    }
    None
}

fn es_parte(texto: &str) -> bool {
    let minusculas = texto.to_lowercase();
    PREFIJOS_PARTE.iter().any(|&prefijo| {
        minusculas
            .strip_prefix(prefijo)
            .is_some_and(|resto| resto.chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_')))
    })
}

fn linea_letra(texto: &str) -> String {
    let sin_negrita = texto.replace("**", "").replace("__", "");
    let mut salida = String::with_capacity(sin_negrita.len());
    let mut pos = 0usize;
    let bytes = sin_negrita.as_bytes();
    while pos < bytes.len() {
        let limite_inicio = pos == 0
            || sin_negrita[..pos]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        if limite_inicio && matches!(bytes[pos], b'*' | b'_') {
            if let Some(rel_fin) = sin_negrita[pos + 1..].find(['*', '_']) {
                let fin = pos + 1 + rel_fin;
                let tras = fin + 1;
                let limite_fin = tras == bytes.len()
                    || sin_negrita[tras..].chars().next().is_some_and(char::is_whitespace);
                if rel_fin > 0 && limite_fin {
                    salida.push_str(&sin_negrita[pos + 1..fin]);
                    pos = tras;
                    continue;
                }
            }
        }
        let ch = sin_negrita[pos..].chars().next().unwrap_or(' ');
        salida.push(ch);
        pos += ch.len_utf8();
    }
    salida.trim().to_string()
}

fn dividir_lineas(fuente: &str) -> Vec<String> {
    let sin_bom = fuente.strip_prefix('\u{feff}').unwrap_or(fuente);
    let mut lineas = Vec::new();
    let bytes = sin_bom.as_bytes();
    let mut inicio = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            lineas.push(limpiar(&sin_bom[inicio..i]));
            i += if bytes.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
            inicio = i;
        } else if bytes[i] == b'\n' {
            lineas.push(limpiar(&sin_bom[inicio..i]));
            i += 1;
            inicio = i;
        } else {
            i += 1;
        }
    }
    lineas.push(limpiar(&sin_bom[inicio..]));
    lineas
}

fn siguiente_texto(lineas: &[String], i: usize) -> Option<usize> {
    ((i + 1)..lineas.len()).find(|&j| !lineas[j].is_empty())
}

fn es_etiqueta(texto: &str) -> bool {
    match encabezado(texto) {
        Some((_, titulo)) => es_parte(titulo) && numerado(titulo).is_none(),
        None => negrita(texto).is_some(),
    }
}

// Sin almohadillas solo empieza un himno si el renglón va solo y sigue una parte, para no confundir un verso numerado.
fn himno_en(lineas: &[String], i: usize) -> Option<(u32, &str)> {
    let texto = lineas.get(i)?.as_str();
    let enc = encabezado(texto);
    let objetivo = enc.map_or(texto, |(_, t)| t);
    let (numero, titulo) = numerado(objetivo)?;
    if enc.is_none() {
        let despues = siguiente_texto(lineas, i)?;
        if lineas.get(i + 1).is_some_and(|l| !l.is_empty()) || !es_etiqueta(&lineas[despues]) {
            return None;
        }
    }
    Some((numero, titulo))
}

/// Lee un archivo de letras del himnario en cualquiera de las formas que acepta Manna web.
pub fn leer_letras(fuente: &str) -> LetrasLeidas {
    let lineas = dividir_lineas(fuente);
    let mut himnos: Vec<HimnoLeido> = Vec::new();
    let mut categorias: Vec<CategoriaLeida> = Vec::new();
    let mut avisos: Vec<AvisoLetra> = Vec::new();
    let mut libro: Option<String> = None;
    let mut categoria: Option<usize> = None;
    let mut himno: Option<usize> = None;
    let mut parte: Option<usize> = None;
    let mut abierta = false;
    let mut en_blanco = true;

    let iniciar_categoria = |nombre: String,
                             categorias: &mut Vec<CategoriaLeida>,
                             categoria: &mut Option<usize>,
                             himno: &mut Option<usize>,
                             parte: &mut Option<usize>| {
        let idx = match categorias.iter().position(|c| c.nombre == nombre) {
            Some(pos) => pos,
            None => {
                categorias.push(CategoriaLeida { nombre, numeros: Vec::new() });
                categorias.len() - 1
            }
        };
        *categoria = Some(idx);
        *himno = None;
        *parte = None;
    };

    let iniciar_himno = |numero: u32,
                         titulo: &str,
                         himnos: &mut Vec<HimnoLeido>,
                         categorias: &mut [CategoriaLeida],
                         categoria: Option<usize>,
                         himno: &mut Option<usize>,
                         parte: &mut Option<usize>| {
        himnos.push(HimnoLeido { numero, titulo: linea_letra(titulo), partes: Vec::new() });
        *himno = Some(himnos.len() - 1);
        if let Some(c) = categoria {
            categorias[c].numeros.push(numero);
        }
        *parte = None;
    };

    let iniciar_parte = |etiqueta: &str, himnos: &mut [HimnoLeido], h: usize, parte: &mut Option<usize>| {
        himnos[h].partes.push(Parte { etiqueta: linea_letra(etiqueta), lineas: Vec::new() });
        *parte = Some(himnos[h].partes.len() - 1);
    };

    for (i, texto) in lineas.iter().enumerate() {
        if texto.is_empty() {
            en_blanco = true;
            if parte.is_some() && !abierta {
                parte = None;
            }
            continue;
        }
        let primero = en_blanco;
        en_blanco = false;
        if es_separador(texto) {
            parte = None;
            abierta = false;
            continue;
        }

        if let Some((marcas, titulo)) = encabezado(texto) {
            if let Some((numero, nombre)) = numerado(titulo) {
                iniciar_himno(numero, nombre, &mut himnos, &mut categorias, categoria, &mut himno, &mut parte);
                abierta = false;
                continue;
            }
            if let Some(h) = himno {
                if es_parte(titulo) {
                    iniciar_parte(titulo, &mut himnos, h, &mut parte);
                    abierta = true;
                    continue;
                }
            }
            let limpio = linea_letra(titulo);
            if marcas == 1 && libro.is_none() && himnos.is_empty() {
                libro = Some(limpio);
                continue;
            }
            // El nombre del libro puede repetirse en cada trozo del archivo.
            if marcas == 1 && libro.as_deref() == Some(limpio.as_str()) {
                parte = None;
                abierta = false;
                continue;
            }
            iniciar_categoria(limpio, &mut categorias, &mut categoria, &mut himno, &mut parte);
            abierta = false;
            continue;
        }

        if let (Some(etiqueta), Some(h)) = (negrita(texto), himno) {
            iniciar_parte(etiqueta, &mut himnos, h, &mut parte);
            abierta = lineas.get(i + 1).is_none_or(String::is_empty);
            continue;
        }

        if parte.is_none() && primero {
            if let Some((numero, titulo)) = himno_en(&lineas, i) {
                iniciar_himno(numero, titulo, &mut himnos, &mut categorias, categoria, &mut himno, &mut parte);
                abierta = false;
                continue;
            }
            let solo = lineas.get(i + 1).is_none_or(String::is_empty);
            if solo && siguiente_texto(&lineas, i).is_some_and(|sig| himno_en(&lineas, sig).is_some()) {
                iniciar_categoria(linea_letra(texto), &mut categorias, &mut categoria, &mut himno, &mut parte);
                abierta = false;
                continue;
            }
            if solo && himnos.is_empty() && categorias.is_empty() && libro.is_none() {
                libro = Some(linea_letra(texto));
                continue;
            }
        }

        if let (Some(h), Some(p)) = (himno, parte) {
            let l = linea_letra(texto);
            if !l.is_empty() {
                himnos[h].partes[p].lineas.push(l);
            }
            continue;
        }
        if let Some(h) = himno {
            iniciar_parte("", &mut himnos, h, &mut parte);
            abierta = false;
            if let Some(p) = parte {
                himnos[h].partes[p].lineas.push(linea_letra(texto));
            }
            continue;
        }
        avisos.push(AvisoLetra { linea: Some(i + 1), numero: None, problema: "Texto antes del primer himno." });
    }

    for entrada in &mut himnos {
        entrada.partes.retain(|p| !p.lineas.is_empty());
        if entrada.partes.is_empty() {
            avisos.push(AvisoLetra { linea: None, numero: Some(entrada.numero), problema: "Himno sin letra." });
        }
    }
    let mut vistos = std::collections::HashSet::new();
    for entrada in &himnos {
        if !vistos.insert(entrada.numero) {
            avisos.push(AvisoLetra { linea: None, numero: Some(entrada.numero), problema: "Número repetido." });
        }
    }
    categorias.retain(|c| !c.numeros.is_empty());

    LetrasLeidas { libro, categorias, himnos, avisos }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_markdown_y_formato_exportado_de_word() {
        let fuente = "\u{feff}Himnario de prueba\r\n\r\nEl día: Cantos de la mañana\r\n\r\n\
            1\\. Canto de la mañana clara\r\n\r\n\
            **Estrofa 1**\\\r\nPrimer verso,\\\r\nsegundo *verso*.\r\n\r\n\
            **Coro**\\\r\nEste es el coro.\r\n\r\n\
            \\# Himnario de prueba\r\n\r\n\
            \\## El día: Cantos del camino\r\n\r\n\
            \\-\\--\r\n\r\n\
            \\### 4. Voces del monte\r\n\r\n\
            \\*\\*Estrofa 1\\*\\*\r\n\r\n\
            Un verso por párrafo,\r\n\r\n\
            y otro después.\r\n\r\n\
            ### Coro\r\n\r\n\
            Alabad al Señor.\r\n";

        let leido = leer_letras(fuente);
        assert_eq!(leido.libro.as_deref(), Some("Himnario de prueba"));
        assert_eq!(leido.categorias.len(), 2);
        assert_eq!(leido.categorias[0].nombre, "El día: Cantos de la mañana");
        assert_eq!(leido.categorias[0].numeros, vec![1]);
        assert_eq!(leido.categorias[1].nombre, "El día: Cantos del camino");
        assert_eq!(leido.categorias[1].numeros, vec![4]);
        assert_eq!(leido.himnos.len(), 2);
        assert_eq!(leido.himnos[0].numero, 1);
        assert_eq!(leido.himnos[0].titulo, "Canto de la mañana clara");
        assert_eq!(leido.himnos[0].partes[0].etiqueta, "Estrofa 1");
        // Como Manna web: el énfasis dentro de un verso se deja tal cual.
        assert_eq!(leido.himnos[0].partes[0].lineas, vec!["Primer verso,", "segundo *verso*."]);
        assert_eq!(leido.himnos[1].numero, 4);
        assert_eq!(leido.himnos[1].partes[0].lineas, vec!["Un verso por párrafo,", "y otro después."]);
        assert_eq!(leido.himnos[1].partes[1].etiqueta, "Coro");
        assert_eq!(leido.himnos[1].partes[1].lineas, vec!["Alabad al Señor."]);
        assert!(leido.avisos.is_empty());
    }

    #[test]
    fn lee_letra_sin_rotulo_y_avisa_repetidos_o_vacios() {
        let fuente = "# Mi Himnario\n## Alabanza\n### 10. Sin rótulo\nPrimera línea\nSegunda línea\n\n### 10. Vacío\n";
        let leido = leer_letras(fuente);
        assert_eq!(leido.himnos.len(), 2);
        assert_eq!(leido.himnos[0].partes.len(), 1);
        assert_eq!(leido.himnos[0].partes[0].etiqueta, "");
        assert_eq!(leido.himnos[0].partes[0].lineas, vec!["Primera línea", "Segunda línea"]);
        assert!(leido.avisos.iter().any(|a| a.numero == Some(10) && a.problema == "Himno sin letra."));
        assert!(leido.avisos.iter().any(|a| a.numero == Some(10) && a.problema == "Número repetido."));
    }
}
