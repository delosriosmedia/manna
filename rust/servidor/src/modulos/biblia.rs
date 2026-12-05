//! La Biblia por HTTP (`server/modules/bible/`): versiones, libros, capítulos, búsqueda, citas de un texto y los tipos
//! `verses` (un pasaje en una versión) y `compare` (el mismo en dos a la vez). Lo de las biblias es de `manna_biblia`.
use crate::{
    http::{json, leer, Ctx, HttpError},
    modulos::{imagenes::info_imagen, proyeccion, tipos::Tipo},
    recortar,
    tiempo_real::parametro,
    App,
};
use axum::{
    extract::{Path, Request, State},
    http::{StatusCode, Uri},
    response::Response,
    routing::{get, post},
    Router,
};
use manna_biblia::{Alcance, Biblioteca, OpcionesBusqueda, Pasaje, Referencia};
use serde::Serialize;
use serde_json::{json as valor, Value};
use std::{fs, path::Path as Ruta, sync::Arc, time::Duration};

const NO_ESTA: &str = "No se encontró esa versión o pasaje.";
const DISPOSICIONES: [&str; 2] = ["columns", "rows"];

pub fn registrar(app: &App) -> Router<App> {
    let b = Arc::new(Biblioteca::nueva(app.contenido.borrow().biblias.clone()));
    app.estado.registrar("bible", valor!({ "versions": b.escanear() }));
    app.tipo("verses", Arc::new(Pasajes(b.clone())));
    app.tipo("compare", Arc::new(Comparador(b.clone())));
    app.dar_servicio(b.clone());
    app.accion("bible.rescan", Some("bible.manage"), |app, _, _| async move {
        if let Some(b) = app.servicio::<Biblioteca>() {
            reescanear(&app, &b);
        }
        Ok(Value::Null)
    });
    tokio::spawn(vigilar(app.clone(), b));
    Router::new()
        .route("/api/bible/{id}/books", get(libros))
        .route("/api/bible/{id}/chapter/{book}/{chapter}", get(capitulo))
        .route("/api/bible/{id}/search", get(buscar))
        .route("/api/bible/citas", post(citas))
        .route("/api/bible/ocr", post(ocr))
}

fn reescanear(app: &App, b: &Arc<Biblioteca>) {
    app.estado.poner("bible", valor!({ "versions": b.escanear() }));
    preparar_busqueda(b);
}

/// El índice de búsqueda se prepara de fondo, para que la primera búsqueda no espere.
fn preparar_busqueda(b: &Arc<Biblioteca>) {
    let b = b.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(800)).await;
        if let Some(id) = b.version_busqueda(None) {
            let _ = tokio::task::spawn_blocking(move || b.indexar(&id)).await;
        }
    });
}

/// Si se copia o se borra una biblia en la carpeta, la lista se pone al día sola; si cambia la carpeta de contenido,
/// se leen las de la nueva.
async fn vigilar(app: App, b: Arc<Biblioteca>) {
    let mut contenido = app.contenido.subscribe();
    let mut antes = firma(&app.contenido.borrow().biblias);
    preparar_busqueda(&b);
    let mut tic = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            cambio = contenido.changed() => {
                if cambio.is_err() {
                    return;
                }
                let dir = contenido.borrow_and_update().biblias.clone();
                b.cambiar_carpeta(&dir);
                reescanear(&app, &b);
                proyeccion::refrescar(&app);
                antes = firma(&dir);
            }
            _ = tic.tick() => {
                let ahora = firma(&app.contenido.borrow().biblias);
                if ahora != antes {
                    antes = ahora;
                    reescanear(&app, &b);
                }
            }
        }
    }
}

/// Qué hay en la carpeta: nombre, tamaño y fecha de cada archivo.
fn firma(dir: &Ruta) -> Vec<(String, u64, Option<std::time::SystemTime>)> {
    let mut lista: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok()))
        })
        .collect();
    lista.sort();
    lista
}

