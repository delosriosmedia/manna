//! La proyección (`server/modules/projection/`): qué se muestra (contenido, modo, estilos), sus mandos en vivo, el
//! puntero, el volumen, los fondos y lo que vuelve si Manna se reinicia en menos de 15 minutos. Trae el tipo `testcard`.
//! La ventana de la segunda pantalla es de la app (`rust/app`): publica `projection.display` (`hasSecond`, `open`, `busy`: quién tiene la pantalla si es otro Manna).
//!
//! Todo lo que cambia lo que está al aire pasa por el candado de `Interior`, como pasaba en orden en Manna web.
use crate::{
    activa, ahora_ms,
    almacen::Almacen,
    azar_hex, bloquear, entero_js,
    http::{json, leer, Ctx, HttpError},
    modulos::{
        imagenes::{extension, info_imagen},
        orden::Orden,
        tipos::{Reloj, Tipo, SIN_MANDOS},
    },
    texto_js, verdadero, App,
};
use axum::{
    extract::{Request, State},
    http::header,
    response::Response,
    routing::post,
    Router,
};
use serde_json::{json as valor, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

const NO_DISPONIBLE: &str = "Ese contenido ya no está disponible.";
const RECUPERAR_MS: u64 = 15 * 60_000;
// Lo que se ofrece «Volver a…» (DESIGN.md, 12 ter, regla 3), con un margen para una pantalla que se abre tarde.
const VOLVER_MS: u64 = 10_000 + 2_000;
const FONDO_MAX: usize = 20 * 1024 * 1024;
const FONDOS_MAX: usize = 30;
const TIPOS_IMAGEN: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];
const PASAJE: &str = "verses";
const PATRONES: [&str; 3] = ["ajuste", "barras", "blanco"];

pub struct Proyeccion {
    guardado: Arc<Almacen>,
    interior: Mutex<Interior>,
}

#[derive(Default)]
pub struct Interior {
    uid: u64,
    /// Lo que había antes de un salto, para `projection.back`.
    atras: Option<Atras>,
    /// La capa del orador: un pasaje encima de lo que está al aire (no se guarda).
    encima: Option<Value>,
    /// El `uid` de lo que se pausó al ocultarlo, para que siga al volver al aire.
    seguir: Option<u64>,
    /// Cuenta los avisos de «termina»: solo vale el último (el `clearTimeout` de Manna web).
    fin: u64,
}

struct Atras {
    uid: u64,
    fuente: Value,
    modo: String,
    estado: Value,
    at: u64,
    por: Option<Actor>,
}

/// Quién pone algo al aire: solo esa persona o Control total deshacen su salto.
#[derive(Clone)]
pub struct Actor {
    pub id: String,
    pub nombre: String,
}

pub fn actor(ctx: &Ctx) -> Option<Actor> {
    ctx.sesion.as_ref()?.usuario.as_ref().map(|u| Actor { id: u.id.clone(), nombre: u.nombre.clone() })
}

/// De dónde sale lo que se proyecta (`source`): `step` `None` es el elemento entero; `order_id`, si viene del orden.
pub struct Fuente {
    pub kind: String,
    pub data: Value,
    pub step: Option<i64>,
    pub order_id: Option<String>,
    pub por: Option<Actor>,
}

impl Fuente {
    fn de(v: &Value) -> Fuente {
        Fuente { kind: v["kind"].as_str().unwrap_or_default().into(), data: v["data"].clone(), step: entero_js(&v["step"]), order_id: v["orderId"].as_str().map(String::from), por: None }
    }
}

fn estilos_por_defecto() -> Value {
    valor!({
        "fontSize": 48,
        "fontFamily": "sans",
        "textColor": "#ffffff",
        "refColor": "#ffd166",
        "refPosition": "bottom-center",
        "backgroundType": "gradient",
        "bgColor": "#0f172a",
        "bgGradient": "radial-gradient(ellipse at center, #1e293b 0%, #0f172a 100%)",
        "bgImage": "",
        "overlayOpacity": 0.35,
        "textShadow": "strong",
        "subtitleSize": 100,
    })
}

fn estilo_valido(clave: &str, v: &Value) -> bool {
    let entre = |min: f64, max: f64| v.as_f64().is_some_and(|f| f >= min && f <= max);
    let uno_de = |lista: &[&str]| v.as_str().is_some_and(|s| lista.contains(&s));
    let color = || v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()));
    match clave {
        "fontSize" => entre(20.0, 120.0),
        "fontFamily" => uno_de(&["sans", "serif", "trebuchet", "impact"]),
        "textColor" | "refColor" | "bgColor" => color(),
        "refPosition" => uno_de(&["bottom-center", "bottom-right", "top-center"]),
        "backgroundType" => uno_de(&["gradient", "solid", "image"]),
        "bgGradient" => v.as_str().is_some_and(degradado),
        "overlayOpacity" => entre(0.0, 1.0),
        "textShadow" => uno_de(&["strong", "soft", "outline", "none"]),
        "subtitleSize" => entre(60.0, 200.0),
        _ => false,
    }
}

/// `/^(radial|linear)-gradient\([#0-9a-z%,.\s()-]+\)$/i`, de menos de 200 caracteres.
fn degradado(s: &str) -> bool {
    let minusculas = s.to_ascii_lowercase();
    let dentro = minusculas.strip_prefix("radial-gradient(").or_else(|| minusculas.strip_prefix("linear-gradient(")).and_then(|r| r.strip_suffix(')'));
    s.encode_utf16().count() < 200 && dentro.is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric() || c.is_whitespace() || "#%,.()-".contains(c)))
}

