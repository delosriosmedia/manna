//! El orden del culto (`server/modules/order/`): los órdenes con dueño, fecha y favoritos (`data/orden.json`, versión
//! 2), el que está en uso (espacio `order`, la cola del culto, igual para todos) y el que tiene abierto cada persona
//! (espacio `orders`, de cada sesión: el administrador ve todos y los demás, los suyos). Un orden lo cambian su dueño y
//! el administrador. Al arrancar nada queda en uso, salvo en un reinicio, tras un corte de menos de 15 minutos o si hay
//! un solo orden de hoy.
//!
//! Un elemento es `{ id, kind, title, subtitle, steps, data }` (con `original` si tiene nombre propio) o una sección,
//! `{ id, kind: 'section', title }`, que no se proyecta.
use crate::{
    ahora_ms,
    almacen::Almacen,
    entero_js,
    http::{json, Ctx, HttpError},
    modulos::{
        proyeccion::{self, actor, Fuente},
        tipos::Tipo,
    },
    sesiones::Sesion,
    texto_js,
    usuarios::limpiar_nombre,
    uuid, verdadero, App,
};
use axum::{
    extract::{Path, State},
    response::Response,
    routing::get,
    Router,
};
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use serde_json::{json as valor, Value};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering::SeqCst},
        Arc,
    },
    time::Duration,
};

const PASOS_MAX: f64 = 200.0;
const CONSERVAR_MS: u64 = 15 * 60_000; // el mismo margen con que vuelve lo que estaba al aire
// Cuántos órdenes guarda cada iglesia (pedido del dueño, 2026-10-25); lo cambiará el superadministrador en `limit`.
const LIMITE: i64 = 20;
const BORRADOS_MS: u64 = 90 * 86_400_000;
const BORRADOS_MAX: usize = 500;
const MESES: [&str; 12] = ["ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.", "nov.", "dic."];
const NO_ELEMENTO: &str = "Ese elemento ya no está en el orden del culto.";

pub struct Orden {
    guardado: Arc<Almacen>,
    version: AtomicU64,
}

/// Lo que sigue en el orden en uso al pulsar «Anterior» o «Siguiente».
pub struct Vecino {
    pub kind: String,
    pub data: Value,
    pub paso: i64,
    pub order_id: String,
    pub titulo: Value,
    pub pasos: Value,
}

