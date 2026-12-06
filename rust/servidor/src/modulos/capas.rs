//! Las capas (`server/modules/layers/`): cuatro, encima de todo lo que se proyecte (también con «Negro» y «Solo fondo»)
//! hasta que alguien las quite; la 1 encima de lo que está al aire y así hasta la 4. Cada una lleva un elemento de un
//! tipo que lo admita (`Tipo::capa`). Se guardan en `data/capas.json` y vuelven siempre al arrancar.
//!
//! Estado `layers.slots`: `[{ n, kind, data, title, label, visible, ready, uid, content }]` (vacía: `{ n }`). `uid`
//! cambia al poner un elemento y al recargarlo; `ready`: ya se puede cargar.
use crate::{
    almacen::Almacen,
    bloquear, entero_js,
    http::HttpError,
    modulos::{paginas, tipos::Tipo},
    texto_js, verdadero, App,
};
use axum::Router;
use serde_json::{json as valor, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::task::JoinHandle;

const CUANTAS: usize = 4;
const SEGUNDOS_COMPROBAR: u64 = 8;
const REVISAR_MS: u64 = 60_000;
const REINTENTO_MS: u64 = 15_000;

pub struct Capas {
    guardado: Arc<Almacen>,
    interior: Mutex<Interior>,
}

pub struct Interior {
    uid: u64,
    ranuras: [Option<Ranura>; CUANTAS],
    tareas: [Option<JoinHandle<()>>; CUANTAS],
    cerrado: bool,
}

fn reintento_ms() -> u64 {
    std::env::var("MANNA_CAPAS_REINTENTO_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&ms| ms > 0)
        .unwrap_or(REINTENTO_MS)
}

struct Ranura {
    kind: String,
    data: Value,
    visible: bool,
    uid: u64,
    ready: bool,
}

fn de_capa(app: &App, kind: &str) -> Option<Arc<dyn Tipo>> {
    app.tipo_de(kind).filter(|t| t.capa())
}

fn contenido(app: &App, r: &Ranura) -> Value {
    de_capa(app, &r.kind).and_then(|t| t.resolver(&r.data, None)).unwrap_or_default()
}

/// La capa `n` (de 1 a 4), como índice.
fn ranura(n: &Value) -> Result<usize, HttpError> {
    entero_js(n).filter(|n| (1..=CUANTAS as i64).contains(n)).map(|n| n as usize - 1).ok_or_else(|| HttpError::new(400, "Esa capa no existe: son de la 1 a la 4."))
}

fn llena(i: &Interior, n: &Value) -> Result<usize, HttpError> {
    let k = ranura(n)?;
    if i.ranuras[k].is_none() {
        return Err(HttpError::new(409, format!("La capa {} está vacía.", k + 1)));
    }
    Ok(k)
}

impl Capas {
    /// Lo que tiene cada capa se lee de su módulo cada vez que se publica.
    fn publicar(&self, app: &App, i: &Interior) {
        let lista: Vec<Value> = i
            .ranuras
            .iter()
            .enumerate()
            .map(|(k, r)| match r {
                None => valor!({ "n": k + 1 }),
                Some(r) => {
                    let def = de_capa(app, &r.kind);
                    let titulo = def.as_ref().and_then(|t| t.describir(&r.data)).map(|d| d["title"].clone()).filter(|t| !t.is_null()).unwrap_or(valor!("Ya no está"));
                    valor!({
                        "n": k + 1, "kind": r.kind, "data": r.data, "title": titulo, "label": def.map_or("", |t| t.etiqueta()),
                        "visible": r.visible, "ready": r.ready, "uid": r.uid, "content": contenido(app, r),
                    })
                }
            })
            .collect();
        app.estado.poner("layers", valor!({ "slots": lista }));
    }

    fn confirmar(&self, app: &App, i: &Interior) {
        let guardar: Vec<Value> = i.ranuras.iter().map(|r| r.as_ref().map_or(Value::Null, |r| valor!({ "kind": r.kind, "data": r.data, "visible": r.visible }))).collect();
        let _ = self.guardado.cambiar(|v| {
            v["slots"] = valor!(guardar);
            Ok::<_, HttpError>(())
        });
        self.publicar(app, i);
    }

    /// Una página de internet solo se carga cuando su dirección contesta: si no, se vería la página de error del
    /// navegador encima del culto. Lo demás está listo enseguida.
    fn comprobar(self: &Arc<Self>, app: &App, i: &mut Interior, k: usize) {
        if let Some(t) = i.tareas[k].take() {
            t.abort();
        }
        if i.cerrado {
            return;
        }
        let Some(r) = &i.ranuras[k] else { return };
        let uid = r.uid;
        let c = contenido(app, r);
        let remota = (verdadero(&c["url"]) && !verdadero(&c["file"])).then(|| texto_js(&c["url"]));
        let Some(url) = remota else {
            if let Some(r) = i.ranuras[k].as_mut().filter(|r| !r.ready) {
                r.ready = true;
                self.publicar(app, i);
            }
            return;
        };
        let capas = Arc::clone(self);
        let app = app.clone();
        let reintento = reintento_ms();
        let tarea = tokio::spawn(async move {
            let mut actual = url;
            loop {
                // La petición se hace fuera del candado de Interior.
                let ok = tokio::task::spawn_blocking(move || paginas::pedir(&actual, SEGUNDOS_COMPROBAR).is_some())
                    .await
                    .unwrap_or(false);
                let espera = {
                    let mut i = bloquear(&capas.interior);
                    if i.cerrado {
                        return;
                    }
                    let cambio = match i.ranuras[k].as_mut().filter(|r| r.uid == uid) {
                        Some(r) => {
                            let cambio = r.ready != ok;
                            r.ready = ok;
                            cambio
                        }
                        None => return,
                    };
                    if cambio {
                        capas.publicar(&app, &i);
                    }
                    if ok { REVISAR_MS } else { reintento }
                };
                tokio::time::sleep(Duration::from_millis(espera)).await;
                let siguiente = {
                    let mut i = bloquear(&capas.interior);
                    if i.cerrado {
                        return;
                    }
                    let Some(r) = &i.ranuras[k] else {
                        return;
                    };
                    if r.uid != uid {
                        return;
                    }
                    let c = contenido(&app, r);
                    let remota = (verdadero(&c["url"]) && !verdadero(&c["file"])).then(|| texto_js(&c["url"]));
                    match remota {
                        Some(u) => Some(u),
                        None => {
                            if let Some(r) = i.ranuras[k].as_mut().filter(|r| !r.ready) {
                                r.ready = true;
                                capas.publicar(&app, &i);
                            }
                            None
                        }
                    }
                };
                let Some(u) = siguiente else { return };
                actual = u;
            }
        });
        i.tareas[k] = Some(tarea);
    }
}

type Manejo = fn(&Arc<Capas>, &App, &mut Interior, Value) -> Result<Value, HttpError>;

fn accion(app: &App, c: &Arc<Capas>, tipo: &str, permiso: &'static str, f: Manejo) {
    let c = c.clone();
    app.accion(tipo, Some(permiso), move |app, _, datos| {
        let c = c.clone();
        async move { f(&c, &app, &mut bloquear(&c.interior), datos) }
    });
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("capas", valor!({ "slots": [] }));
    let mut uid = 0;
    let ranuras = std::array::from_fn(|k| {
        let r = guardado.con(|v| v["slots"][k].clone());
        verdadero(&r["kind"]).then(|| {
            uid += 1;
            Ranura { kind: texto_js(&r["kind"]), data: r["data"].clone(), visible: r["visible"] != false, uid, ready: false }
        })
    });
    let c = Arc::new(Capas {
        guardado,
        interior: Mutex::new(Interior {
            uid,
            ranuras,
            tareas: std::array::from_fn(|_| None),
            cerrado: false,
        }),
    });
    app.estado.registrar("layers", valor!({ "slots": [] }));
    {
        let mut i = bloquear(&c.interior);
        c.publicar(app, &i);
        for k in 0..CUANTAS {
            c.comprobar(app, &mut i, k);
        }
    }
    let c_cierre = c.clone();
    app.al_cerrar(move |_| {
        let mut i = bloquear(&c_cierre.interior);
        i.cerrado = true;
        for t in &mut i.tareas {
            if let Some(h) = t.take() {
                h.abort();
            }
        }
    });
    app.dar_servicio(c.clone());

    // `visible: false` cambia lo que tiene una capa oculta sin mostrarla (el aspecto de un reloj, desde Tiempo).
    accion(app, &c, "layers.set", "layers.edit", |c, app, i, d| {
        let k = ranura(&d["n"])?;
        let kind = d["kind"].as_str().filter(|k| de_capa(app, k).is_some()).ok_or_else(|| HttpError::new(400, "Eso no se puede poner en una capa."))?;
        if !d["data"].is_object() {
            return Err(HttpError::new(400, "Falta qué poner en la capa."));
        }
        i.uid += 1;
        let r = Ranura { kind: kind.into(), data: d["data"].clone(), visible: d["visible"] != false, uid: i.uid, ready: false };
        let c_ = contenido(app, &r);
        if c_.is_null() {
            return Err(HttpError::new(404, "Eso ya no está."));
        }
        if verdadero(&c_["window"]) {
            return Err(HttpError::new(400, "Esa página no se deja mostrar dentro de Manna (se abre en su propia ventana): no puede ir en una capa."));
        }
        i.ranuras[k] = Some(r);
        c.confirmar(app, i);
        c.comprobar(app, i, k);
        Ok(valor!({ "n": d["n"] }))
    });
    accion(app, &c, "layers.visible", "projection.control", |c, app, i, d| {
        let k = llena(i, &d["n"])?;
        if let Some(r) = i.ranuras[k].as_mut() {
            r.visible = verdadero(&d["visible"]);
        }
        c.confirmar(app, i);
        Ok(Value::Null)
    });
    accion(app, &c, "layers.reload", "layers.edit", |c, app, i, d| {
        let k = llena(i, &d["n"])?;
        i.uid += 1;
        let uid = i.uid;
        if let Some(r) = i.ranuras[k].as_mut() {
            r.uid = uid;
            r.ready = false;
        }
        c.publicar(app, i);
        c.comprobar(app, i, k);
        Ok(Value::Null)
    });
    accion(app, &c, "layers.clear", "layers.edit", |c, app, i, d| {
        let k = llena(i, &d["n"])?;
        if let Some(t) = i.tareas[k].take() {
            t.abort();
        }
        i.ranuras[k] = None;
        c.confirmar(app, i);
        Ok(Value::Null)
    });
    Router::new()
}

/// Lo que tiene una capa cambió (un texto fijo, el nombre de un reloj): se vuelve a leer, sin recargarla.
pub fn refrescar(app: &App) {
    if let Some(c) = app.servicio::<Capas>() {
        c.publicar(app, &bloquear(&c.interior));
    }
}