fn hallado(v: Option<impl Serialize>) -> Result<Response, HttpError> {
    v.and_then(|v| serde_json::to_value(v).ok()).map(json).ok_or_else(|| HttpError::new(404, NO_ESTA))
}

/// Leer una biblia la primera vez tarda: se hace fuera de los hilos que atienden.
async fn aparte<T: Send + 'static>(app: &App, f: impl FnOnce(&Biblioteca) -> T + Send + 'static) -> Result<T, HttpError> {
    let b = app.servicio::<Biblioteca>().ok_or_else(|| HttpError::interno("sin biblioteca"))?;
    tokio::task::spawn_blocking(move || f(&b)).await.map_err(HttpError::interno)
}

async fn libros(State(app): State<App>, Path(id): Path<String>) -> Result<Response, HttpError> {
    hallado(aparte(&app, move |b| b.libros(&id)).await?.map(|l| valor!({ "books": l })))
}

async fn capitulo(State(app): State<App>, Path((id, libro, cap)): Path<(String, String, String)>) -> Result<Response, HttpError> {
    let (Some(libro), Some(cap)) = (posicion(&valor!(libro)), posicion(&valor!(cap))) else { return hallado(None::<()>) };
    hallado(aparte(&app, move |b| b.capitulo(&id, libro, cap)).await?)
}

/// `q`: una cita o un texto. `limit`: cuántos resultados por nivel. `en`: `ot` o `nt` para un solo Testamento.
async fn buscar(State(app): State<App>, Path(id): Path<String>, uri: Uri) -> Result<Response, HttpError> {
    let q = |nombre| parametro(uri.query(), nombre).unwrap_or_default();
    let limite = numero(&valor!(q("limit"))).filter(|l| *l != 0.0).unwrap_or(40.0).clamp(1.0, 400.0) as usize;
    let opciones = OpcionesBusqueda { limite, alcance: Alcance::desde_texto(&q("en")) };
    let texto = recortar(&q("q"), 200);
    hallado(aparte(&app, move |b| b.buscar(&id, &texto, opciones)).await?)
}

/// Las citas de un texto o documento (hasta 1 MB, unas 300 páginas), para revisarlas antes de ir al orden.
async fn citas(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("order.edit"))?;
    let cuerpo = leer(req, 1 << 20).await.map_err(|e| match e.0 {
        StatusCode::PAYLOAD_TOO_LARGE => HttpError::new(413, "El documento es demasiado largo para buscar sus citas de una vez (hasta unas 300 páginas): búscalas por partes."),
        _ => e,
    })?;
    let texto = String::from_utf8_lossy(&cuerpo).into_owned();
    if texto.trim().is_empty() {
        return Err(HttpError::new(400, "No hay texto en el que buscar citas."));
    }
    hallado(Some(aparte(&app, move |b| b.revisar_citas(&texto)).await?))
}

/// Una página de un PDF hecho de imágenes, para leer su texto en el equipo principal.
async fn ocr(ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("order.edit"))?;
    let cuerpo = leer(req, 12 * 1024 * 1024).await?;
    if !info_imagen(&cuerpo).is_some_and(|(tipo, ..)| tipo == "jpeg" || tipo == "png") {
        return Err(HttpError::new(400, "Eso no es la imagen de una página."));
    }
    // shortcut: leer el texto (Vision en Mac, Windows.Media.Ocr en Windows) queda para otro encargo de E3; hasta
    // entonces contesta como un equipo que no sabe hacerlo.
    Err(HttpError::new(501, "Este equipo aún no puede leer el texto de las imágenes."))
}

/// `Number()` de Manna web para lo que llega de la red: un número o un texto con un número.
fn numero(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse().ok(),
        _ => None,
    }
    .filter(|f: &f64| f.is_finite())
}