/// La fecha de un orden es el día del culto, «AAAA-MM-DD», con la hora del equipo principal.
pub fn dia_de(ms: u64) -> String {
    Local.timestamp_millis_opt(ms as i64).single().map(|t| t.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

fn hoy() -> String {
    dia_de(ahora_ms())
}

/// Como `new Date(…)` de Manna web, que con un año de menos de cuatro cifras no vuelve a dar el mismo texto.
pub fn dia_valido(dia: &str) -> bool {
    let b = dia.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && NaiveDate::parse_from_str(dia, "%Y-%m-%d").is_ok_and(|f| f.year() >= 1000)
}

/// El nombre que se propone (decisión 64): «Orden Ana 25 de oct.».
pub fn nombre_por_defecto(dueno: &str, dia: &str) -> String {
    let f = NaiveDate::parse_from_str(dia, "%Y-%m-%d").unwrap_or_default();
    format!("Orden {dueno} {} de {}", f.day(), MESES[f.month0() as usize])
}

/// `base`, o «base (2)», «base (3)»… si ya está entre `nombres` (sin contar mayúsculas).
pub fn nombre_unico(base: &str, nombres: &[String]) -> String {
    let tomados: Vec<String> = nombres.iter().map(|n| n.to_lowercase()).collect();
    let mut nombre = base.to_string();
    for n in 2.. {
        if !tomados.contains(&nombre.to_lowercase()) {
            break;
        }
        nombre = format!("{base} ({n})");
    }
    nombre
}

/// Lleva un elemento a otro puesto; con un puesto que no es número, no lo mueve.
pub fn mover(items: &mut Vec<Value>, id: &Value, hacia: f64) {
    let Some(desde) = items.iter().position(|i| i["id"] == *id) else { return };
    if hacia.is_nan() {
        return;
    }
    let hacia = hacia.trunc().min(items.len() as f64 - 1.0).max(0.0) as usize;
    if desde != hacia {
        let x = items.remove(desde);
        items.insert(hacia, x);
    }
}

/// Qué se proyecta al pulsar anterior (-1) o siguiente (1) desde el elemento `id` en `paso` (`None`: el elemento
/// entero). Primero sus pasos; después el elemento vecino, saltando las secciones.
pub fn vecino_en(items: &[Value], id: &str, paso: Option<i64>, delta: i64) -> Option<(usize, i64)> {
    let k = items.iter().position(|i| i["id"] == id)?;
    let pasos = |i: &Value| i["steps"].as_f64().unwrap_or(0.0);
    if let Some(dentro) = paso.map(|p| p + delta).filter(|d| *d >= 0 && (*d as f64) < pasos(&items[k])) {
        return Some((k, dentro));
    }
    let mut j = k as i64 + delta;
    while j >= 0 && (j as usize) < items.len() {
        let i = &items[j as usize];
        if i["kind"] != "section" && pasos(i) > 0.0 {
            return Some((j as usize, if delta > 0 { 0 } else { pasos(i) as i64 - 1 }));
        }
        j += delta;
    }
    None
}

/// Un nombre vacío, o igual al de su contenido, devuelve el elemento a su nombre original.
pub fn renombrar(item: &Value, titulo: &Value, descrito: Option<Value>) -> Value {
    let mut nuevo = item.clone();
    if item["kind"] == "section" {
        let t = limpiar_nombre(titulo, 60);
        if !t.is_empty() {
            nuevo["title"] = valor!(t);
        }
        return nuevo;
    }
    let original = [item["original"].clone(), descrito.unwrap_or_default()].into_iter().find(verdadero).unwrap_or_else(|| item["title"].clone());
    let nombre = limpiar_nombre(titulo, 120);
    if let Some(m) = nuevo.as_object_mut() {
        m.shift_remove("original");
    }
    if nombre.is_empty() || original == nombre.as_str() {
        nuevo["title"] = original;
    } else {
        nuevo["title"] = valor!(nombre);
        nuevo["original"] = original;
    }
    nuevo
}

fn numero_js(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
        Some(_) => f64::NAN,
    }
}

fn guardados(d: &Value) -> &[Value] {
    d["saved"].as_array().map_or(&[], Vec::as_slice)
}

fn indice(d: &Value, id: &Value) -> Option<usize> {
    id.as_str()?;
    guardados(d).iter().position(|o| o["id"] == *id)
}

fn en_uso(d: &Value) -> Option<usize> {
    indice(d, &d["active"])
}

fn puede(o: &Value, s: Option<&Sesion>) -> bool {
    s.is_some_and(|s| s.admin || s.usuario.as_ref().is_some_and(|u| o["owner"] == u.id.as_str()))
}

/// El orden que esa persona tiene abierto o, si no eligió, el que está en uso, si lo puede cambiar.
fn abierto(d: &Value, s: Option<&Sesion>) -> Option<usize> {
    let u = s?.usuario.as_ref()?;
    let suyo = |k: Option<usize>| k.filter(|&k| puede(&guardados(d)[k], s));
    suyo(indice(d, &d["editing"][u.id.as_str()])).or_else(|| suyo(en_uso(d)))
}

fn nombre_de(app: &App, id: &Value) -> Option<String> {
    app.sesiones.usuarios.obtener(id.as_str()?).map(|u| u.nombre).filter(|n| !n.is_empty())
}

fn nombre_dueno(app: &App, o: &Value) -> String {
    nombre_de(app, &o["owner"]).unwrap_or_else(|| "Alguien que ya no está".into())
}

fn nombres_de(d: &Value, dueno: &str) -> Vec<String> {
    guardados(d).iter().filter(|o| o["owner"] == dueno).map(|o| texto_js(&o["name"])).collect()
}

fn dueno_de(s: Option<&Sesion>) -> Result<String, HttpError> {
    s.and_then(|s| s.usuario.as_ref()).map(|u| u.id.clone()).ok_or_else(|| HttpError::new(401, "Entra con tu nombre para preparar un orden."))
}

fn nombre_orden(app: &App, d: &Value, nombre: &Value, dueno: &str, salvo: Option<usize>) -> Result<String, HttpError> {
    let limpio = limpiar_nombre(nombre, 60);
    if limpio.is_empty() {
        return Err(HttpError::new(400, "Escribe un nombre para el orden."));
    }
    let repetido = guardados(d).iter().enumerate().any(|(k, o)| Some(k) != salvo && o["owner"] == dueno && texto_js(&o["name"]).to_lowercase() == limpio.to_lowercase());
    if repetido {
        let quien = nombre_de(app, &valor!(dueno)).unwrap_or_else(|| "esa persona".into());
        return Err(HttpError::new(409, format!("Ya hay otro orden «{limpio}» de {quien}.")));
    }
    Ok(limpio)
}

fn dia_limpio(v: &Value) -> Result<String, HttpError> {
    Some(texto_js(v)).filter(|d| dia_valido(d)).ok_or_else(|| HttpError::new(400, "Esa fecha no es válida."))
}

/// Sin nombre, el de quien lo crea y el día. Con nada en uso, el nuevo pasa a ser el de la cola.
fn crear(app: &App, d: &mut Value, dueno: &str, nombre: &Value, fecha: &Value) -> Result<usize, HttpError> {
    let limite = d["limit"].as_i64().unwrap_or(LIMITE);
    if guardados(d).len() as i64 >= limite {
        return Err(HttpError::new(409, format!("Ya hay {limite} órdenes, el máximo de esta iglesia. Para crear otro, borra los antiguos que ya no se necesiten (los de otras personas los borra el administrador).")));
    }
    let dia = if fecha.is_null() || *fecha == "" { hoy() } else { dia_limpio(fecha)? };
    let nombre = match !nombre.is_null() && !limpiar_nombre(nombre, 60).is_empty() {
        true => nombre_orden(app, d, nombre, dueno, None)?,
        false => nombre_unico(&nombre_por_defecto(&nombre_dueno(app, &valor!({ "owner": dueno })), &hoy()), &nombres_de(d, dueno)),
    };
    let id = uuid();
    let nuevo = valor!({ "id": id, "owner": dueno, "date": dia, "favorite": false, "items": [], "updated": ahora_ms(), "name": nombre });
    if let Some(l) = d["saved"].as_array_mut() {
        l.push(nuevo);
    }
    if en_uso(d).is_none() {
        d["active"] = valor!(id);
    }
    Ok(guardados(d).len() - 1)
}

fn abrir_para(d: &mut Value, s: Option<&Sesion>, k: usize) {
    if let Some(u) = s.and_then(|s| s.usuario.as_ref()) {
        d["editing"][u.id.as_str()] = d["saved"][k]["id"].clone();
    }
}

/// El orden que cambia una edición: el que esa persona tiene abierto; si no tiene ninguno, uno nuevo.
fn destino(app: &App, d: &mut Value, s: Option<&Sesion>) -> Result<usize, HttpError> {
    let k = match abierto(d, s) {
        Some(k) => k,
        None => crear(app, d, &dueno_de(s)?, &Value::Null, &Value::Null)?,
    };
    abrir_para(d, s, k);
    Ok(k)
}

fn visible(d: &Value, id: &Value, s: Option<&Sesion>) -> Result<usize, HttpError> {
    indice(d, id).filter(|&k| puede(&guardados(d)[k], s)).ok_or_else(|| HttpError::new(404, "Ese orden ya no está."))
}

fn items(d: &Value, k: usize) -> Vec<Value> {
    d["saved"][k]["items"].as_array().cloned().unwrap_or_default()
}

/// Cambia los elementos de un orden y apunta cuándo.
fn actualizar(d: &mut Value, k: usize, f: impl FnOnce(&mut Vec<Value>)) {
    if let Some(o) = d["saved"].get_mut(k) {
        if let Some(l) = o["items"].as_array_mut() {
            f(l);
        }
        o["updated"] = valor!(ahora_ms());
    }
}

fn existe(app: &App, item: &Value) -> bool {
    item["kind"] == "section" || item["kind"].as_str().and_then(|k| app.tipo_de(k)).is_some_and(|t| t.describir(&item["data"]).is_some())
}

/// Un elemento nuevo con lo que dice su tipo. `None` si no existe o si solo va en una capa.
fn describir_item(app: &App, kind: &Value, data: &Value) -> Option<Value> {
    let i = app.tipo_de(kind.as_str()?).filter(|t| !t.solo_capa())?.describir(data)?;
    Some(valor!({ "id": uuid(), "kind": kind, "title": i["title"], "subtitle": i["subtitle"], "steps": i["steps"], "data": i["data"] }))
}

fn seccion(titulo: &Value) -> Value {
    let t = limpiar_nombre(titulo, 60);
    valor!({ "id": uuid(), "kind": "section", "title": if t.is_empty() { "Sección".into() } else { t } })
}

/// `{ kind, ...contenido }`.
fn con_tipo(kind: &Value, contenido: Option<Value>) -> Value {
    let mut v = valor!({ "kind": kind });
    if let (Some(m), Some(Value::Object(c))) = (v.as_object_mut(), contenido) {
        m.extend(c);
    }
    v
}

/// Cambia la pista de un elemento `song` validando con su tipo.
fn cambiar_pista(item: &Value, pista: &Value, def: Option<&Arc<dyn Tipo>>) -> Result<Value, HttpError> {
    if item["kind"] != "song" {
        return Err(HttpError::new(400, "Eso no es un canto."));
    }
    let Some(def) = def else {
        return Err(HttpError::new(404, "Ese himno ya no está."));
    };
    let mut datos = if item["data"].is_object() { item["data"].clone() } else { valor!({}) };
    datos["track"] = pista.clone();
    let info = def.describir(&datos).ok_or_else(|| HttpError::new(404, "Ese himno ya no está."))?;
    let contenido = def.resolver(&info["data"], None).ok_or_else(|| HttpError::new(404, "Ese himno ya no está."))?;
    if verdadero(&contenido["unavailable"]) {
        return Err(HttpError::new(409, texto_js(&contenido["unavailable"])));
    }
    let mut nuevo = item.clone();
    nuevo["subtitle"] = info["subtitle"].clone();
    nuevo["data"] = info["data"].clone();
    Ok(nuevo)
}

impl Orden {
    fn guardar(&self) {
        let _ = self.guardado.cambiar(|_| Ok::<_, HttpError>(()));
    }

    /// Cambia, guarda y publica.
    fn cambiar(&self, app: &App, f: impl FnOnce(&mut Value) -> Result<Value, HttpError>) -> Result<Value, HttpError> {
        let r = self.guardado.cambiar(f)?;
        self.publicar(app);
        Ok(r)
    }

    fn publicar(&self, app: &App) {
        let orden = self.guardado.con(|d| match en_uso(d).map(|k| &guardados(d)[k]) {
            Some(o) => valor!({ "items": o["items"], "name": if verdadero(&o["name"]) { o["name"].clone() } else { Value::Null }, "active": o["id"], "owner": nombre_dueno(app, o) }),
            None => valor!({ "items": [], "name": null, "active": null, "owner": null }),
        });
        app.estado.poner("order", orden);
        app.estado.poner("orders", valor!({ "version": self.version.fetch_add(1, SeqCst) + 1 }));
        proyeccion::publicar_siguiente(app);
    }

    /// Lo que ve cada sesión: sus órdenes (el administrador, todos), sin sus elementos, y los del que tiene abierto.
    fn vista(&self, app: &App, s: Option<&Sesion>) -> Value {
        self.guardado.con(|d| {
            let usuario = s.and_then(|s| s.usuario.as_ref());
            let lista: Vec<Value> = match usuario {
                Some(_) => guardados(d)
                    .iter()
                    .filter(|o| puede(o, s))
                    .map(|o| {
                        let cuantos = o["items"].as_array().map_or(0, |l| l.iter().filter(|i| i["kind"] != "section").count());
                        valor!({ "id": o["id"], "name": o["name"], "owner": o["owner"], "ownerName": nombre_dueno(app, o), "date": o["date"], "favorite": verdadero(&o["favorite"]), "count": cuantos, "updated": o["updated"] })
                    })
                    .collect(),
                None => vec![],
            };
            let abierto = abierto(d, s).map(|k| &guardados(d)[k]);
            // Los avisos de conflicto, para el dueño de ese orden y para el administrador.
            let avisos: Vec<Value> = usuario.map_or(vec![], |u| d["conflicts"].as_array().into_iter().flatten().filter(|c| u.admin || c["owner"] == u.id.as_str()).cloned().collect());
            valor!({
                "list": lista,
                "editing": abierto.map(|o| &o["id"]),
                "items": abierto.map_or(valor!([]), |o| o["items"].clone()),
                "conflicts": avisos,
                "total": guardados(d).len(),
                "limit": d["limit"],
            })
        })
    }

    /// Si el elemento `id` está en el orden en uso.
    pub fn tiene(&self, id: &str) -> bool {
        self.guardado.con(|d| en_uso(d).is_some_and(|k| items(d, k).iter().any(|i| i["id"] == id)))
    }

    /// Salta lo que ya no existe y cuenta los pasos de hoy (un contenido editado después de ponerlo en el orden tiene
    /// otros). El de partida cuenta siempre, exista o no.
    pub fn vecino(&self, app: &App, id: &str, paso: Option<i64>, delta: i64) -> Option<Vecino> {
        let lista = self.guardado.con(|d| en_uso(d).map(|k| items(d, k)))?;
        let hoy: Vec<Value> = lista
            .into_iter()
            .filter_map(|mut i| {
                if i["kind"] == "section" {
                    return Some(i);
                }
                match i["kind"].as_str().and_then(|k| app.tipo_de(k)).and_then(|t| t.describir(&i["data"])) {
                    Some(info) => {
                        if let (Some(m), false) = (i.as_object_mut(), info["steps"].is_null()) {
                            m.insert("steps".into(), info["steps"].clone());
                        }
                        Some(i)
                    }
                    None => (i["id"] == id).then_some(i),
                }
            })
            .collect();
        let (k, paso) = vecino_en(&hoy, id, paso, delta)?;
        let i = &hoy[k];
        Some(Vecino { kind: texto_js(&i["kind"]), data: i["data"].clone(), paso, order_id: texto_js(&i["id"]), titulo: i["title"].clone(), pasos: i["steps"].clone() })
    }

    /// Los órdenes de un usuario que se quita pasan a otro, con otro nombre si chocan.
    pub fn reasignar(&self, app: &App, de: &str, a: &str) {
        let hubo = self.guardado.con(|d| {
            let mut hubo = false;
            for k in 0..guardados(d).len() {
                if guardados(d)[k]["owner"] != de {
                    continue;
                }
                let nombre = nombre_unico(&texto_js(&d["saved"][k]["name"]), &nombres_de(d, a));
                if let Some(o) = d["saved"].get_mut(k) {
                    o["name"] = valor!(nombre);
                    o["owner"] = valor!(a);
                    o["updated"] = valor!(ahora_ms());
                }
                hubo = true;
            }
            if let Some(m) = d["editing"].as_object_mut() {
                m.shift_remove(de);
            }
            hubo
        });
        if hubo {
            self.guardar();
            self.publicar(app);
        }
    }

    /// Quita de todos los órdenes los elementos cuyo tipo ya no los describe (`services.order.prune`). Las secciones quedan.
    pub fn podar(&self, app: &App) {
        let hubo = self.guardado.con(|d| {
            let mut hubo = false;
            if let Some(lista) = d["saved"].as_array_mut() {
                for o in lista.iter_mut() {
                    if let Some(elementos) = o["items"].as_array_mut() {
                        let antes = elementos.len();
                        elementos.retain(|i| queda(i, i["kind"].as_str().and_then(|k| app.tipo_de(k)).map(|t| t.describir(&i["data"]).is_some())));
                        if elementos.len() != antes {
                            hubo = true;
                        }
                    }
                }
            }
            hubo
        });
        if hubo {
            self.guardar();
            self.publicar(app);
        }
    }
}

/// Pone al día en los órdenes guardados lo que cambió de un contenido (`services.order.refresh`): sus pasos y su
/// subtítulo, como una presentación convertida de nuevo con otro número de diapositivas. Dice si cambió alguno.
fn refrescar_en(d: &mut Value, kind: &str, id: &str, describir: impl Fn(&Value) -> Option<Value>) -> bool {
    let mut hubo = false;
    for o in d["saved"].as_array_mut().into_iter().flatten() {
        let mut cambio = false;
        for i in o["items"].as_array_mut().into_iter().flatten() {
            if i["kind"] != kind || i["data"]["id"].as_str() != Some(id) {
                continue;
            }
            let Some(nuevo) = describir(&i["data"]) else { continue };
            if nuevo["steps"] == i["steps"] && nuevo["subtitle"] == i["subtitle"] {
                continue;
            }
            i["steps"] = nuevo["steps"].clone();
            i["subtitle"] = nuevo["subtitle"].clone();
            cambio = true;
        }
        if cambio {
            o["updated"] = valor!(ahora_ms());
            hubo = true;
        }
    }
    hubo
}

/// Lo que cambió de un contenido, en los órdenes que lo usan (`services.order.refresh` de Manna web).
pub fn refrescar(app: &App, kind: &str, id: &str) {
    let Some(o) = app.servicio::<Orden>() else { return };
    let Some(tipo) = app.tipo_de(kind) else { return };
    if o.guardado.con(|d| refrescar_en(d, kind, id, |datos| tipo.describir(datos))) {
        o.guardar();
        o.publicar(app);
    }
}

/// Si un elemento sigue en el orden al podar. `describe`: `None` si Manna rust aún no tiene su tipo, y entonces se
/// queda (sus elementos no se pierden); `Some(false)` si su tipo ya no lo encuentra.
fn queda(item: &Value, describe: Option<bool>) -> bool {
    item["kind"] == "section" || describe != Some(false)
}

/// Quita de los órdenes los elementos cuyo contenido ya no existe (`services.order.prune`).
pub fn podar(app: &App) {
    if let Some(o) = app.servicio::<Orden>() {
        o.podar(app);
    }
}

/// Deja `orden.json` como lo espera Manna web 1.73.2 (versión 2) y decide qué orden queda en uso. Dice si cambió algo
/// que haya que guardar.
fn preparar(d: &mut Value, admin: Option<(String, String)>, ultimo_vivo: u64, reinicio: bool) -> bool {
    let ahora = ahora_ms();
    let legado = !verdadero(&d["draft"]) && !verdadero(&d["version"]);
    if legado {
        // shortcut: el guion de antes (data/guion.json) no se lee; el orden sin nombre de la fase 23, sí. Llega con
        // «Abre los datos de Manna web» (parte 6 de E3) si hace falta.
        let items = d["items"].as_array().cloned().unwrap_or_default();
        let primero = (!items.is_empty()).then(|| valor!({ "id": uuid(), "name": "Orden del culto", "items": items, "updated": ahora }));
        d["active"] = primero.as_ref().map_or(Value::Null, |o| o["id"].clone());
        d["saved"] = valor!(primero.into_iter().collect::<Vec<_>>());
        if let Some(m) = d.as_object_mut() {
            m.shift_remove("items");
        }
    }
    // Solo fichas con forma: un archivo tocado a mano no tumba a Manna.
    let lista: Vec<Value> = guardados(d)
        .iter()
        .filter(|o| o.is_object())
        .cloned()
        .map(|mut o| {
            if !o["items"].is_array() {
                o["items"] = valor!([]);
            }
            o
        })
        .collect();
    d["saved"] = valor!(lista);
    let migrado = d["version"] != 2;
    if migrado {
        // Fase 35: cada orden con su dueño (el administrador, los de antes) y su fecha; el borrador, si tenía algo,
        // pasa a ser uno más.
        let (admin_id, admin_nombre) = admin.unwrap_or_default();
        for o in d["saved"].as_array_mut().into_iter().flatten() {
            if !verdadero(&o["owner"]) {
                o["owner"] = valor!(admin_id);
            }
            if !verdadero(&o["date"]) {
                o["date"] = valor!(dia_de(o["updated"].as_u64().unwrap_or(ahora)));
            }
        }
        if let Some(items) = d["draft"]["items"].as_array().filter(|l| !l.is_empty()).cloned() {
            let nombres: Vec<String> = guardados(d).iter().map(|o| texto_js(&o["name"])).collect();
            let dia = hoy();
            let borrador = valor!({ "id": uuid(), "name": nombre_unico(&nombre_por_defecto(&admin_nombre, &dia), &nombres), "owner": admin_id, "date": dia, "items": items, "updated": ahora });
            if !verdadero(&d["active"]) {
                d["active"] = borrador["id"].clone();
            }
            if let Some(l) = d["saved"].as_array_mut() {
                l.push(borrador);
            }
        }
        if let Some(m) = d.as_object_mut() {
            m.shift_remove("draft");
        }
        d["editing"] = valor!({});
        d["version"] = valor!(2);
    }
    if !d["editing"].is_object() {
        d["editing"] = valor!({});
    }
    if entero_js(&d["limit"]).is_none_or(|l| l < 1) {
        d["limit"] = valor!(LIMITE);
    }
    for k in ["deleted", "conflicts"] {
        if !d[k].is_array() {
            d[k] = valor!([]);
        }
    }
    // Al actualizar desde antes de orden-latido.json, vale el `alive` que traía orden.json ese primer arranque.
    let tenia_vivo = d.get("alive").is_some();
    let ultimo = if ultimo_vivo > 0 { ultimo_vivo } else { d["alive"].as_u64().unwrap_or(0) };
    if let Some(m) = d.as_object_mut() {
        m.shift_remove("alive");
    }
    let antes = d["active"].clone();
    if !legado && !reinicio && ahora.saturating_sub(ultimo) >= CONSERVAR_MS {
        d["active"] = Value::Null;
    }
    if en_uso(d).is_none() {
        d["active"] = Value::Null;
    }
    // Sin nada en uso, si hay un solo orden con la fecha de hoy, ese pasa a la cola.
    if d["active"].is_null() {
        let dia = hoy();
        let de_hoy: Vec<Value> = guardados(d).iter().filter(|o| o["date"] == dia.as_str()).map(|o| o["id"].clone()).collect();
        if let [id] = &de_hoy[..] {
            d["active"] = id.clone();
        }
    }
    legado || migrado || tenia_vivo || d["active"] != antes
}

type Manejo = fn(&Orden, &App, &Ctx, Value) -> Result<Value, HttpError>;

fn accion(app: &App, o: &Arc<Orden>, tipo: &str, permiso: &'static str, f: Manejo) {
    let o = o.clone();
    app.accion(tipo, Some(permiso), move |app, ctx, datos| {
        let o = o.clone();
        async move { f(&o, &app, &ctx, datos) }
    });
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("orden", valor!({ "items": null }));
    let latido = app.almacen("orden-latido", valor!({ "alive": 0 }));
    let admin = app.sesiones.usuarios.primer_admin().map(|u| (u.id, u.nombre));
    let ultimo = latido.con(|v| v["alive"].as_u64().unwrap_or(0));
    let reinicio = std::env::var("MANNA_REINICIO").is_ok_and(|v| v == "1");
    if guardado.con(|d| preparar(d, admin, ultimo, reinicio)) {
        let _ = guardado.cambiar(|_| Ok::<_, HttpError>(()));
    }
    // `alive` se apunta cada minuto y se pone a 0 al apagar: lo que estaba en uso vuelve solo tras un corte.
    let vivo = |latido: &Almacen, ms: u64| {
        let _ = latido.cambiar(|v| {
            v["alive"] = valor!(ms);
            Ok::<_, HttpError>(())
        });
    };
    vivo(&latido, ahora_ms());
    let minuto = latido.clone();
    tokio::spawn(async move {
        let mut tic = tokio::time::interval_at(tokio::time::Instant::now() + Duration::from_secs(60), Duration::from_secs(60));
        loop {
            tic.tick().await;
            vivo(&minuto, ahora_ms());
        }
    });
    app.al_cerrar(move |_| vivo(&latido, 0));

    let o = Arc::new(Orden { guardado, version: AtomicU64::new(0) });
    app.estado.registrar("order", valor!({ "items": [], "name": null, "active": null, "owner": null }));
    let (vista, quien) = (o.clone(), app.clone());
    app.estado.registrar_personal("orders", valor!({ "version": 0 }), move |_, s| vista.vista(&quien, s));
    app.dar_servicio(o.clone());
    o.publicar(app);

    // ---- Lo de dentro de un orden: va al que esa persona tiene abierto ----
    accion(app, &o, "order.add", "order.edit", |o, app, ctx, p| {
        let item = describir_item(app, &p["kind"], &p["data"]).ok_or_else(|| HttpError::new(404, "Ese contenido no existe o ya no está disponible."))?;
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            actualizar(d, k, |l| l.push(item.clone()));
            Ok(item)
        })
    });
    // Varios de una vez (las citas de un documento): bajo una sección nueva (`{ title }`), al final de una que ya existe
    // (`{ id }`) o al final del orden. Se comprueban todos antes de añadir ninguno.
    accion(app, &o, "order.addMany", "order.edit", |o, app, ctx, p| {
        let lista = p["items"].as_array().filter(|l| !l.is_empty() && l.len() <= 500).ok_or_else(|| HttpError::new(400, "No hay nada que añadir."))?;
        let nuevos = lista
            .iter()
            .map(|e| describir_item(app, &e["kind"], &e["data"]).ok_or_else(|| HttpError::new(404, "Alguno de esos contenidos no existe o ya no está disponible.")))
            .collect::<Result<Vec<_>, _>>()?;
        let (cuantos, sec) = (nuevos.len(), &p["section"]);
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            let mut lista = items(d, k);
            if !sec["title"].is_null() {
                lista.push(seccion(&sec["title"]));
                lista.extend(nuevos);
            } else if verdadero(&sec["id"]) {
                let at = lista.iter().position(|i| i["id"] == sec["id"] && i["kind"] == "section").ok_or_else(|| HttpError::new(404, "Esa sección ya no está en el orden."))?;
                let tras = lista.iter().skip(at + 1).position(|i| i["kind"] == "section").map_or(lista.len(), |x| at + 1 + x);
                lista.splice(tras..tras, nuevos);
            } else {
                lista.extend(nuevos);
            }
            actualizar(d, k, |l| *l = lista);
            Ok(valor!({ "added": cuantos }))
        })
    });
    accion(app, &o, "order.addSection", "order.edit", |o, app, ctx, p| {
        let item = seccion(&p["title"]);
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            actualizar(d, k, |l| l.push(item.clone()));
            Ok(item)
        })
    });
    // Un nombre propio («Lectura bíblica»); sin nombre, vuelve al que le da su contenido.
    accion(app, &o, "order.rename", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            let lista = items(d, k);
            let viejo = lista.iter().find(|i| i["id"] == p["id"]).ok_or_else(|| HttpError::new(404, NO_ELEMENTO))?;
            let descrito = viejo["kind"].as_str().and_then(|t| app.tipo_de(t)).and_then(|t| t.describir(&viejo["data"])).map(|i| i["title"].clone());
            let nuevo = renombrar(viejo, &p["title"], descrito);
            actualizar(d, k, |l| l.iter_mut().filter(|i| i["id"] == p["id"]).for_each(|i| *i = nuevo.clone()));
            Ok(nuevo)
        })
    });
    // Cantado o Pista de un canto del orden, antes de que salga: en el culto se decide sobre el orden en uso, sea de quien sea.
    accion(app, &o, "order.setTrack", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = match en_uso(d).filter(|&k| items(d, k).iter().any(|i| i["id"] == p["id"])) {
                Some(k) => k,
                None => destino(app, d, ctx.sesion.as_ref())?,
            };
            let lista = items(d, k);
            let item = lista.iter().find(|i| i["id"] == p["id"]).ok_or_else(|| HttpError::new(404, NO_ELEMENTO))?;
            let nuevo = cambiar_pista(item, &p["track"], app.tipo_de("song").as_ref())?;
            actualizar(d, k, |l| l.iter_mut().filter(|i| i["id"] == p["id"]).for_each(|i| *i = nuevo.clone()));
            Ok(nuevo)
        })
    });
    accion(app, &o, "order.remove", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            actualizar(d, k, |l| l.retain(|i| i["id"] != p["id"]));
            Ok(Value::Null)
        })
    });
    // `toIndex`: el puesto exacto (al arrastrar). `delta`: un puesto arriba o abajo desde donde está ahora, aunque otro
    // operador haya cambiado el orden mientras tanto.
    accion(app, &o, "order.move", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            let delta = &p["delta"];
            if !delta.is_null() && delta.as_f64() != Some(1.0) && delta.as_f64() != Some(-1.0) {
                return Err(HttpError::new(400, "Se sube o se baja de un puesto en un puesto."));
            }
            let hacia = match delta.as_f64() {
                Some(delta) => items(d, k).iter().position(|i| i["id"] == p["id"]).map_or(-1.0, |x| x as f64) + delta,
                None => numero_js(p.get("toIndex")),
            };
            actualizar(d, k, |l| mover(l, &p["id"], hacia));
            Ok(Value::Null)
        })
    });
    accion(app, &o, "order.clear", "order.edit", |o, app, ctx, _| {
        o.cambiar(app, |d| {
            let k = destino(app, d, ctx.sesion.as_ref())?;
            actualizar(d, k, Vec::clear);
            Ok(Value::Null)
        })
    });

    // ---- Los órdenes: de su dueño y del administrador ----
    accion(app, &o, "order.create", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let s = ctx.sesion.as_ref();
            let k = crear(app, d, &dueno_de(s)?, &p["name"], &p["date"])?;
            abrir_para(d, s, k);
            let libres = d["limit"].as_i64().unwrap_or(LIMITE) - guardados(d).len() as i64;
            Ok(valor!({ "id": d["saved"][k]["id"], "name": d["saved"][k]["name"], "left": libres }))
        })
    });
    // Lo abre en el cajón de quien lo pide: lo que añada va ahí.
    accion(app, &o, "order.open", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let s = ctx.sesion.as_ref();
            let k = visible(d, &p["id"], s)?;
            abrir_para(d, s, k);
            Ok(Value::Null)
        })
    });
    // Lo pone en uso: es el que ven todos en la cola del culto. Lo que ya no está en su biblioteca se quita.
    accion(app, &o, "order.use", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let s = ctx.sesion.as_ref();
            let k = visible(d, &p["id"], s)?;
            let lista = items(d, k);
            let quedan: Vec<Value> = lista.iter().filter(|i| existe(app, i)).cloned().collect();
            let quitados = lista.len() - quedan.len();
            d["saved"][k]["items"] = valor!(quedan);
            d["active"] = p["id"].clone();
            abrir_para(d, s, k);
            Ok(valor!({ "removed": quitados }))
        })
    });
    accion(app, &o, "order.renameOrder", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = visible(d, &p["id"], ctx.sesion.as_ref())?;
            let dueno = texto_js(&d["saved"][k]["owner"]);
            let nombre = match p.get("name") {
                None => d["saved"][k]["name"].clone(),
                Some(n) => valor!(nombre_orden(app, d, n, &dueno, Some(k))?),
            };
            let fecha = match p.get("date") {
                None => d["saved"][k]["date"].clone(),
                Some(f) => valor!(dia_limpio(f)?),
            };
            let o = &mut d["saved"][k];
            o["name"] = nombre;
            o["date"] = fecha;
            o["updated"] = valor!(ahora_ms());
            Ok(Value::Null)
        })
    });
    // Favoritos: los órdenes que se repiten, en su pestaña del cajón.
    accion(app, &o, "order.favorite", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            let k = visible(d, &p["id"], ctx.sesion.as_ref())?;
            let o = &mut d["saved"][k];
            o["favorite"] = valor!(p["on"] == true);
            o["updated"] = valor!(ahora_ms());
            Ok(Value::Null)
        })
    });
    // Cierra el aviso de un orden cambiado en los dos lados (el equipo y su nube).
    accion(app, &o, "order.dismissConflict", "order.edit", |o, app, _, p| {
        o.cambiar(app, |d| {
            if let Some(l) = d["conflicts"].as_array_mut() {
                l.retain(|c| c["id"] != p["id"]);
            }
            Ok(Value::Null)
        })
    });
    accion(app, &o, "order.deleteOrder", "order.edit", |o, app, ctx, p| {
        o.cambiar(app, |d| {
            visible(d, &p["id"], ctx.sesion.as_ref())?;
            let ahora = ahora_ms();
            if let Some(l) = d["saved"].as_array_mut() {
                l.retain(|o| o["id"] != p["id"]);
            }
            // Lo borrado se recuerda tres meses, para que la nube no lo vuelva a traer.
            let mut borrados: Vec<Value> = d["deleted"].as_array().cloned().unwrap_or_default();
            borrados.push(valor!({ "id": p["id"], "at": ahora }));
            borrados.retain(|b| b["at"].as_u64().is_some_and(|at| ahora.saturating_sub(at) < BORRADOS_MS));
            borrados.sort_by_key(|b| std::cmp::Reverse(b["at"].as_u64()));
            borrados.truncate(BORRADOS_MAX);
            d["deleted"] = valor!(borrados);
            if d["active"] == p["id"] {
                d["active"] = Value::Null;
            }
            if let Some(m) = d["editing"].as_object_mut() {
                m.retain(|_, abierto| *abierto != p["id"]);
            }
            Ok(Value::Null)
        })
    });
    // Proyecta un elemento del orden en uso: sin `step`, desde su primer paso; con `step: null`, entero.
    accion(app, &o, "order.show", "projection.control", |o, app, ctx, p| {
        let item = o.guardado.con(|d| en_uso(d).and_then(|k| items(d, k).into_iter().find(|i| i["id"] == p["id"]))).ok_or_else(|| HttpError::new(404, NO_ELEMENTO))?;
        if item["kind"] == "section" {
            return Err(HttpError::new(400, "Una sección no se proyecta."));
        }
        let paso = p.get("step").map_or(Some(0), entero_js);
        proyeccion::mostrar(app, Fuente { kind: texto_js(&item["kind"]), data: item["data"].clone(), step: paso, order_id: Some(texto_js(&item["id"])), por: actor(ctx) })
    });

    Router::new().route("/api/order/{id}/steps", get(pasos))
}

