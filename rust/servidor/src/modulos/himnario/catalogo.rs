//! Catálogo y búsqueda del himnario (`server/modules/hymns/catalog.js`): lógica pura sin tocar el disco.
//! Los videos mandan y la letra de un número solo se usa si coincide el título (sin tildes ni signos).

use super::letras::{LetrasLeidas, Parte};
use crate::recortar;
use manna_biblia::{encontrar_marcas, plegar, preparar_consulta, IndiceTexto, NivelBusqueda};
use serde::Serialize;
use serde_json::{json as valor, Value};
use std::collections::{BTreeMap, HashSet};

pub const VIDEO_EXTENSIONES: [&str; 2] = [".mp4", ".m4v"];
pub const PISTAS: [&str; 2] = ["vocal", "instrumental"];
const SEPARADOR: &str = " / ";

pub fn nombre_pista(pista: &str) -> &'static str {
    if pista == "instrumental" { "Pista" } else { "Cantado" }
}

#[derive(Clone, Debug)]
pub struct ArchivoVideo {
    pub nombre: String,
    pub tamano: u64,
    pub modificado: u64,
}

#[derive(Clone, Debug)]
pub struct Himno {
    pub numero: u32,
    pub titulo: String,
    pub archivo: String,
    pub tamano: u64,
    pub modificado: u64,
    pub categoria: Option<usize>,
    pub partes: Option<Vec<Parte>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Informe {
    pub total: usize,
    #[serde(rename = "withLyrics")]
    pub con_letra: usize,
    #[serde(rename = "missing")]
    pub faltan: Vec<u32>,
    #[serde(rename = "repeated")]
    pub repetidos: Vec<u32>,
    #[serde(rename = "unnumbered")]
    pub sin_numero: Vec<String>,
    #[serde(rename = "mismatched")]
    pub no_cuadran: Vec<u32>,
    #[serde(rename = "withoutLyrics")]
    pub sin_letra: Vec<u32>,
    #[serde(rename = "withoutVideo")]
    pub sin_video: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Catalogo {
    pub himnos: Vec<Himno>,
    pub categorias: Vec<String>,
    pub informe: Informe,
}

/// `"001 Cantad alegres al Señor.mp4"` -> `Some((1, "Cantad alegres al Señor"))`.
pub fn desde_nombre(nombre: &str) -> Option<(u32, String)> {
    let punto = nombre.rfind('.')?;
    if punto + 1 >= nombre.len() {
        return None;
    }
    let base = nombre[..punto].trim_start();
    let digitos = base.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&digitos) {
        return None;
    }
    let numero = base[..digitos].parse::<u32>().ok()?;
    if numero == 0 {
        return None;
    }
    let resto = &base[digitos..];
    let titulo = if resto.is_empty() {
        String::new()
    } else {
        let sep = resto.chars().next()?;
        if !(sep.is_whitespace() || matches!(sep, '.' | '_' | '-')) {
            return None;
        }
        let crudo = resto[sep.len_utf8()..].replace('_', " ");
        colapsar_espacios(&crudo)
    };
    Some((numero, if titulo.is_empty() { format!("Himno {numero}") } else { titulo }))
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

pub fn mismo_titulo(a: &str, b: &str) -> bool {
    plegar(a) == plegar(b)
}

/// `[5, 12, 13, 14, 30]` -> `"5, 12-14, 30"`.
pub fn rangos(numeros: &[u32]) -> String {
    let mut ordenados: Vec<u32> = numeros.to_vec();
    ordenados.sort_unstable();
    ordenados.dedup();
    let mut salida = Vec::new();
    let mut i = 0;
    while i < ordenados.len() {
        let mut j = i;
        while j + 1 < ordenados.len() && ordenados[j + 1] == ordenados[j] + 1 {
            j += 1;
        }
        if j == i {
            salida.push(ordenados[i].to_string());
        } else {
            salida.push(format!("{}-{}", ordenados[i], ordenados[j]));
        }
        i = j + 1;
    }
    salida.join(", ")
}

/// Arma el catálogo a partir de los videos encontrados y las letras leídas.
pub fn construir_catalogo(archivos: &[ArchivoVideo], letras: Option<&LetrasLeidas>) -> Catalogo {
    let mut por_numero: BTreeMap<u32, Himno> = BTreeMap::new();
    let mut repetidos: Vec<u32> = Vec::new();
    let mut sin_numero: Vec<String> = Vec::new();

    for archivo in archivos {
        let Some((numero, titulo)) = desde_nombre(&archivo.nombre) else {
            sin_numero.push(archivo.nombre.clone());
            continue;
        };
        if por_numero.contains_key(&numero) {
            if !repetidos.contains(&numero) {
                repetidos.push(numero);
            }
            continue;
        }
        por_numero.insert(
            numero,
            Himno {
                numero,
                titulo,
                archivo: archivo.nombre.clone(),
                tamano: archivo.tamano,
                modificado: archivo.modificado,
                categoria: None,
                partes: None,
            },
        );
    }

    let mut categorias: Vec<String> = Vec::new();
    let mut no_cuadran: Vec<u32> = Vec::new();
    let mut sin_video: Vec<u32> = Vec::new();

    if let Some(letras) = letras {
        for escrito in &letras.himnos {
            let Some(himno) = por_numero.get_mut(&escrito.numero) else {
                sin_video.push(escrito.numero);
                continue;
            };
            if himno.partes.is_some() {
                continue;
            }
            if !mismo_titulo(&escrito.titulo, &himno.titulo) {
                no_cuadran.push(escrito.numero);
                continue;
            }
            // El título de la letra conserva las tildes y signos que el nombre del archivo no suele llevar.
            himno.titulo = escrito.titulo.clone();
            if !escrito.partes.is_empty() {
                himno.partes = Some(escrito.partes.clone());
            }
        }
        for categoria in &letras.categorias {
            let adentro: Vec<u32> = categoria
                .numeros
                .iter()
                .copied()
                .filter(|n| por_numero.contains_key(n))
                .collect();
            if adentro.is_empty() {
                continue;
            }
            let indice = categorias.len();
            categorias.push(categoria.nombre.clone());
            for n in adentro {
                if let Some(himno) = por_numero.get_mut(&n) {
                    himno.categoria.get_or_insert(indice);
                }
            }
        }
    }

    let mut himnos: Vec<Himno> = por_numero.values().cloned().collect();
    // Un himno que no viene en el archivo de letras, entre dos de la misma categoría, hereda esa categoría.
    for i in 0..himnos.len() {
        if himnos[i].categoria.is_some() {
            continue;
        }
        let antes = himnos[..i].iter().rev().find_map(|h| h.categoria);
        let despues = himnos[i + 1..].iter().find_map(|h| h.categoria);
        if antes.is_some() && antes == despues {
            himnos[i].categoria = antes;
        }
    }

    let mut faltan = Vec::new();
    if let (Some(primero), Some(ultimo)) = (himnos.first(), himnos.last()) {
        for n in primero.numero..ultimo.numero {
            if !por_numero.contains_key(&n) {
                faltan.push(n);
            }
        }
    }

    let con_letra = himnos.iter().filter(|h| h.partes.is_some()).count();
    let sin_letra = himnos.iter().filter(|h| h.partes.is_none()).map(|h| h.numero).collect();

    Catalogo {
        informe: Informe {
            total: himnos.len(),
            con_letra,
            faltan,
            repetidos,
            sin_numero,
            no_cuadran,
            sin_letra,
            sin_video,
        },
        himnos,
        categorias,
    }
}

/// Búsqueda por número, título y letra usando el índice compartido de `manna_biblia`.
pub struct BuscadorHimnos {
    himnos: Vec<Himno>,
    textos: Vec<String>,
    dueno: Vec<usize>,
    donde: Vec<Option<usize>>,
    indice: IndiceTexto,
}

impl BuscadorHimnos {
    pub fn nuevo(himnos: Vec<Himno>) -> Self {
        let mut textos = Vec::new();
        let mut dueno = Vec::new();
        let mut donde = Vec::new();
        for (at, himno) in himnos.iter().enumerate() {
            textos.push(himno.titulo.clone());
            dueno.push(at);
            donde.push(None);
            if let Some(partes) = &himno.partes {
                for (p, parte) in partes.iter().enumerate() {
                    textos.push(parte.lineas.join(SEPARADOR));
                    dueno.push(at);
                    donde.push(Some(p));
                }
            }
        }
        let indice = IndiceTexto::crear(&textos);
        Self { himnos, textos, dueno, donde, indice }
    }

    pub fn buscar(&self, consulta: &str, limite: usize) -> Value {
        let escrito = recortar(consulta.trim(), 200);
        if (1..=4).contains(&escrito.len()) && escrito.bytes().all(|b| b.is_ascii_digit()) {
            let numero = escrito.parse::<u32>().unwrap_or(0);
            let prefijo = numero.to_string();
            let mut hallados: Vec<&Himno> = self.himnos.iter().filter(|h| h.numero == numero).collect();
            hallados.extend(
                self.himnos
                    .iter()
                    .filter(|h| h.numero != numero && h.numero.to_string().starts_with(&prefijo)),
            );
            let total = hallados.len();
            let resultados: Vec<Value> = hallados
                .into_iter()
                .take(limite)
                .map(|h| valor!({ "number": h.numero, "title": h.titulo, "label": null, "text": null, "marks": [] }))
                .collect();
            return valor!({ "type": "number", "total": total, "results": resultados });
        }

        let preparada = preparar_consulta(&escrito);
        if preparada.vacia {
            return valor!({ "type": "text", "levels": [], "total": 0 });
        }
        let hallado = self.indice.buscar(&preparada);
        let por_nivel = [
            (NivelBusqueda::Exacta, hallado.exactas),
            (NivelBusqueda::Palabras, hallado.palabras),
            (NivelBusqueda::Parecidas, hallado.parecidas),
        ];

        let mut mostrados: HashSet<usize> = HashSet::new();
        let mut niveles: Vec<Value> = Vec::new();
        let mut total_general = 0usize;

        for (nivel, docs) in por_nivel {
            let mut aqui: HashSet<usize> = HashSet::new();
            let mut resultados: Vec<(bool, Value)> = Vec::new();
            for doc in docs {
                let at = self.dueno[doc];
                if mostrados.contains(&at) || !aqui.insert(at) {
                    continue;
                }
                let himno = &self.himnos[at];
                let marcas = encontrar_marcas(&self.textos[doc], &preparada, nivel);
                if let Some(p) = self.donde[doc] {
                    let etiqueta = himno
                        .partes
                        .as_ref()
                        .and_then(|ps| ps.get(p))
                        .map(|parte| if parte.etiqueta.is_empty() { "Letra" } else { parte.etiqueta.as_str() })
                        .unwrap_or("Letra");
                    let (texto, marcas_ext) = extracto(&self.textos[doc], &marcas);
                    resultados.push((
                        false,
                        valor!({ "number": himno.numero, "title": himno.titulo, "label": etiqueta, "text": texto, "marks": marcas_ext }),
                    ));
                } else {
                    resultados.push((
                        true,
                        valor!({ "number": himno.numero, "title": himno.titulo, "label": null, "text": null, "marks": marcas }),
                    ));
                }
            }
            mostrados.extend(aqui);
            // Dentro de un nivel, primero los himnos que coinciden en el título.
            resultados.sort_by_key(|(en_titulo, _)| !*en_titulo);
            let total = resultados.len();
            if total > 0 {
                total_general += total;
                let recortados: Vec<Value> = resultados.into_iter().take(limite).map(|(_, v)| v).collect();
                niveles.push(valor!({ "id": nivel, "label": nivel.etiqueta(), "total": total, "results": recortados }));
            }
        }

        valor!({ "type": "text", "levels": niveles, "total": total_general })
    }
}

// Recorta el renglón donde cae lo encontrado manteniendo índices UTF-16 como `String.prototype.slice`.
fn extracto(texto: &str, marcas: &[[usize; 2]]) -> (String, Vec<[usize; 2]>) {
    if marcas.is_empty() {
        let primero = texto.split(SEPARADOR).next().unwrap_or(texto);
        return (primero.to_string(), Vec::new());
    }
    let primero = marcas[0][0];
    let ultimo = marcas
        .iter()
        .fold(marcas[0][1], |fin, m| if m[0].saturating_sub(primero) < 120 { fin.max(m[1]) } else { fin });

    let separadores = posiciones_separador(texto);
    let len_utf16: usize = texto.chars().map(char::len_utf16).sum();
    let (inicio_u16, inicio_byte) = separadores
        .iter()
        .rev()
        .find(|&&(u16_pos, _)| u16_pos <= primero)
        .map_or((0, 0), |&(u16_pos, byte_pos)| (u16_pos + SEPARADOR.len(), byte_pos + SEPARADOR.len()));
    let (fin_u16, fin_byte) = separadores
        .iter()
        .find(|&&(u16_pos, _)| u16_pos >= ultimo)
        .copied()
        .unwrap_or((len_utf16, texto.len()));

    let recorte = if inicio_byte <= fin_byte { texto[inicio_byte..fin_byte].to_string() } else { String::new() };
    let marcas_recorte = marcas
        .iter()
        .filter(|&&[a, b]| a >= inicio_u16 && b <= fin_u16)
        .map(|&[a, b]| [a - inicio_u16, b - inicio_u16])
        .collect();
    (recorte, marcas_recorte)
}

fn posiciones_separador(texto: &str) -> Vec<(usize, usize)> {
    let mut salida = Vec::new();
    let mut u16_pos = 0usize;
    let mut byte_pos = 0usize;
    for (i, ch) in texto.char_indices() {
        if i >= byte_pos && texto[i..].starts_with(SEPARADOR) {
            salida.push((u16_pos, i));
            byte_pos = i + SEPARADOR.len();
        }
        u16_pos += ch.len_utf16();
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modulos::himnario::letras::leer_letras;

    fn video(nombre: &str) -> ArchivoVideo {
        ArchivoVideo { nombre: nombre.into(), tamano: 100, modificado: 1_000 }
    }

    #[test]
    fn catalogo_con_los_casos_dificiles_del_himnario_falso() {
        let archivos = vec![
            video("001 Canto de la manana clara.mp4"),
            video("002 Luz que no se apaga.mp4"),
            video("004 Voces del monte.mp4"),
            video("005 Rio de alegria serena.mp4"),
            video("006 Bajo el mismo cielo.mp4"),
            video("008 La casa de puertas abiertas.mp4"),
            video("008 Duplicado.mp4"),
            video("Archivo sin numero.mp4"),
        ];
        let fuente = "# Himnario de prueba\n\
            ## El día: Cantos de la mañana\n\
            ### 1. Canto de la mañana clara\n\
            **Estrofa 1**\nPrimer renglón\n\n\
            ### 2. Luz que no se apaga\n\
            **Estrofa 2**\nBrilla la lámpara encendida en la ventana\n\n\
            ### 4. Un título que no es el de su video\n\
            **Estrofa 1**\nEsta letra no debe usarse\n\n\
            ### 5. Río de alegría serena\n\
            **Estrofa 1**\nTexto del cinco\n\n\
            ### 7. Manos que siembran\n\
            **Estrofa 1**\nHimno sin video\n\n\
            ### 8. La casa de puertas abiertas\n\
            **Estrofa 1**\nTexto del ocho\n";

        let letras = leer_letras(fuente);
        let cat = construir_catalogo(&archivos, Some(&letras));

        assert_eq!(cat.informe.total, 6);
        assert_eq!(cat.informe.con_letra, 4);
        assert_eq!(cat.informe.faltan, vec![3, 7]);
        assert_eq!(cat.informe.no_cuadran, vec![4]);
        assert_eq!(cat.informe.sin_letra, vec![4, 6]);
        assert_eq!(cat.informe.sin_video, vec![7]);
        assert_eq!(cat.informe.repetidos, vec![8]);
        assert_eq!(cat.informe.sin_numero, vec!["Archivo sin numero.mp4"]);

        // El himno 1 toma las tildes del archivo de letras; el 4 conserva el título del video y queda sin letra.
        assert_eq!(cat.himnos[0].titulo, "Canto de la mañana clara");
        let h4 = cat.himnos.iter().find(|h| h.numero == 4).unwrap();
        assert_eq!(h4.titulo, "Voces del monte");
        assert!(h4.partes.is_none());
        // El himno 6 (sin letra) entre el 5 y el 8 de la misma categoría hereda esa categoría con sección.
        assert_eq!(cat.categorias, vec!["El día: Cantos de la mañana"]);
        let h6 = cat.himnos.iter().find(|h| h.numero == 6).unwrap();
        assert_eq!(h6.categoria, Some(0));
        assert!(h6.partes.is_none());
        assert!(!cat.himnos.iter().any(|h| h.numero == 7));
        assert_eq!(rangos(&[1, 3, 4, 5, 9, 4]), "1, 3-5, 9");
    }

    #[test]
    fn busqueda_por_numero_y_por_letra_con_extracto() {
        let archivos = vec![
            video("001 Canto de la manana.mp4"),
            video("002 Luz que no se apaga.mp4"),
            video("010 Sendero de luz.mp4"),
        ];
        let fuente = "## Alabanza\n\
            ### 2. Luz que no se apaga\n\
            **Estrofa 2**\n\
            Primer renglón\n\
            brilla la lámpara encendida en la ventana\n";
        let cat = construir_catalogo(&archivos, Some(&leer_letras(fuente)));
        let buscador = BuscadorHimnos::nuevo(cat.himnos);

        let por_num = buscador.buscar("1", 30);
        assert_eq!(por_num["type"], "number");
        assert_eq!(por_num["results"][0]["number"], 1);
        assert_eq!(por_num["results"][1]["number"], 10);

        let por_frase = buscador.buscar("brilla la lámpara encendida", 30);
        assert_eq!(por_frase["type"], "text");
        assert_eq!(por_frase["levels"][0]["id"], "exact");
        assert_eq!(por_frase["levels"][0]["results"][0]["number"], 2);
        assert_eq!(por_frase["levels"][0]["results"][0]["label"], "Estrofa 2");
        assert_eq!(por_frase["levels"][0]["results"][0]["text"], "brilla la lámpara encendida en la ventana");
        assert_eq!(por_frase["levels"][0]["results"][0]["marks"], valor!([[0, 27]]));
    }
}