fn posicion(v: &Value) -> Option<u32> {
    numero(v).filter(|f| f.fract() == 0.0 && *f >= 0.0 && *f <= f64::from(u32::MAX)).map(|f| f as u32)
}

/// La posición de un pasaje (`ref`) tal como llega; sin versículo (o 0), desde el primero del capítulo.
fn referencia(r: &Value) -> Option<Referencia> {
    let verso = |v: &Value| if numero(v).is_none_or(|f| f == 0.0) { Some(0) } else { posicion(v) };
    Some(Referencia { libro: posicion(&r["book"])?, capitulo: posicion(&r["chapter"])?, versiculo_inicio: verso(&r["verseStart"])?, versiculo_fin: verso(&r["verseEnd"])? })
}

fn solo(r: Referencia, n: u32) -> Referencia {
    Referencia { versiculo_inicio: n, versiculo_fin: n, ..r }
}

fn ids(versos: &Value) -> Option<Vec<Value>> {
    Some(versos.as_array().map(|l| l.iter().map(|v| v["n"].clone()).collect()).unwrap_or_default())
}

/// El pasaje en una versión. `data`: `{ versionId, ref }`; cada versículo es un paso.
struct Pasajes(Arc<Biblioteca>);

impl Pasajes {
    fn pasaje(&self, datos: &Value, paso: Option<i64>) -> Option<Pasaje> {
        let p = self.0.pasaje(datos["versionId"].as_str()?, referencia(&datos["ref"])?)?;
        let Some(paso) = paso else { return Some(p) };
        let n = p.versiculos.get(usize::try_from(paso).ok()?)?.n;
        self.0.pasaje(&p.id_version, solo(p.referencia, n))
    }
}

impl Tipo for Pasajes {
    fn etiqueta(&self) -> &'static str {
        "Biblia"
    }
    // En una capa, con fondo: tapa un momento lo que está al aire sin cambiarlo.
    fn capa(&self) -> bool {
        true
    }
    fn describir(&self, datos: &Value) -> Option<Value> {
        let p = self.pasaje(datos, None)?;
        let version = self.0.version(&p.id_version)?.nombre;
        Some(valor!({ "title": p.cita, "subtitle": version, "steps": p.versiculos.len(), "data": { "versionId": p.id_version, "ref": p.referencia } }))
    }
    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value> {
        serde_json::to_value(self.pasaje(datos, paso)?).ok()
    }
    fn ids_pasos(&self, contenido: &Value) -> Option<Vec<Value>> {
        ids(&contenido["verses"])
    }
    // Fuera del orden del culto, «Siguiente» sigue leyendo, aunque cambie de capítulo.
    fn vecino(&self, datos: &Value, paso: Option<i64>, d: i64) -> Option<(Value, Option<i64>)> {
        let p = self.pasaje(datos, paso)?;
        let r = self.0.paso(&p.id_version, p.referencia, d as i32)?;
        Some((valor!({ "versionId": p.id_version, "ref": r }), None))
    }
}

/// El mismo pasaje en dos versiones. `data`: `{ versions: [primera, segunda], ref, layout }`. Los pasos los marca la
/// primera; si a la segunda le falta un versículo, su lado va vacío. La disposición es un mando en vivo.
struct Comparador(Arc<Biblioteca>);

impl Comparador {
    fn sigla(&self, id: &str) -> String {
        self.0.version(id).map(|v| if v.sigla.is_empty() { v.nombre } else { v.sigla }).unwrap_or_default()
    }