/// `{ kind, ...contenido, uid, source }`.
fn armar(kind: &str, contenido: &Value, uid: Value, fuente: Value) -> Value {
    let mut item = valor!({ "kind": kind });
    if let (Some(m), Some(c)) = (item.as_object_mut(), contenido.as_object()) {
        m.extend(c.clone());
    }
    item["uid"] = uid;
    item["source"] = fuente;
    item
}

fn tipo_de(app: &App, item: &Value) -> Option<Arc<dyn Tipo>> {
    app.tipo_de(item["kind"].as_str()?)
}

/// El nombre de algo proyectado: el que le da su tipo (en un pasaje, la cita entera) o, si no, el suyo.
fn titulo(app: &App, item: &Value) -> Value {
    let descrito = tipo_de(app, item).and_then(|t| t.describir(&item["source"]["data"])).map(|i| i["title"].clone());
    [descrito.unwrap_or_default(), item["title"].clone()].into_iter().find(|t| !t.is_null()).unwrap_or(valor!(""))
}

impl Proyeccion {
    fn guardar(&self, clave: &str, v: Value) {
        let _ = self.guardado.cambiar(|g| {
            g[clave] = v;
            Ok::<_, HttpError>(())
        });
    }

    /// Anota en disco de dónde sale lo que está al aire (no su contenido) para recuperarlo tras un reinicio.
    fn tocar(&self, app: &App) {
        let p = app.estado.leer("projection");
        let vivo = match p["item"].is_null() {
            true => Value::Null,
            false => valor!({ "mode": p["mode"], "source": p["item"]["source"], "state": app.estado.leer("live")["state"], "at": ahora_ms() }),
        };
        self.guardar("live", vivo);
    }

    fn al_aire(&self, app: &App, parche: Value) {
        app.estado.poner("projection", parche);
        self.tocar(app);
    }

    /// Proyecta. `previo`: los mandos que tenía (tras un reinicio o un cambio de versión). `salto`: no es el paso que
    /// tocaba, y se puede deshacer con `projection.back`.
    fn presentar(&self, app: &App, i: &mut Interior, f: Fuente, modo: &str, previo: Option<(Value, u64)>, salto: bool) -> Result<Value, HttpError> {
        let def = app.tipo_de(&f.kind);
        if def.as_ref().is_some_and(|d| d.solo_capa()) {
            return Err(HttpError::new(400, "Eso va en una capa, no se proyecta solo."));
        }
        let (def, contenido) = def.and_then(|d| d.resolver(&f.data, f.step).map(|c| (d, c))).ok_or_else(|| HttpError::new(404, NO_DISPONIBLE))?;
        // Existe, pero aún no se puede mostrar (un video que se está convirtiendo): el tipo dice por qué.
        if verdadero(&contenido["unavailable"]) {
            return Err(HttpError::new(409, texto_js(&contenido["unavailable"])));
        }
        let (antes, antes_vivo) = (app.estado.leer("projection"), app.estado.leer("live"));
        let viejo = &antes["item"];
        i.uid += 1;
        let uid = i.uid;
        let item = armar(&f.kind, &contenido, valor!(uid), valor!({ "kind": f.kind, "data": f.data, "step": f.step, "orderId": f.order_id }));
        i.atras = (salto && !viejo.is_null()).then(|| Atras {
            uid,
            fuente: viejo["source"].clone(),
            modo: antes["mode"].as_str().unwrap_or("live").into(),
            estado: if antes_vivo["uid"] == viejo["uid"] { antes_vivo["state"].clone() } else { Value::Null },
            at: ahora_ms(),
            por: f.por,
        });
        i.encima = None;
        // Primero los mandos y después el contenido: cuando una pantalla recibe lo nuevo, sus mandos ya están.
        let vivo = def.en_vivo(&contenido, previo.as_ref().map(|(e, at)| (e, *at))).unwrap_or_default();
        app.estado.poner("live", valor!({ "uid": uid, "state": vivo }));
        let atras = i.atras.as_ref().map(|a| {
            let (por, por_id) = a.por.as_ref().map(|p| (p.nombre.as_str(), p.id.as_str())).unzip();
            valor!({ "uid": uid, "title": titulo(app, viejo), "kind": viejo["kind"], "orderId": viejo["source"]["orderId"], "at": a.at, "by": por, "byId": por_id })
        });
        let siguiente = self.siguiente(app, i, &item);
        self.al_aire(app, valor!({ "item": item, "mode": modo, "over": null, "next": siguiente, "back": atras }));
        self.programar_fin(app, i);
        Ok(item)
    }

    /// Qué pondrá «Siguiente»: `{ over, step, steps }`, lo que diga su tipo (`{ animation: true }`), `{ title, kind, step, steps, inside }`, `{ end }` o `{ end, gone }`.
    fn siguiente(&self, app: &App, i: &Interior, item: &Value) -> Value {
        if item.is_null() {
            return Value::Null;
        }
        if let Some(o) = &i.encima {
            let paso = o["step"].as_i64().unwrap_or(0) + 1;
            return valor!({ "over": true, "step": (paso < o["steps"].as_i64().unwrap_or(0)).then_some(paso), "steps": o["steps"] });
        }
        if let Some(propio) = tipo_de(app, item).and_then(|d| d.siguiente(item)) {
            return propio;
        }
        let fuente = &item["source"];
        let (kind, datos, paso) = (fuente["kind"].as_str().unwrap_or_default(), &fuente["data"], entero_js(&fuente["step"]));
        if let Some(id) = fuente["orderId"].as_str().filter(|id| !id.is_empty()) {
            let Some(orden) = app.servicio::<Orden>().filter(|o| o.tiene(id)) else { return valor!({ "end": true, "gone": true }) };
            return match orden.vecino(app, id, paso, 1) {
                Some(v) => valor!({ "title": v.titulo, "kind": v.kind, "orderId": v.order_id, "step": v.paso, "steps": v.pasos, "inside": v.order_id == id }),
                None => valor!({ "end": true }),
            };
        }
        let def = app.tipo_de(kind);
        let Some((datos_sig, paso_sig)) = def.as_ref().and_then(|d| d.vecino(datos, paso, 1)) else { return valor!({ "end": true }) };
        let info = def.and_then(|d| d.describir(&datos_sig)).unwrap_or_default();
        let titulo = [&info["title"], &item["title"]].into_iter().find(|t| !t.is_null()).cloned().unwrap_or(valor!(""));
        let pasos = if info["steps"].is_null() { valor!(1) } else { info["steps"].clone() };
        valor!({ "title": titulo, "kind": kind, "step": paso_sig, "steps": pasos, "inside": datos_sig == *datos })
    }