/// Los pasos de un elemento (del orden en uso o del que tiene abierto quien pide), ya resueltos, para sus miniaturas.
async fn pasos(State(app): State<App>, ctx: Ctx, Path(id): Path<String>) -> Result<Response, HttpError> {
    let o = app.servicio::<Orden>().ok_or_else(|| HttpError::interno("sin orden"))?;
    let item = o.guardado.con(|d| [en_uso(d), abierto(d, ctx.sesion.as_ref())].into_iter().flatten().flat_map(|k| items(d, k)).find(|i| i["id"] == id.as_str()));
    let item = item.ok_or_else(|| HttpError::new(404, NO_ELEMENTO))?;
    let def = item["kind"].as_str().and_then(|k| app.tipo_de(k));
    // Los pasos de hoy: un contenido editado después de ponerlo en el orden puede tener otros.
    let cuantos = def.as_ref().and_then(|t| t.describir(&item["data"])).map(|i| i["steps"].clone()).filter(|s| !s.is_null()).unwrap_or_else(|| item["steps"].clone());
    let tope = cuantos.as_f64().unwrap_or(0.0).min(PASOS_MAX);
    let resuelto = |paso| def.as_ref().and_then(|t| t.resolver(&item["data"], paso));
    let lista: Vec<Value> = (0..).take_while(|k| (*k as f64) < tope).filter_map(|k| resuelto(Some(k)).map(|c| con_tipo(&item["kind"], Some(c)))).collect();
    let entero = item["steps"].as_f64().is_some_and(|s| s > 1.0).then(|| con_tipo(&item["kind"], resuelto(None)));
    Ok(json(valor!({ "steps": lista, "whole": entero })))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn al_reconvertir_se_ponen_al_dia_los_pasos_en_los_ordenes() {
        let mut d = valor!({ "saved": [
            { "id": "a", "updated": 1, "items": [
                { "id": "1", "kind": "slides", "data": { "id": "p1" }, "steps": 3, "subtitle": "PowerPoint" },
                { "id": "2", "kind": "slides", "data": { "id": "p2" }, "steps": 5, "subtitle": "PowerPoint" },
                { "id": "3", "kind": "section", "title": "Inicio" },
            ] },
            { "id": "b", "updated": 1, "items": [{ "id": "4", "kind": "verses", "data": { "id": "p1" }, "steps": 1 }] },
        ] });
        let describir = |datos: &Value| (datos["id"] == "p1").then(|| valor!({ "steps": 4, "subtitle": "PowerPoint" }));
        assert!(refrescar_en(&mut d, "slides", "p1", describir));
        assert_eq!(d["saved"][0]["items"][0]["steps"], 4);
        assert_eq!(d["saved"][0]["items"][1]["steps"], 5, "otra presentación no cambia");
        assert_eq!(d["saved"][1]["items"][0]["steps"], 1, "otro tipo con el mismo id no cambia");
        assert_ne!(d["saved"][0]["updated"], 1);
        assert_eq!(d["saved"][1]["updated"], 1);
        // Sin cambios, no se marca ni se guarda.
        assert!(!refrescar_en(&mut d, "slides", "p1", describir));
    }

    #[test]
    fn podar_no_pierde_los_tipos_que_faltan() {
        assert!(queda(&valor!({ "kind": "section" }), Some(false)));
        assert!(queda(&valor!({ "kind": "video" }), None));
        assert!(queda(&valor!({ "kind": "image" }), Some(true)));
        assert!(!queda(&valor!({ "kind": "image" }), Some(false)));
    }

    #[test]
    fn logica_del_orden() {
        let lista = valor!([
            { "id": "a", "kind": "verses", "steps": 2 },
            { "id": "s", "kind": "section", "title": "Mensaje" },
            { "id": "b", "kind": "text", "steps": 3 },
        ]);
        let l = lista.as_array().unwrap();
        assert_eq!(vecino_en(l, "a", Some(0), 1), Some((0, 1)));
        assert_eq!(vecino_en(l, "a", Some(1), 1), Some((2, 0)));
        assert_eq!(vecino_en(l, "b", Some(0), -1), Some((0, 1)));
        assert_eq!(vecino_en(l, "b", None, 1), None);
        let mut m = l.clone();
        mover(&mut m, &valor!("a"), 99.0);
        assert_eq!(m[2]["id"], "a");
        mover(&mut m, &valor!("a"), f64::NAN);
        assert_eq!(m[2]["id"], "a");
        assert!(numero_js(None).is_nan());
        assert_eq!(numero_js(Some(&valor!(null))), 0.0);
        assert!(dia_valido("2026-12-06") && !dia_valido("2026-02-30") && !dia_valido("0999-01-01") && !dia_valido("2026-1-01"));
        assert_eq!(nombre_por_defecto("Ana", "2026-10-25"), "Orden Ana 25 de oct.");
        assert_eq!(nombre_unico("Culto", &["culto".into(), "Culto (2)".into()]), "Culto (3)");
        let r = renombrar(&valor!({ "id": "a", "title": "Salmos 23", "kind": "verses" }), &valor!("  Lectura  "), Some(valor!("Salmos 23")));
        assert_eq!(r, valor!({ "id": "a", "title": "Lectura", "kind": "verses", "original": "Salmos 23" }));
        assert_eq!(renombrar(&r, &valor!(""), None), valor!({ "id": "a", "title": "Salmos 23", "kind": "verses" }));
    }

    #[test]
    fn al_arrancar_queda_en_uso_solo_tras_un_corte() {
        let orden = |activo: &str| valor!({ "version": 2, "saved": [{ "id": "x", "date": "2000-01-01", "items": [] }], "active": activo });
        let mut d = orden("x");
        preparar(&mut d, None, ahora_ms(), false);
        assert_eq!(d["active"], "x");
        let mut d = orden("x");
        preparar(&mut d, None, ahora_ms() - CONSERVAR_MS, false);
        assert!(d["active"].is_null());
        let mut d = valor!({ "items": null });
        assert!(preparar(&mut d, Some(("ad".into(), "Administrador".into())), 0, false));
        assert_eq!((d["version"].clone(), d["saved"].clone(), d["limit"].clone()), (valor!(2), valor!([]), valor!(LIMITE)));
    }

    #[test]
    fn cambiar_pista_rechaza_elementos_que_no_son_canto() {
        let seccion = valor!({ "id": "s1", "kind": "section", "title": "Alabanza" });
        let err = cambiar_pista(&seccion, &valor!("vocal"), None).unwrap_err();
        assert_eq!(err.0.as_u16(), 400);
        assert_eq!(err.1, "Eso no es un canto.");
    }
}
