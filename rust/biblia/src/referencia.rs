//! Cita rápida: de texto como «Juan 3:16-18», «jn 3 16» o «Salmo 23» a una referencia por posición.

use crate::canon::{buscar_libro, es_de_un_capitulo, libro_canon};
use serde::{Deserialize, Serialize};

/// Posición exacta de un pasaje bíblico en un capítulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Referencia {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "verseStart", default)]
    pub versiculo_inicio: u32,
    #[serde(rename = "verseEnd", default)]
    pub versiculo_fin: u32,
}

/// Posición devuelta por una cita rápida (con `None` cuando se refiere al capítulo completo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenciaCita {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "verseStart")]
    pub versiculo_inicio: Option<u32>,
    #[serde(rename = "verseEnd")]
    pub versiculo_fin: Option<u32>,
}

/// Resultado de analizar una cita escrita a mano (puede abarcar varios capítulos en `capitulo_fin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitaAnalizada {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "verseStart")]
    pub versiculo_inicio: Option<u32>,
    #[serde(rename = "verseEnd")]
    pub versiculo_fin: Option<u32>,
    #[serde(rename = "endChapter", skip_serializing_if = "Option::is_none")]
    pub capitulo_fin: Option<u32>,
}

fn es_letra_libro(c: char, con_ordinal_simbolo: bool) -> bool {
    let low = c.to_ascii_lowercase();
    if low.is_ascii_lowercase() || matches!(c, 'á' | 'é' | 'í' | 'ó' | 'ú' | 'ü' | 'ñ' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ü' | 'Ñ' | '.') {
        return true;
    }
    con_ordinal_simbolo && matches!(c, 'ª' | 'º')
}

fn es_guion(c: char) -> bool {
    matches!(c, '-' | '–' | '—')
}