    /// Lo que se reproduce y tiene final: al llegar a él, la proyección pasa sola a «Solo fondo».
    fn programar_fin(&self, app: &App, i: &mut Interior) {
        i.fin += 1;
        let (vez, p, vivo) = (i.fin, app.estado.leer("projection"), app.estado.leer("live"));
        let item = &p["item"];
        if p["mode"] != "live" || item.is_null() || vivo["uid"] != item["uid"] || !verdadero(&vivo["state"]) {
            return;
        }
        let Some(def) = tipo_de(app, item) else { return };
        let Some(hasta) = def.termina(&vivo["state"]).filter(|t| t.is_finite()) else { return };
        let (app, uid) = (app.clone(), item["uid"].clone());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis((hasta - ahora_ms() as f64).max(0.0) as u64 + 60)).await;
            let Some(p) = app.servicio::<Proyeccion>() else { return };
            let mut i = bloquear(&p.interior);
            let st = app.estado.leer("projection");
            if i.fin != vez || st["item"]["uid"] != uid || st["mode"] != "live" {
                return;
            }
            // Pudo pausarse o saltar atrás mientras tanto: entonces aún no ha terminado.
            match def.termina(&app.estado.leer("live")["state"]) {
                Some(f) if f.is_finite() && f <= ahora_ms() as f64 + 50.0 => p.poner_modo(&app, &mut i, "clear", true),
                _ => p.programar_fin(&app, &mut i),
            }
        });
    }

    /// Al dejar de verse («Negro», «Solo fondo») lo que suena se pausa; al volver al aire, sigue. `terminado`: terminó
    /// solo, y ahí no hay nada que seguir.
    fn poner_modo(&self, app: &App, i: &mut Interior, modo: &str, terminado: bool) {
        let st = app.estado.leer("projection");
        let item = &st["item"];
        let modo = if modo == "live" && item.is_null() { "clear" } else { modo };
        let vivo = app.estado.leer("live");
        let mio = tipo_de(app, item).filter(|_| vivo["uid"] == item["uid"] && verdadero(&vivo["state"]));
        if let Some(def) = &mio {
            if modo != "live" {
                if let Some(oculto) = def.ocultar(&vivo["state"], item, ahora_ms()) {
                    if !terminado && verdadero(&vivo["state"]["clock"]["playing"]) && !verdadero(&oculto["clock"]["playing"]) {
                        i.seguir = item["uid"].as_u64();
                    }
                    app.estado.poner("live", valor!({ "state": oculto }));
                }
            } else if i.seguir.is_some() && i.seguir == item["uid"].as_u64() {
                if let Ok(e) = def.mandar(&vivo["state"], &valor!({ "playing": true }), item, ahora_ms()) {
                    app.estado.poner("live", valor!({ "state": e }));
                }
            }
        }
        if modo == "live" {
            i.seguir = None;
        }
        self.al_aire(app, valor!({ "mode": modo }));
        self.programar_fin(app, i);
    }

    fn limpiar(&self, app: &App, i: &mut Interior) {
        i.atras = None;
        i.encima = None;
        app.estado.poner("live", valor!({ "uid": 0, "state": null }));
        self.al_aire(app, valor!({ "item": null, "mode": "clear", "back": null, "over": null, "next": null }));
        self.programar_fin(app, i);
    }

    /// Pone el paso `paso` de la capa del orador, o la quita con `None`.
    fn poner_encima(&self, app: &App, i: &mut Interior, paso: Option<i64>) {
        i.encima = match (paso, i.encima.take()) {
            (Some(paso), Some(mut o)) => {
                i.uid += 1;
                o["content"] = app.tipo_de(PASAJE).and_then(|d| d.resolver(&o["data"], Some(paso))).unwrap_or_default();
                o["step"] = valor!(paso);
                o["uid"] = valor!(i.uid);
                Some(o)
            }
            _ => None,
        };
        let siguiente = self.siguiente(app, i, &app.estado.leer("projection")["item"]);
        app.estado.poner("projection", valor!({ "over": i.encima, "next": siguiente }));
    }

    fn poner_estilos(&self, app: &App, parche: &Value, extra: Value) {
        let mut estilos = app.estado.leer("projection")["styles"].clone();
        if let Some(m) = estilos.as_object_mut() {
            m.extend(parche.as_object().into_iter().flatten().filter(|(k, v)| estilo_valido(k, v)).map(|(k, v)| (k.clone(), v.clone())));
            m.extend(extra.as_object().cloned().unwrap_or_default());
        }
        self.guardar("styles", estilos.clone());
        app.estado.poner("projection", valor!({ "styles": estilos }));
    }

    fn fondos(&self) -> Vec<Value> {
        self.guardado.con(|g| g["backgrounds"].as_array().cloned().unwrap_or_default())
    }

    fn publicar_fondos(&self, app: &App) {
        let lista: Vec<Value> = self.fondos().iter().map(|b| valor!({ "id": b["id"], "url": format!("/media/{}", texto_js(&b["file"])) })).collect();
        app.estado.poner("projection", valor!({ "backgrounds": lista }));
    }

    /// El archivo (dentro de `data/media`) de una imagen de fondo guardada.
    fn fondo(&self, id: &Value) -> Result<String, HttpError> {
        self.fondos().iter().find(|b| b["id"] == *id).map(|b| texto_js(&b["file"])).ok_or_else(|| HttpError::new(404, "Esa imagen de fondo ya no está."))
    }
}

