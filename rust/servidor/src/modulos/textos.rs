//! Los textos (`server/modules/texts/`): mensajes, citas con autor y textos fijos guardados en `data/textos.json`
//! (con `updated` y lo borrado con su hora, `deleted`, para sincronizar con la nube). Aporta el espacio `texts`, las
//! órdenes `texts.save` y `texts.remove` y los tipos `text` (cada parte separada por una línea en blanco es un paso)
//! y `fixed` (solo va en una capa, con su aspecto).
use crate::{
    ahora_ms,
    almacen::Almacen,
    azar_hex,
    http::HttpError,
    modulos::{capas, proyeccion, tipos::Tipo},
    recortar, texto_js,
    usuarios::limpiar_nombre,
    verdadero, App,
};
use axum::Router;
use serde_json::{json as valor, Value};
use std::{cmp::Reverse, sync::Arc};

const TEXTOS_MAX: usize = 500;
const TEXTO_MAX: usize = 4000;
const AUTOR_MAX: usize = 80;
const TITULO_MAX: usize = 60;
const BORRADOS_MS: u64 = 90 * 86_400_000;
const BORRADOS_MAX: usize = 500;
const ESTILOS: [&str; 3] = ["normal", "quote", "fixed"];
const NO_EXISTE: &str = "Ese texto ya no existe.";

struct Textos {
    guardado: Arc<Almacen>,
}

fn elegir<'a>(v: &Value, lista: &[&'a str], defecto: &'a str) -> &'a str {
    v.as_str().and_then(|s| lista.iter().copied().find(|&x| x == s)).unwrap_or(defecto)
}

/// El aspecto de un texto fijo (`cleanLook`): lo desconocido vuelve a su valor de siempre.
pub fn limpiar_aspecto(look: &Value) -> Value {
    valor!({
        "font": elegir(&look["font"], &["sora", "atkinson", "lexend", "merriweather"], "sora"),
        "size": elegir(&look["size"], &["xs", "s", "m", "l", "xl", "xxl"], "m"),
        "place": elegir(&look["place"], &["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"], "bc"),
        "box": elegir(&look["box"], &["none", "stripe", "pill"], "pill"),
        "motion": elegir(&look["motion"], &["still", "scroll"], "still"),
        "speed": elegir(&look["speed"], &["slow", "normal", "fast"], "normal"),
    })
}

/// Sin espacios de más al final de cada línea ni más de una línea en blanco seguida (`cleanText`).
pub fn limpiar_texto(v: &Value) -> String {
    limpiar_texto_str(&texto_js(v))
}

fn limpiar_texto_str(texto: &str) -> String {
    let normalizado = texto.replace("\r\n", "\n").replace('\r', "\n");
    let mut salida = String::with_capacity(normalizado.len());
    let mut saltos = 0usize;
    for (idx, linea) in normalizado.split('\n').enumerate() {
        if idx > 0 {
            saltos += 1;
        }
        let limpia = linea.trim_end();
        if !limpia.is_empty() {
            for _ in 0..saltos.min(2) {
                salida.push('\n');
            }
            saltos = 0;
            salida.push_str(limpia);
        }
    }
    salida.trim().to_string()
}