fn es_palabra_ascii(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn quitar_sufijo_ss(texto: &str) -> (&str, bool) {
    let s = texto.trim();
    let sin_punto = s.strip_suffix('.').unwrap_or(s);
    let largo = sin_punto.len();
    let sufijo_len = if largo >= 4 && sin_punto.get(largo - 4..).is_some_and(|t| t.eq_ignore_ascii_case("sigs")) {
        4
    } else if largo >= 3 && sin_punto.get(largo - 3..).is_some_and(|t| t.eq_ignore_ascii_case("sig")) {
        3
    } else if largo >= 2 && sin_punto.get(largo - 2..).is_some_and(|t| t.eq_ignore_ascii_case("ss")) {
        2
    } else {
        return (s, false);
    };

    let antes = &sin_punto[..largo - sufijo_len];
    let antes_sin_esp = antes.trim_end();
    let hubo_espacio = antes_sin_esp.len() < antes.len();
    let cuerpo = if hubo_espacio {
        if let Some(ultimo) = antes_sin_esp.chars().last() {
            if ultimo.eq_ignore_ascii_case(&'y') {
                antes_sin_esp[..antes_sin_esp.len() - ultimo.len_utf8()].trim_end()
            } else {
                antes_sin_esp
            }
        } else {
            antes_sin_esp
        }
    } else {
        antes_sin_esp
    };

    // En la gramática de citas, el sufijo «ss»/«sig» siempre sigue a un dígito.
    if cuerpo.as_bytes().last().is_some_and(u8::is_ascii_digit) {
        (cuerpo, true)
    } else {
        (s, false)
    }
}

fn leer_digitos(chars: &[char], pos: &mut usize) -> Option<u32> {
    let inicio = *pos;
    while *pos < chars.len() && chars[*pos].is_ascii_digit() {
        *pos += 1;
    }
    if *pos == inicio {
        return None;
    }
    let s: String = chars[inicio..*pos].iter().collect();
    s.parse::<u32>().ok()
}

fn saltar_espacios(chars: &[char], pos: &mut usize) -> bool {
    let inicio = *pos;
    while *pos < chars.len() && chars[*pos].is_whitespace() {
        *pos += 1;
    }
    *pos > inicio
}

fn cumple_fin_verso(chars: &[char], pos: usize) -> bool {
    if pos >= chars.len() {
        return true;
    }
    if chars[pos].is_ascii_digit() {
        return false;
    }
    if matches!(chars[pos], ':' | '.') && chars.get(pos + 1).is_some_and(char::is_ascii_digit) {
        return false;
    }
    true
}

fn leer_versiculos(chars: &[char], pos: &mut usize) -> Option<Vec<u32>> {
    let primero = leer_digitos(chars, pos)?;
    let mut nums = vec![primero];
    loop {
        let guardado = *pos;
        saltar_espacios(chars, pos);
        if *pos >= chars.len() {
            *pos = guardado;
            break;
        }
        let c = chars[*pos];
        let es_sep = if es_guion(c) || c == ',' {
            *pos += 1;
            true
        } else if c.eq_ignore_ascii_case(&'y')
            && !chars.get(*pos + 1).copied().is_some_and(es_palabra_ascii)
        {
            *pos += 1;
            true
        } else {
            false
        };
        if !es_sep {
            *pos = guardado;
            break;
        }
        saltar_espacios(chars, pos);
        if let Some(n) = leer_digitos(chars, pos) {
            if cumple_fin_verso(chars, *pos) {
                nums.push(n);
                continue;
            }
        }
        *pos = guardado;
        break;
    }
    Some(nums)
}

fn separar_libro_y_cola(cuerpo: &str) -> Option<(String, u32, Vec<char>)> {
    let chars: Vec<char> = cuerpo.chars().collect();
    let mut pos = 0usize;
    let inicio_libro = pos;

    // Prefijo opcional `[1-3]\s*`.
    if pos < chars.len() && matches!(chars[pos], '1' | '2' | '3') {
        let tras_num = pos + 1;
        let mut p = tras_num;
        while p < chars.len() && chars[p].is_whitespace() {
            p += 1;
        }
        if p < chars.len() && es_letra_libro(chars[p], true) {
            pos = p;
        }
    }

    // Primera palabra del libro: `[a-záéíóúüñªº.]+`.
    let ini_palabra = pos;
    while pos < chars.len() && es_letra_libro(chars[pos], true) {
        pos += 1;
    }
    if pos == ini_palabra {
        return None;
    }

    // Palabras adicionales del libro (`(\s+[a-záéíóúüñ.]+)*?`) hasta encontrar el primer número.
    let mut fin_libro = pos;
    loop {
        let mut p = pos;
        let hubo_esp = saltar_espacios(&chars, &mut p);
        if p >= chars.len() {
            return None;
        }
        if chars[p].is_ascii_digit() {
            pos = p;
            break;
        }
        if !hubo_esp {
            return None;
        }
        let ini = p;
        while p < chars.len() && es_letra_libro(chars[p], false) {
            p += 1;
        }
        if p == ini {
            return None;
        }
        fin_libro = p;
        pos = p;
    }

    let nombre_libro: String = chars[inicio_libro..fin_libro].iter().collect();
    let primero = leer_digitos(&chars, &mut pos)?;
    let cola = chars[pos..].to_vec();
    Some((nombre_libro, primero, cola))
}

/// Analiza una cita como «Juan 3:16-18», «1 co 13 4», «Gn 1», «Salmo 23» o «Juan 3:16-4:2».
/// Sin versículo, `versiculo_inicio` y `versiculo_fin` valen `None` (capítulo completo).
pub fn analizar_referencia(texto: &str) -> Option<CitaAnalizada> {
    let (cuerpo, tiene_ss) = quitar_sufijo_ss(texto);
    if cuerpo.is_empty() {
        return None;
    }
    let (nombre_libro, primero, cola) = separar_libro_y_cola(cuerpo)?;
    let libro = buscar_libro(&nombre_libro)?;
    let un_capitulo = es_de_un_capitulo(libro);

    if cola.is_empty() {
        if !un_capitulo && tiene_ss {
            return None;
        }
        let como_verso = un_capitulo && (primero > 1 || tiene_ss);
        return Some(CitaAnalizada {
            libro,
            capitulo: if como_verso { 1 } else { primero },
            versiculo_inicio: if como_verso { Some(primero) } else { None },
            versiculo_fin: if como_verso { Some(primero) } else { None },
            capitulo_fin: None,
        });
    }

    // Rama A: separador `[:.,\s]` seguido de versículos y, opcionalmente, `- capítulo:versículo`.
    let mut pos = 0usize;
    let hubo_esp_antes = saltar_espacios(&cola, &mut pos);
    let sep = if pos < cola.len() && matches!(cola[pos], ':' | '.' | ',') {
        let s = cola[pos];
        pos += 1;
        saltar_espacios(&cola, &mut pos);
        Some(s)
    } else if hubo_esp_antes {
        Some(' ')
    } else {
        None
    };

    if let Some(sep_char) = sep {
        let mut p = pos;
        if let Some(nums) = leer_versiculos(&cola, &mut p) {
            let mut fin_cap: Option<(u32, u32)> = None;
            if p < cola.len() {
                let mut q = p;
                saltar_espacios(&cola, &mut q);
                if q < cola.len() && es_guion(cola[q]) {
                    q += 1;
                    saltar_espacios(&cola, &mut q);
                    if let Some(cap_fin) = leer_digitos(&cola, &mut q) {
                        saltar_espacios(&cola, &mut q);
                        if q < cola.len() && matches!(cola[q], ':' | '.') {
                            q += 1;
                            saltar_espacios(&cola, &mut q);
                            if let Some(ver_fin) = leer_digitos(&cola, &mut q) {
                                fin_cap = Some((cap_fin, ver_fin));
                                p = q;
                            }
                        }
                    }
                }
            }
            if p == cola.len() {
                if un_capitulo && sep_char == ',' && primero > 1 && fin_cap.is_none() {
                    let mut todos = Vec::with_capacity(nums.len() + 1);
                    todos.push(primero);
                    todos.extend(nums);
                    let inicio = todos.iter().copied().min()?;
                    let fin = todos.iter().copied().max()?;
                    return Some(CitaAnalizada {
                        libro,
                        capitulo: 1,
                        versiculo_inicio: Some(inicio),
                        versiculo_fin: Some(fin),
                        capitulo_fin: None,
                    });
                }
                if let Some((cap_fin, ver_fin)) = fin_cap {
                    if cap_fin < primero {
                        return None;
                    }
                    let inicio = nums.iter().copied().min()?;
                    if cap_fin == primero {
                        let fin = nums.iter().copied().max().unwrap_or(ver_fin).max(ver_fin);
                        return Some(CitaAnalizada {
                            libro,
                            capitulo: primero,
                            versiculo_inicio: Some(inicio),
                            versiculo_fin: Some(fin),
                            capitulo_fin: None,
                        });
                    }
                    return Some(CitaAnalizada {
                        libro,
                        capitulo: primero,
                        versiculo_inicio: Some(inicio),
                        versiculo_fin: Some(ver_fin),
                        capitulo_fin: Some(cap_fin),
                    });
                }
                let inicio = nums.iter().copied().min()?;
                let fin = nums.iter().copied().max()?;
                return Some(CitaAnalizada {
                    libro,
                    capitulo: primero,
                    versiculo_inicio: Some(inicio),
                    versiculo_fin: Some(fin),
                    capitulo_fin: None,
                });
            }
        }
    }

    // Rama B: rango con guion directo tras el primer número (solo libros de un capítulo, ej. «Judas 3-5»).
    let mut pos_b = 0usize;
    saltar_espacios(&cola, &mut pos_b);
    if pos_b < cola.len() && es_guion(cola[pos_b]) {
        pos_b += 1;
        saltar_espacios(&cola, &mut pos_b);
        if let Some(nums) = leer_versiculos(&cola, &mut pos_b) {
            if pos_b == cola.len() && un_capitulo {
                let mut todos = Vec::with_capacity(nums.len() + 1);
                todos.push(primero);
                todos.extend(nums);
                let inicio = todos.iter().copied().min()?;
                let fin = todos.iter().copied().max()?;
                return Some(CitaAnalizada {
                    libro,
                    capitulo: 1,
                    versiculo_inicio: Some(inicio),
                    versiculo_fin: Some(fin),
                    capitulo_fin: None,
                });
            }
        }
    }

    None
}

/// Formatea una referencia como «Juan 3:16» o «Juan 3:16-18».
pub fn formatear_referencia(referencia: Referencia, nombre_libro: Option<&str>) -> String {
    let nombre = nombre_libro
        .or_else(|| libro_canon(referencia.libro).map(|b| b.nombre))
        .unwrap_or("");
    if referencia.versiculo_fin > referencia.versiculo_inicio {
        format!(
            "{nombre} {}:{}-{}",
            referencia.capitulo, referencia.versiculo_inicio, referencia.versiculo_fin
        )
    } else {
        format!(
            "{nombre} {}:{}",
            referencia.capitulo, referencia.versiculo_inicio
        )
    }
}