type Manejo = fn(&Proyeccion, &App, &Ctx, &mut Interior, Value) -> Result<Value, HttpError>;

/// Una orden de la proyección, con su candado puesto de principio a fin.
fn accion(app: &App, p: &Arc<Proyeccion>, tipo: &str, permiso: &'static str, f: Manejo) {
    let p = p.clone();
    app.accion(tipo, Some(permiso), move |app, ctx, datos| {
        let p = p.clone();
        async move { f(&p, &app, &ctx, &mut bloquear(&p.interior), datos) }
    });
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("proyeccion", valor!({ "styles": {}, "displayOn": true, "volume": 1, "backgrounds": [] }));
    let medios = app.datos.join("media");
    guardado.con(|g| {
        // Un fondo cuyo archivo ya no está se olvida.
        let lista: Vec<Value> = g["backgrounds"].as_array().into_iter().flatten().filter(|b| b["file"].as_str().is_some_and(|f| medios.join(f).is_file())).cloned().collect();
        g["backgrounds"] = valor!(lista);
    });
    let (estilos, volumen, pantalla) = guardado.con(|g| {
        let mut estilos = estilos_por_defecto();
        if let (Some(m), Some(propios)) = (estilos.as_object_mut(), g["styles"].as_object()) {
            m.extend(propios.clone());
        }
        let volumen = if g["volume"].as_f64().is_some_and(|v| (0.0..=1.0).contains(&v)) { g["volume"].clone() } else { valor!(1) };
        (estilos, volumen, g["displayOn"].clone())
    });
    let p = Arc::new(Proyeccion { guardado, interior: Mutex::default() });
    app.estado.registrar("projection", valor!({
        "mode": "clear", // `live`: se ve; `clear`: solo fondo; `black`: negro
        "item": null,
        "styles": estilos,
        "backgrounds": [],
        "display": { "supported": true, "hasSecond": false, "on": pantalla, "open": false, "busy": null },
        "next": null,
        "back": null,
        "over": null,
    }));
    p.publicar_fondos(app);
    // Lo que cambia mientras algo está al aire va aparte, para que mover un mando no reenvíe todo el contenido.
    app.estado.registrar("live", valor!({ "uid": 0, "state": null, "volume": volumen }));
    // Dónde señala alguien, en fracciones de lo proyectado. No se guarda.
    app.estado.registrar("pointer", valor!({ "uid": 0, "x": null, "y": null }));
    app.dar_servicio(p.clone());
    app.tipo("testcard", Arc::new(PruebaImagen));

    accion(app, &p, "projection.show", "projection.control", |p, app, ctx, i, d| {
        let fuente = Fuente { kind: d["kind"].as_str().unwrap_or_default().into(), data: d["data"].clone(), step: entero_js(&d["step"]), order_id: None, por: actor(ctx) };
        p.presentar(app, i, fuente, "live", None, true)
    });
    // Cambia lo que está al aire por lo mismo en otra versión (o en dos) sin salir de donde estaba: conserva el paso y
    // el sitio en el orden. Solo entre tipos que digan qué es cada paso y, con un paso, con los mismos pasos.
    accion(app, &p, "projection.swap", "projection.control", |p, app, _, i, d| {
        let st = app.estado.leer("projection");
        let item = &st["item"];
        if item.is_null() {
            return Err(HttpError::new(409, "No hay nada al aire."));
        }
        let Some(kind) = d["kind"].as_str().filter(|_| d["data"].is_object()) else { return Err(HttpError::new(400, "Ese contenido no es válido.")) };
        let con_pasos = |t: Option<Arc<dyn Tipo>>| t.filter(|t| t.ids_pasos(&Value::Null).is_some());
        let (Some(era), Some(nuevo)) = (con_pasos(tipo_de(app, item)), con_pasos(app.tipo_de(kind))) else {
            return Err(HttpError::new(400, "Lo que está al aire no se puede cambiar así."));
        };
        let fuente = &item["source"];
        let paso = entero_js(&fuente["step"]);
        if paso.is_some() {
            let quiere = nuevo.resolver(&d["data"], None).ok_or_else(|| HttpError::new(404, NO_DISPONIBLE))?;
            if era.resolver(&fuente["data"], None).is_none_or(|a| era.ids_pasos(&a) != nuevo.ids_pasos(&quiere)) {
                return Err(HttpError::new(409, "Esa versión no tiene los mismos versículos que este pasaje del orden: proyéctalo desde la Biblia."));
            }
        }
        // Los mandos se conservan si el tipo es el mismo (la disposición de una comparación).
        let vivo = app.estado.leer("live");
        let previo = (item["kind"] == kind && vivo["uid"] == item["uid"]).then(|| (vivo["state"].clone(), ahora_ms()));
        let fuente = Fuente { kind: kind.into(), data: d["data"].clone(), step: paso, order_id: fuente["orderId"].as_str().map(String::from), por: None };
        p.presentar(app, i, fuente, st["mode"].as_str().unwrap_or("live"), previo, false) // cambiar la versión no es un salto
    });
    accion(app, &p, "projection.pointer", "projection.control", |_, app, _, _, d| {
        let st = app.estado.leer("projection");
        let dentro = |v: &Value| v.as_f64().is_some_and(|f| (0.0..=1.0).contains(&f));
        let puntero = match !st["item"].is_null() && st["mode"] == "live" && dentro(&d["x"]) && dentro(&d["y"]) {
            true => valor!({ "uid": st["item"]["uid"], "x": d["x"], "y": d["y"] }),
            false => valor!({ "uid": 0, "x": null, "y": null }),
        };
        app.estado.poner("pointer", puntero);
        Ok(Value::Null)
    });
    app.accion("projection.step", Some("projection.control"), paso);
    // Deshacer un salto: vuelve a lo de antes, al mismo punto, si nadie cambió lo que está al aire, en sus 10 s y si lo
    // pide quien saltó o Control total.
    accion(app, &p, "projection.back", "projection.control", |p, app, ctx, i, _| {
        let item = app.estado.leer("projection")["item"].clone();
        let Some(a) = i.atras.as_ref().filter(|a| item["uid"] == a.uid) else { return Err(HttpError::new(409, "Ya cambió lo que está al aire.")) };
        if ahora_ms().saturating_sub(a.at) > VOLVER_MS {
            return Err(HttpError::new(409, "Ya pasó el momento de volver."));
        }
        if let (Some(por), Some(s)) = (&a.por, &ctx.sesion) {
            if s.funcion.id != "control" && s.usuario.as_ref().map(|u| &u.id) != Some(&por.id) {
                return Err(HttpError::new(409, format!("Esto lo puso {}: solo esa persona o Control total pueden volver atrás.", por.nombre)));
            }
        }
        let (fuente, modo, estado, at) = (Fuente::de(&a.fuente), a.modo.clone(), a.estado.clone(), a.at);
        let def = app.tipo_de(&fuente.kind);
        let mostrado = p.presentar(app, i, fuente, &modo, verdadero(&estado).then(|| (estado.clone(), at)), false)?;
        // Lo que sonaba vuelve a sonar: su `live` lo dejó en pausa donde iba.
        let vivo = app.estado.leer("live");
        if verdadero(&estado["clock"]["playing"]) && modo == "live" && verdadero(&vivo["state"]) {
            if let Some(Ok(e)) = def.map(|d| d.mandar(&vivo["state"], &valor!({ "playing": true }), &mostrado, ahora_ms())) {
                app.estado.poner("live", valor!({ "state": e }));
                p.programar_fin(app, i);
            }
        }
        Ok(mostrado)
    });
    // La capa del orador: un pasaje encima de lo que está al aire, sin cambiarlo. Se quita sola si cambia lo de abajo;
    // «Siguiente» pasa sus versículos. Sin nada al aire no hay qué tapar: se proyecta.
    accion(app, &p, "projection.over", "projection.control", |p, app, _, i, d| {
        let datos = &d["data"];
        let def = app.tipo_de(PASAJE).filter(|_| datos.is_object()).ok_or_else(|| HttpError::new(400, "Falta qué poner encima."))?;
        let info = def.describir(datos).ok_or_else(|| HttpError::new(404, "Ese pasaje no está en esa versión."))?;
        if app.estado.leer("projection")["item"].is_null() {
            return p.presentar(app, i, Fuente { kind: PASAJE.into(), data: datos.clone(), step: Some(0), order_id: None, por: None }, "live", None, true);
        }
        let pasos = info["steps"].as_i64().unwrap_or(0);
        let paso = entero_js(&d["step"]).filter(|s| *s >= 0 && *s < pasos).unwrap_or(0);
        i.encima = Some(valor!({ "kind": PASAJE, "data": info["data"], "steps": info["steps"], "title": info["title"] }));
        p.poner_encima(app, i, Some(paso));
        Ok(app.estado.leer("projection")["item"].clone())
    });
    accion(app, &p, "projection.overClear", "projection.control", |p, app, _, i, _| {
        if i.encima.is_some() {
            p.poner_encima(app, i, None);
        }
        Ok(Value::Null)
    });
    accion(app, &p, "projection.mode", "projection.control", |p, app, _, i, d| {
        let modo = d["mode"].as_str().filter(|m| ["live", "clear", "black"].contains(m)).ok_or_else(|| HttpError::new(400, "Modo no válido."))?;
        p.poner_modo(app, i, modo, false);
        Ok(Value::Null)
    });
    accion(app, &p, "projection.clear", "projection.control", |p, app, _, i, _| {
        p.limpiar(app, i);
        Ok(Value::Null)
    });
    // Una orden para los mandos de lo que está al aire: qué órdenes valen lo decide su tipo.
    accion(app, &p, "projection.control", "projection.control", |p, app, _, i, d| {
        let (st, vivo) = (app.estado.leer("projection"), app.estado.leer("live"));
        let item = &st["item"];
        let def = tipo_de(app, item).filter(|_| vivo["uid"] == item["uid"] && verdadero(&vivo["state"])).ok_or_else(|| HttpError::new(409, SIN_MANDOS))?;
        let parche = if d.is_object() { d } else { valor!({}) };
        if parche.get("playing").is_some() {
            i.seguir = None; // alguien decidió: ya no es lo que pausó «Negro»
        }
        let nuevo = def.mandar(&vivo["state"], &parche, item, ahora_ms())?;
        app.estado.poner("live", valor!({ "state": nuevo }));
        // Pedir que suene algo oculto lo vuelve a mostrar.
        if parche["playing"] == true && st["mode"] != "live" {
            p.al_aire(app, valor!({ "mode": "live" }));
        } else {
            p.tocar(app);
        }
        p.programar_fin(app, i);
        Ok(Value::Null)
    });
    // El volumen general de Manna. No toca el del equipo.
    accion(app, &p, "projection.volume", "projection.control", |p, app, _, _, d| {
        if !d["volume"].as_f64().is_some_and(|v| (0.0..=1.0).contains(&v)) {
            return Err(HttpError::new(400, "El volumen va de 0 a 1."));
        }
        p.guardar("volume", d["volume"].clone());
        app.estado.poner("live", valor!({ "volume": d["volume"] }));
        Ok(Value::Null)
    });
    // Al elegir un color deja de usarse la imagen, pero la imagen sigue en la galería.
    accion(app, &p, "projection.styles", "projection.style", |p, app, _, _, d| {
        let deja_imagen = verdadero(&d["backgroundType"]) && d["backgroundType"] != "image";
        p.poner_estilos(app, &d, if deja_imagen { valor!({ "bgImage": "" }) } else { valor!({}) });
        Ok(Value::Null)
    });
    accion(app, &p, "projection.background", "projection.style", |p, app, _, _, d| {
        let archivo = p.fondo(&d["id"])?;
        p.poner_estilos(app, &valor!({}), valor!({ "backgroundType": "image", "bgImage": format!("/media/{archivo}") }));
        Ok(Value::Null)
    });
    // Si era la que estaba puesta, se vuelve al color.
    accion(app, &p, "projection.backgroundRemove", "projection.style", |p, app, _, _, d| {
        let archivo = p.fondo(&d["id"])?;
        let estilos = app.estado.leer("projection")["styles"].clone();
        let _ = std::fs::remove_file(app.datos.join("media").join(&archivo));
        let _ = p.guardado.cambiar(|g| {
            if let Some(l) = g["backgrounds"].as_array_mut() {
                l.retain(|b| b["id"] != d["id"]);
            }
            Ok::<_, HttpError>(())
        });
        p.publicar_fondos(app);
        if estilos["bgImage"] == format!("/media/{archivo}").as_str() {
            let tipo = if verdadero(&estilos["bgGradient"]) { "gradient" } else { "solid" };
            p.poner_estilos(app, &valor!({}), valor!({ "backgroundType": tipo, "bgImage": "" }));
        }
        Ok(Value::Null)
    });
    // MANNA_SIN_VENTANA=1 (pruebas y demostraciones) hace como si no hubiera segunda pantalla: un Manna de prueba no
    // abre su proyección (ni suena) en el proyector de verdad.
    accion(app, &p, "projection.display", "system.display", |p, app, _, _, d| {
        let on = verdadero(&d["on"]);
        let mut pantalla = app.estado.leer("projection")["display"].clone();
        if on && (activa("MANNA_SIN_VENTANA") || !verdadero(&pantalla["hasSecond"])) {
            return Err(HttpError::new(409, "No hay una segunda pantalla conectada al equipo principal."));
        }
        p.guardar("displayOn", valor!(on));
        pantalla["on"] = valor!(on);
        app.estado.poner("projection", valor!({ "display": pantalla }));
        Ok(Value::Null)
    });

    // `at` marca la última vez que Manna estuvo vivo con eso al aire.
    let latido = app.clone();
    tokio::spawn(async move {
        let minuto = Duration::from_secs(60);
        let mut tic = tokio::time::interval_at(tokio::time::Instant::now() + minuto, minuto);
        loop {
            tic.tick().await;
            if let Some(p) = latido.servicio::<Proyeccion>() {
                let _i = bloquear(&p.interior);
                if !latido.estado.leer("projection")["item"].is_null() {
                    p.tocar(&latido);
                }
            }
        }
    });
    app.al_cerrar(cerrar);
    Router::new().route("/api/projection/background", post(subir_fondo))
}