/// Una línea en blanco pasa a otra pantalla: cada parte es un paso (`splitParts`).
pub fn partir_partes(texto: &str) -> Vec<String> {
    limpiar_texto_str(texto)
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// Cómo se ve en la lista y en el orden del culto: el principio de su primera línea (`titleOf`).
pub fn titulo_de(texto: &str, max: usize) -> String {
    let limpio = limpiar_texto_str(texto);
    let primera = limpio.split('\n').next().unwrap_or("");
    if primera.encode_utf16().count() > max {
        format!("{}…", recortar(primera, max.saturating_sub(1)).trim_end())
    } else {
        primera.to_string()
    }
}

fn lista_mut(d: &mut Value) -> &mut Vec<Value> {
    let l = &mut d["texts"];
    if !l.is_array() {
        *l = valor!([]);
    }
    match l {
        Value::Array(l) => l,
        _ => unreachable!("se acaba de poner una lista"),
    }
}

fn marca(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
        .unwrap_or(0)
}

impl Textos {
    fn buscar(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| d["texts"].as_array()?.iter().find(|t| t["id"].as_str() == Some(id)).cloned())
    }

    /// Los más recientes (o recién cambiados), primero.
    fn publicar(&self, app: &App) {
        let mut lista = self.guardado.con(|d| d["texts"].as_array().cloned().unwrap_or_default());
        lista.sort_by_key(|t| Reverse(marca(&t["updated"])));
        app.estado.poner("texts", valor!({ "list": lista }));
    }

    /// Se llama siempre tras soltar el candado del almacén: refrescar vuelve a pedirlo al resolver el tipo.
    fn confirmar(&self, app: &App) {
        self.publicar(app);
        proyeccion::refrescar(app);
        capas::refrescar(app);
    }
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("textos", valor!({ "texts": [] }));
    // Lo borrado, con su hora, para que la nube no lo vuelva a traer.
    guardado.con(|d| {
        if !d["texts"].is_array() {
            d["texts"] = valor!([]);
        }
        if !d["deleted"].is_array() {
            d["deleted"] = valor!([]);
        }
    });
    let t = Arc::new(Textos { guardado });
    app.estado.registrar("texts", valor!({ "list": [] }));
    t.publicar(app);
    app.tipo("text", Arc::new(Texto(t.clone())));
    app.tipo("fixed", Arc::new(TextoFijo(t.clone())));

    let guardar = t.clone();
    app.accion("texts.save", Some("texts.edit"), move |app, _, d| {
        let t = guardar.clone();
        async move {
            let limpio = limpiar_texto(&d["text"]);
            if limpio.is_empty() {
                return Err(HttpError::new(400, "Escribe el texto que quieres proyectar."));
            }
            if limpio.encode_utf16().count() > TEXTO_MAX {
                return Err(HttpError::new(400, format!("El texto es demasiado largo ({TEXTO_MAX} letras como mucho). Pártelo en dos.")));
            }
            let Some(estilo) = d["style"].as_str().filter(|s| ESTILOS.contains(s)) else {
                return Err(HttpError::new(400, "Elige si es un texto, una cita o un texto fijo."));
            };
            let autor = if estilo == "quote" { limpiar_nombre(&d["author"], AUTOR_MAX) } else { String::new() };
            let aspecto = (estilo == "fixed").then(|| limpiar_aspecto(&d["look"]));
            let ahora = ahora_ms();
            let id = t.guardado.cambiar(|g| {
                let lista = lista_mut(g);
                if verdadero(&d["id"]) {
                    let Some(actual) = lista.iter_mut().find(|x| x["id"] == d["id"]) else {
                        return Err(HttpError::new(404, NO_EXISTE));
                    };
                    actual["style"] = valor!(estilo);
                    actual["text"] = valor!(limpio);
                    actual["author"] = valor!(autor);
                    // En Manna web `look` es `undefined` salvo en los textos fijos: se quita la clave.
                    if let Some(look) = aspecto {
                        actual["look"] = look;
                    } else if let Some(m) = actual.as_object_mut() {
                        m.shift_remove("look");
                    }
                    actual["updated"] = valor!(ahora);
                    return Ok(d["id"].clone());
                }
                if lista.len() >= TEXTOS_MAX {
                    return Err(HttpError::new(409, format!("Ya hay {TEXTOS_MAX} textos guardados. Elimina alguno que no uses.")));
                }
                let nuevo_id = azar_hex(5);
                let mut ficha = valor!({ "id": nuevo_id, "style": estilo, "text": limpio, "author": autor });
                if let Some(look) = aspecto {
                    ficha["look"] = look;
                }
                ficha["updated"] = valor!(ahora);
                ficha["added"] = valor!(ahora);
                lista.push(ficha);
                Ok(valor!(nuevo_id))
            })?;
            t.confirmar(&app);
            Ok(valor!({ "id": id }))
        }
    });

    app.accion("texts.remove", Some("texts.edit"), move |app, _, d| {
        let t = t.clone();
        async move {
            t.guardado.cambiar(|g| {
                let Some(id) = d["id"].as_str().filter(|id| lista_mut(g).iter().any(|x| x["id"] == *id)) else {
                    return Err(HttpError::new(404, NO_EXISTE));
                };
                let ahora = ahora_ms();
                lista_mut(g).retain(|x| x["id"] != id);
                // Lo borrado se recuerda tres meses y con tope, para que la nube no lo vuelva a traer.
                let mut borrados = g["deleted"].as_array().cloned().unwrap_or_default();
                borrados.push(valor!({ "id": id, "at": ahora }));
                borrados.retain(|b| b["at"].as_u64().is_some_and(|at| ahora.saturating_sub(at) < BORRADOS_MS));
                borrados.sort_by_key(|b| Reverse(b["at"].as_u64()));
                borrados.truncate(BORRADOS_MAX);
                g["deleted"] = valor!(borrados);
                Ok(())
            })?;
            t.confirmar(&app);
            Ok(Value::Null)
        }
    });

    Router::new()
}

