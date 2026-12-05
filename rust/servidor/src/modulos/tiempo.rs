//! El tiempo (`server/modules/time/`): la hora, cronómetros y temporizadores guardados en `data/tiempo.json`. Cada
//! uno lleva su reloj (`tipos::Reloj`): corre aunque no se vea, sigue contando tras un reinicio y todas las pantallas
//! ven el mismo segundo. Aporta el espacio `time`, las órdenes `time.save`, `time.remove`, `time.start`, `time.pause`,
//! `time.reset` y `time.adjust`, y el tipo `clock` (también en capas).
use crate::{
    ahora_ms,
    almacen::Almacen,
    azar_hex, entero_js,
    http::HttpError,
    modulos::{
        capas, proyeccion,
        tipos::{Reloj, Tipo},
    },
    texto_js,
    usuarios::limpiar_nombre,
    verdadero, App,
};
use axum::Router;
use serde_json::{json as valor, Value};
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

const RELOJES_MAX: usize = 100;
const SEGUNDOS_MAX: i64 = 24 * 3600;
const TITULO_MAX: usize = 60;
const ESTILOS: [&str; 5] = ["sencillo", "digital", "tarjeta", "anillo", "barra"];
const TAMANOS: [&str; 3] = ["s", "m", "l"];
const SITIOS: [&str; 9] = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"];
const ASPECTOS: [&str; 2] = ["sutil", "normal"];
const FORMATOS: [&str; 2] = ["12", "24"];
const TIPOS: [&str; 2] = ["timer", "stopwatch"];
const NO_ESTA: &str = "Ese reloj ya no está.";

struct Tiempo {
    guardado: Arc<Almacen>,
}

struct RelojLimpio {
    tipo: &'static str,
    titulo: String,
    segundos: Option<i64>,
    sonido: bool,
}

fn elegir<'a>(v: &Value, lista: &[&'a str], defecto: &'a str) -> &'a str {
    v.as_str().and_then(|s| lista.iter().copied().find(|&x| x == s)).unwrap_or(defecto)
}