/// Anterior y siguiente. `uid`: lo que veía quien pulsó; un segundo toque que aún veía lo de antes no pasa otra vez.
/// Del orden del culto, recorre los pasos del elemento y luego el vecino; si no, decide el tipo. Con la pantalla en
/// «Negro» o «Solo fondo», vuelve al aire con lo que sigue.
async fn paso(app: App, ctx: Ctx, d: Value) -> Result<Value, HttpError> {
    let Some(p) = app.servicio::<Proyeccion>() else { return Ok(Value::Null) };
    let delta = if d["delta"].as_f64().is_some_and(|x| x < 0.0) { -1 } else { 1 };
    let (item, def) = {
        let mut i = bloquear(&p.interior);
        let st = app.estado.leer("projection");
        let item = st["item"].clone();
        if item.is_null() {
            return Ok(Value::Null);
        }
        let visto = i.encima.as_ref().map_or(&item["uid"], |o| &o["uid"]).as_f64();
        if !d["uid"].is_null() && d["uid"].as_f64() != visto {
            return Ok(item);
        }
        // Con el versículo del orador encima, pasan sus versículos; tras el último, queda lo de debajo.
        if let Some(o) = &i.encima {
            let a = o["step"].as_i64().unwrap_or(0) + delta;
            let dentro = a >= 0 && a < o["steps"].as_i64().unwrap_or(0);
            p.poner_encima(&app, &mut i, dentro.then_some(a));
            if st["mode"] != "live" {
                p.poner_modo(&app, &mut i, "live", false);
            }
            return Ok(app.estado.leer("projection")["item"].clone());
        }
        let def = tipo_de(&app, &item);
        (item, def)
    };
    // El tipo puede dar el paso por su cuenta (PowerPoint en vivo pasa también las animaciones).
    if let Some(def) = &def {
        if def.dar_paso(&item, delta).await {
            let mut i = bloquear(&p.interior);
            if app.estado.leer("projection")["mode"] != "live" {
                p.poner_modo(&app, &mut i, "live", false);
            }
            return Ok(app.estado.leer("projection")["item"].clone());
        }
    }
    let mut i = bloquear(&p.interior);
    // Mientras se esperaba al tipo, otro pudo proyectar algo: eso manda.
    let ahora = app.estado.leer("projection")["item"].clone();
    if ahora["uid"] != item["uid"] {
        return Ok(ahora);
    }
    // Cortar algo que suena no es el paso que tocaba: se puede deshacer.
    let vivo = app.estado.leer("live");
    let sonando = vivo["uid"] == item["uid"] && verdadero(&vivo["state"]) && def.as_ref().and_then(|d| d.termina(&vivo["state"])).is_some_and(f64::is_finite);
    let fuente = &item["source"];
    let (kind, datos, paso) = (fuente["kind"].as_str().unwrap_or_default(), &fuente["data"], entero_js(&fuente["step"]));
    let por = actor(&ctx);
    if let Some(id) = fuente["orderId"].as_str().filter(|id| !id.is_empty()) {
        // Lo que salió del orden mientras estaba al aire no sigue por su cuenta.
        let Some(orden) = app.servicio::<Orden>().filter(|o| o.tiene(id)) else { return Ok(Value::Null) };
        let Some(v) = orden.vecino(&app, id, paso, delta) else { return Ok(Value::Null) };
        // Dentro del mismo elemento siguen los pasos de lo que está al aire (`projection.swap` pudo cambiar su versión).
        let mismo = v.order_id == id && def.as_ref().is_some_and(|d| d.ids_pasos(&Value::Null).is_some());
        let (kind, data) = if mismo { (kind.to_string(), datos.clone()) } else { (v.kind, v.data) };
        return p.presentar(&app, &mut i, Fuente { kind, data, step: Some(v.paso), order_id: Some(v.order_id), por }, "live", None, sonando);
    }
    let Some((data, step)) = def.as_ref().and_then(|d| d.vecino(datos, paso, delta)) else { return Ok(Value::Null) };
    p.presentar(&app, &mut i, Fuente { kind: kind.into(), data, step, order_id: None, por }, "live", None, sonando)
}