/// Un mensaje o una cita (`data = { id }`). Cada parte separada por una línea en blanco es un paso.
struct Texto(Arc<Textos>);

impl Tipo for Texto {
    fn etiqueta(&self) -> &'static str {
        "Texto"
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let t = self.0.buscar(datos["id"].as_str()?).filter(|t| t["style"] != "fixed")?;
        let texto = t["text"].as_str().unwrap_or("");
        let autor = t["author"].as_str().unwrap_or("");
        let subtitulo = if t["style"] == "quote" {
            if autor.is_empty() { "Cita".to_string() } else { format!("Cita · {autor}") }
        } else {
            "Texto".to_string()
        };
        Some(valor!({ "title": titulo_de(texto, TITULO_MAX), "subtitle": subtitulo, "steps": partir_partes(texto).len(), "data": { "id": t["id"] } }))
    }

    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value> {
        let t = self.0.buscar(datos["id"].as_str()?).filter(|t| t["style"] != "fixed")?;
        let texto = t["text"].as_str().unwrap_or("");
        let partes = partir_partes(texto);
        let i = paso.filter(|_| !partes.is_empty()).map(|p| p.clamp(0, partes.len() as i64 - 1) as usize);
        let mostrado = i.and_then(|k| partes.get(k)).cloned().unwrap_or_else(|| partes.join("\n\n"));
        Some(valor!({
            "id": t["id"],
            "style": t["style"],
            "author": t["author"],
            "title": titulo_de(texto, TITULO_MAX),
            "text": mostrado,
            "part": i.map(|k| k + 1),
            "parts": partes.len(),
        }))
    }

    fn vecino(&self, datos: &Value, paso: Option<i64>, d: i64) -> Option<(Value, Option<i64>)> {
        let t = self.0.buscar(datos["id"].as_str()?).filter(|t| t["style"] != "fixed")?;
        let partes = partir_partes(t["text"].as_str().unwrap_or(""));
        let objetivo = paso.unwrap_or(0) + d;
        (objetivo >= 0 && (objetivo as usize) < partes.len()).then(|| (valor!({ "id": t["id"] }), Some(objetivo)))
    }
}

/// El texto fijo (`data = { id }`): solo va en una capa, con su aspecto.
struct TextoFijo(Arc<Textos>);

impl Tipo for TextoFijo {
    fn etiqueta(&self) -> &'static str {
        "Texto fijo"
    }

    fn capa(&self) -> bool {
        true
    }

    fn solo_capa(&self) -> bool {
        true
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let t = self.0.buscar(datos["id"].as_str()?).filter(|t| t["style"] == "fixed")?;
        let texto = t["text"].as_str().unwrap_or("");
        Some(valor!({ "title": titulo_de(texto, TITULO_MAX), "subtitle": "Texto fijo", "steps": 1, "data": { "id": t["id"] } }))
    }

    fn resolver(&self, datos: &Value, _: Option<i64>) -> Option<Value> {
        let t = self.0.buscar(datos["id"].as_str()?).filter(|t| t["style"] == "fixed")?;
        let texto = t["text"].as_str().unwrap_or("");
        Some(valor!({ "id": t["id"], "title": titulo_de(texto, TITULO_MAX), "text": texto, "look": limpiar_aspecto(&t["look"]) }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn textos_y_aspecto_como_manna_web() {
        assert_eq!(limpiar_texto(&valor!("  Hola   \r\nmundo  \n\n\n\nOtra parte  ")), "Hola\nmundo\n\nOtra parte");
        assert_eq!(partir_partes("Primera línea\nsigue igual\n \nSegunda\n\n\n\nTercera"), ["Primera línea\nsigue igual", "Segunda", "Tercera"]);
        assert!(partir_partes("   ").is_empty());
        assert_eq!(titulo_de("Un aviso corto\ncon más líneas", TITULO_MAX), "Un aviso corto");
        assert_eq!(titulo_de(&"a".repeat(80), TITULO_MAX), format!("{}…", "a".repeat(59)));
        assert_eq!(
            limpiar_aspecto(&valor!({ "font": "lexend", "size": "gigante", "place": "tl", "box": "stripe", "motion": "scroll", "speed": "fast" })),
            valor!({ "font": "lexend", "size": "m", "place": "tl", "box": "stripe", "motion": "scroll", "speed": "fast" })
        );
        assert_eq!(
            limpiar_aspecto(&Value::Null),
            valor!({ "font": "sora", "size": "m", "place": "bc", "box": "pill", "motion": "still", "speed": "normal" })
        );
    }
}