fn numero(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

/// 75 → "1:15"; 3725 → "1:02:05" (`clockText`).
pub fn texto_reloj(segundos: f64) -> String {
    let s = segundos.round().max(0.0) as u64;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let r = s % 60;
    if h > 0 { format!("{h}:{m:02}:{r:02}") } else { format!("{m}:{r:02}") }
}

/// Qué reloj es y cómo se ve (`cleanData` de `clock.js`): `{ type: "hora", … }` o `{ id, … }`.
pub fn limpiar_datos(datos: &Value) -> Result<Value, HttpError> {
    let hora = datos["type"] == "hora";
    let (estilo_def, tamano_def, sitio_def, aspecto_def) = if hora {
        ("sencillo", "s", "br", "sutil")
    } else {
        ("tarjeta", "l", "mc", "normal")
    };
    let style = elegir(&datos["style"], &ESTILOS, estilo_def);
    let size = elegir(&datos["size"], &TAMANOS, tamano_def);
    let place = elegir(&datos["place"], &SITIOS, sitio_def);
    let look = elegir(&datos["look"], &ASPECTOS, aspecto_def);
    if hora {
        let formato_texto = texto_js(&datos["format"]);
        let format = FORMATOS.iter().copied().find(|&f| f == formato_texto).unwrap_or("12");
        return Ok(valor!({ "type": "hora", "style": style, "size": size, "place": place, "look": look, "format": format }));
    }
    let Some(id) = datos["id"].as_str().filter(|id| !id.is_empty()) else {
        return Err(HttpError::new(400, "Falta qué cronómetro o temporizador es."));
    };
    Ok(valor!({ "id": id, "style": style, "size": size, "place": place, "look": look }))
}

/// Valida y limpia lo que llega al crear o cambiar un reloj (`cleanTimer`).
fn limpiar_reloj(tipo: &Value, titulo: &Value, segundos: &Value, sonido: &Value) -> Result<RelojLimpio, HttpError> {
    let Some(tipo) = tipo.as_str().and_then(|s| TIPOS.iter().copied().find(|&t| t == s)) else {
        return Err(HttpError::new(400, "Elige si es un temporizador o un cronómetro."));
    };
    let nombre = limpiar_nombre(titulo, TITULO_MAX);
    if tipo == "stopwatch" {
        return Ok(RelojLimpio {
            tipo,
            titulo: if nombre.is_empty() { "Cronómetro".into() } else { nombre },
            segundos: None,
            sonido: false,
        });
    }
    let Some(total) = numero(segundos).map(f64::round).filter(|&s| s >= 1.0) else {
        return Err(HttpError::new(400, "Escribe cuánto dura el temporizador."));
    };
    if total > SEGUNDOS_MAX as f64 {
        return Err(HttpError::new(400, "Un temporizador puede durar 24 horas como mucho."));
    }
    let total = total as i64;
    Ok(RelojLimpio {
        tipo,
        titulo: if nombre.is_empty() { format!("Temporizador de {}", texto_reloj(total as f64)) } else { nombre },
        segundos: Some(total),
        sonido: *sonido != false,
    })
}

/// Suma o resta minutos (`adjustClock`): a un temporizador le cambia lo que le queda (nunca menos de cero); a un
/// cronómetro, lo que lleva. Si estaba corriendo sigue corriendo; uno que ya llegó a cero queda quieto.
pub fn ajustar_reloj(reloj: &Reloj, minutos: &Value, ahora: u64) -> Result<Reloj, HttpError> {
    let Some(m) = entero_js(minutos).filter(|&m| m != 0 && (-60..=60).contains(&m)) else {
        return Err(HttpError::new(400, "Se suma o se resta de minuto en minuto."));
    };
    let delta = (m * 60) as f64;
    let position = reloj.posicion(ahora);
    let playing = reloj.playing && !reloj.termino(ahora);
    match reloj.duration {
        None => Ok(Reloj { playing, position: (position + delta).max(0.0), at: ahora, duration: None }),
        Some(d) => {
            let tope = SEGUNDOS_MAX as f64;
            let duration = (d + delta).clamp(position.min(tope), tope);
            Ok(Reloj { playing: playing && duration > position, position, at: ahora, duration: Some(duration) })
        }
    }
}

fn lista_mut(d: &mut Value) -> &mut Vec<Value> {
    let l = &mut d["timers"];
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

fn reloj_de(ficha: &Value, ahora: u64) -> Reloj {
    Reloj::de(&ficha["clock"]).unwrap_or_else(|| Reloj::nuevo(ficha["seconds"].as_f64(), ahora))
}

impl Tiempo {
    fn buscar(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| d["timers"].as_array()?.iter().find(|t| t["id"].as_str() == Some(id)).cloned())
    }

    fn publicar(&self, app: &App) {
        let mut lista = self.guardado.con(|d| d["timers"].as_array().cloned().unwrap_or_default());
        lista.sort_by_key(|t| marca(&t["added"]));
        app.estado.poner("time", valor!({ "timers": lista }));
    }

    /// Se llama siempre tras soltar el candado del almacén: refrescar vuelve a pedirlo al resolver el tipo.
    fn confirmar(&self, app: &App) {
        self.publicar(app);
        proyeccion::refrescar(app);
        capas::refrescar(app);
    }

    fn mandar(&self, app: &App, id: &Value, f: impl FnOnce(&Reloj, u64) -> Result<Reloj, HttpError>) -> Result<Value, HttpError> {
        let ahora = ahora_ms();
        self.guardado.cambiar(|g| {
            let Some(t) = id.as_str().and_then(|id| lista_mut(g).iter_mut().find(|x| x["id"] == id)) else {
                return Err(HttpError::new(404, NO_ESTA));
            };
            let nuevo = f(&reloj_de(t, ahora), ahora)?;
            t["clock"] = nuevo.valor();
            Ok(())
        })?;
        self.publicar(app);
        Ok(Value::Null)
    }
}

/// Un temporizador que se proyecta desde el orden del culto empieza solo si está en su principio.
fn arrancar_del_orden(app: &App, tiempo: &Tiempo, mostrado: &mut u64, estado: &Value) {
    let item = &estado["item"];
    let Some(uid) = item["uid"].as_u64() else { return };
    if uid == *mostrado {
        return;
    }
    *mostrado = uid;
    if item["kind"] != "clock" || !verdadero(&item["source"]["orderId"]) {
        return;
    }
    let Some(id) = item["id"].as_str() else { return };
    let ahora = ahora_ms();
    let arranco = tiempo
        .guardado
        .cambiar(|g| {
            let Some(t) = lista_mut(g).iter_mut().find(|x| x["id"] == id) else { return Err(()) };
            let reloj = reloj_de(t, ahora);
            if reloj.playing || reloj.position > 0.0 {
                return Err(());
            }
            let nuevo = reloj.aplicar(&valor!({ "playing": true }), ahora).map_err(|_| ())?;
            t["clock"] = nuevo.valor();
            Ok(())
        })
        .is_ok();
    if arranco {
        tiempo.publicar(app);
    }
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("tiempo", valor!({ "timers": [] }));
    guardado.con(|d| {
        if !d["timers"].is_array() {
            d["timers"] = valor!([]);
        }
    });
    let t = Arc::new(Tiempo { guardado });
    app.estado.registrar("time", valor!({ "timers": [] }));
    t.publicar(app);
    app.tipo("clock", Arc::new(RelojTipo(t.clone())));

    // Crea uno (sin id) o cambia el que se diga. Cambiar lo que dura un temporizador lo deja otra vez en su principio.
    let guardar = t.clone();
    app.accion("time.save", Some("time.edit"), move |app, _, d| {
        let t = guardar.clone();
        async move {
            let id = t.guardado.cambiar(|g| {
                let lista = lista_mut(g);
                if verdadero(&d["id"]) {
                    let Some(actual) = lista.iter_mut().find(|x| x["id"] == d["id"]) else {
                        return Err(HttpError::new(404, NO_ESTA));
                    };
                    let limpio = limpiar_reloj(&actual["type"], &d["title"], &d["seconds"], &d["sound"])?;
                    let cambio_duracion = limpio.segundos != entero_js(&actual["seconds"]);
                    let ahora = ahora_ms();
                    actual["type"] = valor!(limpio.tipo);
                    actual["title"] = valor!(limpio.titulo);
                    actual["seconds"] = valor!(limpio.segundos);
                    actual["sound"] = valor!(limpio.sonido);
                    actual["updated"] = valor!(ahora);
                    if cambio_duracion {
                        actual["clock"] = Reloj::nuevo(limpio.segundos.map(|s| s as f64), ahora).valor();
                    }
                    return Ok(d["id"].clone());
                }
                if lista.len() >= RELOJES_MAX {
                    return Err(HttpError::new(409, format!("Ya hay {RELOJES_MAX} relojes guardados. Elimina alguno que no uses.")));
                }
                let limpio = limpiar_reloj(&d["type"], &d["title"], &d["seconds"], &d["sound"])?;
                let ahora = ahora_ms();
                let nuevo_id = azar_hex(5);
                let reloj = Reloj::nuevo(limpio.segundos.map(|s| s as f64), ahora).valor();
                lista.push(valor!({
                    "id": nuevo_id,
                    "type": limpio.tipo,
                    "title": limpio.titulo,
                    "seconds": limpio.segundos,
                    "sound": limpio.sonido,
                    "added": ahora,
                    "updated": ahora,
                    "clock": reloj,
                }));
                Ok(valor!(nuevo_id))
            })?;
            t.confirmar(&app);
            Ok(valor!({ "id": id }))
        }
    });

    let quitar = t.clone();
    app.accion("time.remove", Some("time.edit"), move |app, _, d| {
        let t = quitar.clone();
        async move {
            t.guardado.cambiar(|g| {
                let lista = lista_mut(g);
                let Some(id) = d["id"].as_str().filter(|id| lista.iter().any(|x| x["id"] == *id)) else {
                    return Err(HttpError::new(404, NO_ESTA));
                };
                lista.retain(|x| x["id"] != id);
                Ok(())
            })?;
            t.confirmar(&app);
            Ok(Value::Null)
        }
    });

    // Empezar, parar, volver al principio y sumar o restar minutos: para todas las funciones que proyectan.
    let control = |nombre: &str, f: fn(&Reloj, &Value, u64) -> Result<Reloj, HttpError>| {
        let t = t.clone();
        app.accion(nombre, Some("projection.control"), move |app, _, d| {
            let t = t.clone();
            async move { t.mandar(&app, &d["id"], |r, ahora| f(r, &d, ahora)) }
        });
    };
    control("time.start", |r, _, ahora| r.aplicar(&valor!({ "playing": true }), ahora));
    control("time.pause", |r, _, ahora| r.aplicar(&valor!({ "playing": false }), ahora));
    control("time.reset", |r, _, ahora| r.aplicar(&valor!({ "restart": true, "playing": false }), ahora));
    control("time.adjust", |r, d, ahora| ajustar_reloj(r, &d["minutes"], ahora));

    let mut cambios = app.estado.suscribir();
    let app_v = app.clone();
    tokio::spawn(async move {
        let mut mostrado = 0;
        loop {
            match cambios.recv().await {
                Ok(c) if c.ns == "projection" => arrancar_del_orden(&app_v, &t, &mut mostrado, &c.estado),
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => arrancar_del_orden(&app_v, &t, &mut mostrado, &app_v.estado.leer("projection")),
                Err(RecvError::Closed) => break,
            }
        }
    });

    Router::new()
}

/// La hora, un cronómetro o un temporizador (`data = { type: "hora", … }` o `{ id, … }`). La cuenta no va en lo que se
/// proyecta: cada pantalla la lee del espacio `time`.
struct RelojTipo(Arc<Tiempo>);

impl Tipo for RelojTipo {
    fn etiqueta(&self) -> &'static str {
        "Tiempo"
    }

    fn capa(&self) -> bool {
        true
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let limpio = limpiar_datos(datos).ok()?;
        if limpio["type"] == "hora" {
            return Some(valor!({ "title": "Hora", "subtitle": "Reloj", "steps": 1, "data": limpio }));
        }
        let t = self.0.buscar(limpio["id"].as_str()?)?;
        let subtitulo = if t["type"] == "timer" {
            format!("Temporizador · {}", texto_reloj(t["seconds"].as_f64().unwrap_or(0.0)))
        } else {
            "Cronómetro".into()
        };
        Some(valor!({ "title": t["title"], "subtitle": subtitulo, "steps": 1, "data": limpio }))
    }

    fn resolver(&self, datos: &Value, _: Option<i64>) -> Option<Value> {
        let mut limpio = limpiar_datos(datos).ok()?;
        if limpio["type"] == "hora" {
            limpio["title"] = valor!("Hora");
            return Some(limpio);
        }
        let t = self.0.buscar(limpio["id"].as_str()?)?;
        limpio["type"] = t["type"].clone();
        limpio["title"] = t["title"].clone();
        Some(limpio)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn relojes_y_ajustes_como_manna_web() {
        assert_eq!(limpiar_datos(&valor!({ "type": "hora" })).unwrap(), valor!({ "type": "hora", "style": "sencillo", "size": "s", "place": "br", "look": "sutil", "format": "12" }));
        assert_eq!(limpiar_datos(&valor!({ "type": "hora", "style": "anillo", "format": 24, "place": "nada" })).unwrap(), valor!({ "type": "hora", "style": "anillo", "size": "s", "place": "br", "look": "sutil", "format": "24" }));
        assert_eq!(limpiar_datos(&valor!({ "id": "abc", "size": "m" })).unwrap(), valor!({ "id": "abc", "style": "tarjeta", "size": "m", "place": "mc", "look": "normal" }));
        assert!(limpiar_datos(&valor!({})).is_err());
        assert_eq!(texto_reloj(3725.0), "1:02:05");
        assert_eq!(texto_reloj(59.6), "1:00");
        let r = limpiar_reloj(&valor!("timer"), &valor!(null), &valor!(90), &Value::Null).unwrap();
        assert_eq!((r.titulo.as_str(), r.segundos, r.sonido), ("Temporizador de 1:30", Some(90), true));
        assert!(limpiar_reloj(&valor!("timer"), &Value::Null, &valor!(0), &Value::Null).is_err());
        assert!(limpiar_reloj(&valor!("timer"), &Value::Null, &valor!(90_000), &Value::Null).is_err());
        assert!(limpiar_reloj(&valor!("reloj"), &Value::Null, &valor!(60), &Value::Null).is_err());

        let t0 = 1_000_000;
        let reloj = Reloj { playing: true, ..Reloj::nuevo(Some(120.0), t0) };
        let mas = ajustar_reloj(&reloj, &valor!(1), t0 + 30_000).unwrap();
        assert_eq!(mas.duration, Some(180.0));
        assert!(mas.playing);
        let cero = ajustar_reloj(&mas, &valor!(-60), t0 + 30_000).unwrap();
        assert_eq!(cero.duration, Some(30.0));
        assert!(!cero.playing);
        let crono = Reloj { playing: true, ..Reloj::nuevo(None, t0) };
        assert_eq!(ajustar_reloj(&crono, &valor!(-1), t0 + 20_000).unwrap().position, 0.0);
        assert!(ajustar_reloj(&crono, &valor!(0), t0).is_err());
    }
}