/// Sube una imagen de fondo, la guarda en la galería (`data/media/fondos`) y la pone.
async fn subir_fondo(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("projection.style"))?;
    let tipo = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("").trim().to_string();
    if !TIPOS_IMAGEN.contains(&tipo.as_str()) {
        return Err(HttpError::new(415, "Usa una imagen JPG, PNG, WebP o GIF."));
    }
    let p = app.servicio::<Proyeccion>().ok_or_else(|| HttpError::interno("sin proyección"))?;
    if p.fondos().len() >= FONDOS_MAX {
        return Err(HttpError::new(409, format!("Ya hay {FONDOS_MAX} imágenes de fondo guardadas. Elimina alguna antes de subir otra.")));
    }
    let cuerpo = leer(req, FONDO_MAX).await?;
    if cuerpo.is_empty() {
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    // Se mira solo la cabecera: un JPG de cámara puede traer mucho antes de sus medidas.
    let Some((formato, ..)) = info_imagen(&cuerpo[..cuerpo.len().min(1 << 20)]) else {
        return Err(HttpError::new(415, "Ese archivo no es una imagen que Manna pueda mostrar. Usa JPG, PNG, WebP o GIF."));
    };
    let id = azar_hex(6);
    let archivo = format!("fondos/{id}{}", extension(formato));
    let destino = app.datos.join("media").join(&archivo);
    // A un archivo provisional y luego su nombre: nunca queda uno a medias.
    let parcial = destino.with_extension("parcial");
    async {
        tokio::fs::create_dir_all(app.datos.join("media").join("fondos")).await?;
        tokio::fs::write(&parcial, &cuerpo).await?;
        tokio::fs::rename(&parcial, &destino).await
    }
    .await
    .map_err(HttpError::interno)?;
    let url = format!("/media/{archivo}");
    let _i = bloquear(&p.interior);
    let _ = p.guardado.cambiar(|g| {
        if let Some(l) = g["backgrounds"].as_array_mut() {
            l.push(valor!({ "id": id, "file": archivo, "added": ahora_ms() }));
        }
        Ok::<_, HttpError>(())
    });
    p.publicar_fondos(&app);
    p.poner_estilos(&app, &valor!({}), valor!({ "backgroundType": "image", "bgImage": url }));
    Ok(json(valor!({ "id": id, "url": url })))
}