    fn armar(&self, datos: &Value, r: Option<Referencia>) -> Option<Value> {
        let lista = datos["versions"].as_array()?;
        let (a, b) = (lista.first()?.as_str()?, lista.get(1)?.as_str()?);
        if a == b || self.0.version(a).is_none() || self.0.version(b).is_none() {
            return None;
        }
        let principal = self.0.pasaje(a, r?)?;
        let r = principal.referencia;
        // `pasaje` ajusta el rango a lo que exista: aquí solo valen los versículos pedidos.
        let otros: Vec<_> = self.0.pasaje(b, r).map(|o| o.versiculos).unwrap_or_default().into_iter().filter(|v| v.n >= r.versiculo_inicio && v.n <= r.versiculo_fin).collect();
        let disposicion = if datos["layout"].as_str().is_some_and(|l| DISPOSICIONES.contains(&l)) { datos["layout"].clone() } else { valor!("columns") };
        Some(valor!({
            "reference": principal.cita,
            "ref": r,
            "layout": disposicion,
            "sides": [
                { "versionId": a, "version": self.sigla(a), "verses": principal.versiculos },
                { "versionId": b, "version": self.sigla(b), "verses": otros },
            ],
        }))
    }
}

impl Tipo for Comparador {
    fn etiqueta(&self) -> &'static str {
        "Comparador"
    }
    fn describir(&self, datos: &Value) -> Option<Value> {
        let c = self.armar(datos, referencia(&datos["ref"]))?;
        let lados = c["sides"].as_array()?;
        let subtitulo = lados.iter().map(|l| l["version"].as_str().unwrap_or_default()).collect::<Vec<_>>().join(" · ");
        let versiones: Vec<_> = lados.iter().map(|l| l["versionId"].clone()).collect();
        Some(valor!({ "title": c["reference"], "subtitle": subtitulo, "steps": c["sides"][0]["verses"].as_array()?.len(), "data": { "versions": versiones, "ref": c["ref"], "layout": c["layout"] } }))
    }
    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value> {
        let c = self.armar(datos, referencia(&datos["ref"]))?;
        let Some(paso) = paso else { return Some(c) };
        let n = posicion(&c["sides"][0]["verses"].get(usize::try_from(paso).ok()?)?["n"])?;
        self.armar(datos, Some(solo(referencia(&c["ref"])?, n)))
    }
    fn ids_pasos(&self, contenido: &Value) -> Option<Vec<Value>> {
        ids(&contenido["sides"][0]["verses"])
    }
    // Fuera del orden del culto, «Siguiente» sigue leyendo en las dos versiones.
    fn vecino(&self, datos: &Value, paso: Option<i64>, d: i64) -> Option<(Value, Option<i64>)> {
        let c = self.resolver(datos, paso)?;
        let r = self.0.paso(c["sides"][0]["versionId"].as_str()?, referencia(&c["ref"])?, d as i32)?;
        let mut siguiente = datos.clone();
        siguiente["ref"] = valor!(r);
        Some((siguiente, None))
    }
    fn en_vivo(&self, contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        let guardada = previo.map(|(e, _)| &e["layout"]).filter(|l| l.as_str().is_some_and(|l| DISPOSICIONES.contains(&l)));
        Some(valor!({ "layout": guardada.unwrap_or(&contenido["layout"]) }))
    }
    fn mandar(&self, estado: &Value, parche: &Value, _: &Value, _: u64) -> Result<Value, HttpError> {
        match parche.get("layout") {
            Some(l) if !l.as_str().is_some_and(|l| DISPOSICIONES.contains(&l)) => Err(HttpError::new(400, "Esa disposición no existe.")),
            Some(l) => Ok(valor!({ "layout": l })),
            None => Ok(valor!({ "layout": estado["layout"] })),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_referencia_como_number_de_javascript() {
        let r = referencia(&valor!({ "book": "43", "chapter": 3, "verseStart": null, "verseEnd": 0 })).unwrap();
        assert_eq!((r.libro, r.capitulo, r.versiculo_inicio, r.versiculo_fin), (43, 3, 0, 0));
        assert!(referencia(&valor!({ "book": 43.5, "chapter": 3 })).is_none());
        assert!(referencia(&valor!({ "book": 43, "chapter": 3, "verseStart": -2 })).is_none());
        assert!(referencia(&valor!("Juan 3:16")).is_none());
    }
}