/// Lo que suena se pausa antes de cerrar, para que todas las pantallas se paren en el mismo punto y se guarde ahí.
fn cerrar(app: &App) {
    let Some(p) = app.servicio::<Proyeccion>() else { return };
    let _i = bloquear(&p.interior);
    let (item, vivo) = (app.estado.leer("projection")["item"].clone(), app.estado.leer("live"));
    if item.is_null() {
        return;
    }
    if vivo["uid"] == item["uid"] && verdadero(&vivo["state"]["clock"]["playing"]) {
        if let Some(Ok(e)) = tipo_de(app, &item).map(|d| d.mandar(&vivo["state"], &valor!({ "playing": false }), &item, ahora_ms())) {
            app.estado.poner("live", valor!({ "state": e }));
        }
    }
    p.tocar(app);
}

/// Si Manna se cerró hace menos de 15 minutos con algo al aire, lo vuelve a poner (en pausa si sonaba). Se llama con
/// todos los tipos ya registrados.
pub fn restaurar(app: &App) {
    let Some(p) = app.servicio::<Proyeccion>() else { return };
    let guardado = p.guardado.con(|g| g["live"].clone());
    let fuente = &guardado["source"];
    let Some(at) = guardado["at"].as_u64() else { return };
    let ahora = ahora_ms();
    if !verdadero(&fuente["kind"]) || !verdadero(&fuente["data"]) || at > ahora || ahora - at > RECUPERAR_MS {
        return;
    }
    let modo = guardado["mode"].as_str().filter(|m| ["live", "clear", "black"].contains(m)).unwrap_or("live");
    let previo = guardado["state"].is_object().then(|| (guardado["state"].clone(), at));
    let mut i = bloquear(&p.interior);
    let _ = p.presentar(app, &mut i, Fuente::de(fuente), modo, previo, false); // si ya no existe, no vuelve
}

/// Proyecta un elemento del orden del culto (`order.show`).
pub fn mostrar(app: &App, f: Fuente) -> Result<Value, HttpError> {
    let p = app.servicio::<Proyeccion>().ok_or_else(|| HttpError::interno("sin proyección"))?;
    let mut i = bloquear(&p.interior);
    p.presentar(app, &mut i, f, "live", None, true)
}

/// Un paso que da el propio tipo (`lyrics`, DeckCraft): no es un salto, así que no se ofrece deshacerlo.
pub fn mostrar_paso(app: &App, f: Fuente) -> Result<Value, HttpError> {
    let p = app.servicio::<Proyeccion>().ok_or_else(|| HttpError::interno("sin proyección"))?;
    let mut i = bloquear(&p.interior);
    p.presentar(app, &mut i, f, "live", None, false)
}

/// Da un paso como `projection.step`, sin sesión (lo usa DeckCraft al pasar de la última diapositiva).
pub async fn avanzar(app: &App, delta: i64) -> Result<Value, HttpError> {
    let ctx = Ctx { local: true, internet: false, ip: String::new(), sesion: None, ventana: false, https: false };
    paso(app.clone(), ctx, valor!({ "delta": delta })).await
}

/// Vuelve a resolver lo que está al aire sin tocar sus mandos: para cuando su contenido cambia por detrás.
pub fn refrescar(app: &App) {
    let Some(p) = app.servicio::<Proyeccion>() else { return };
    let _i = bloquear(&p.interior);
    let item = app.estado.leer("projection")["item"].clone();
    let fuente = &item["source"];
    let contenido = tipo_de(app, &item).and_then(|d| d.resolver(&fuente["data"], entero_js(&fuente["step"])));
    let Some(contenido) = contenido.filter(|c| !verdadero(&c["unavailable"])) else { return };
    let nuevo = armar(item["kind"].as_str().unwrap_or_default(), &contenido, item["uid"].clone(), fuente.clone());
    if nuevo != item {
        app.estado.poner("projection", valor!({ "item": nuevo }));
    }
}

/// Si lo que está al aire ya no existe (se borró de su biblioteca), deja la pantalla en «Solo fondo» (`services.projection.prune`).
pub fn podar(app: &App) {
    let Some(p) = app.servicio::<Proyeccion>() else { return };
    let mut i = bloquear(&p.interior);
    let item = app.estado.leer("projection")["item"].clone();
    if item.is_null() {
        return;
    }
    let fuente = &item["source"];
    let vivo = tipo_de(app, &item)
        .and_then(|d| d.resolver(&fuente["data"], entero_js(&fuente["step"])))
        .is_some();
    if !vivo {
        p.limpiar(app, &mut i);
    }
}

/// Vuelve a decir qué pondrá «Siguiente»: lo llama el orden del culto cuando cambia.
pub fn publicar_siguiente(app: &App) {
    let Some(p) = app.servicio::<Proyeccion>() else { return };
    let i = bloquear(&p.interior);
    let st = app.estado.leer("projection");
    let siguiente = p.siguiente(app, &i, &st["item"]);
    if siguiente != st["next"] {
        app.estado.poner("projection", valor!({ "next": siguiente }));
    }
}

/// La imagen de prueba: para encuadrar el proyector (bordes, colores) y, con su cronómetro, ver que todas las pantallas
/// van a la par. Es el ejemplo más pequeño de un tipo con mandos en vivo.
struct PruebaImagen;

impl Tipo for PruebaImagen {
    fn etiqueta(&self) -> &'static str {
        "Imagen de prueba"
    }
    fn describir(&self, _: &Value) -> Option<Value> {
        Some(valor!({ "title": "Imagen de prueba", "subtitle": "Para encuadrar la pantalla", "steps": 1, "data": {} }))
    }
    fn resolver(&self, _: &Value, _: Option<i64>) -> Option<Value> {
        Some(valor!({ "title": "Imagen de prueba" }))
    }
    fn en_vivo(&self, _: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        Some(match previo {
            Some((e, at)) if e["pattern"].as_str().is_some_and(|p| PATRONES.contains(&p)) => valor!({ "pattern": e["pattern"], "clock": Reloj::congelar(&e["clock"], at).valor() }),
            _ => valor!({ "pattern": "ajuste", "clock": Reloj::nuevo(None, ahora_ms()).valor() }),
        })
    }
    fn mandar(&self, estado: &Value, parche: &Value, _: &Value, ahora: u64) -> Result<Value, HttpError> {
        if parche.get("pattern").is_some_and(|p| !p.as_str().is_some_and(|p| PATRONES.contains(&p))) {
            return Err(HttpError::new(400, "Esa imagen de prueba no existe."));
        }
        let reloj = Reloj::de(&estado["clock"]).unwrap_or_else(|| Reloj::nuevo(None, ahora)).aplicar(parche, ahora)?;
        Ok(valor!({ "pattern": parche.get("pattern").unwrap_or(&estado["pattern"]), "clock": reloj.valor() }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn estilos_como_manna_web() {
        assert!(estilo_valido("bgColor", &valor!("#11AAff")) && !estilo_valido("bgColor", &valor!("#11aaf")));
        assert!(estilo_valido("fontSize", &valor!(60)) && !estilo_valido("fontSize", &valor!("60")));
        assert!(degradado("radial-gradient(ellipse at center, #1e293b 0%, #0f172a 100%)"));
        assert!(degradado("LINEAR-gradient(to right, rgba(0,0,0,.5), #fff)"));
        assert!(!degradado("linear-gradient()") && !degradado("url(x)") && !degradado("linear-gradient(a;b)"));
        assert!(!estilo_valido("otra", &valor!(1)));
    }
}
