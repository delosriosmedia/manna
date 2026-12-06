//! Módulo Presentaciones (`server/modules/slides/`): PDF por páginas desde el navegador,
//! PowerPoint convertido con DeckCraft en segundo plano, letras, DeckCraft con animaciones,
//! espacio `slides`, tipo `slides` y órdenes de gestión, y el traductor de Keynote a PowerPoint (`keynote/`).

pub mod deckcraft;
pub mod keynote;
pub mod letras;
pub mod pptx;
pub mod rutas;

use crate::{
    activa, ahora_ms,
    almacen::Almacen,
    azar_hex, bloquear, entero_js,
    http::{json, Ctx, Cuerpo, HttpError},
    modulos::{
        orden, proyeccion,
        tipos::{aplicar_vista, vista_inicial, Paso, Tipo},
    },
    texto_js,
    tiempo_real::parametro,
    usuarios::limpiar_nombre,
    verdadero, App,
};
use axum::{
    extract::{FromRequest, Path as RutaParam, Request, State},
    http::{header, HeaderMap, Method},
    response::Response,
    routing::{get, post},
    Router,
};
use deckcraft::{leer_info_imagen, olvidar_tareas, Exportador, PaginaConvertida, TareaExportar};
use pptx::{es_presentacion, tiene_movimiento, EXTENSIONES_PRESENTACION};
use rutas::{
    borrar_archivo_en_datos, borrar_carpeta_en_datos, carpeta_presentacion, id_valido,
    mover_archivo, nombre_archivo_seguro, ruta_original, ruta_pagina_subida,
};
use serde_json::{json as valor, Value};
use std::{
    cmp::Reverse,
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    sync::{broadcast, watch},
};
use tokio_stream::StreamExt;

const CARPETA: &str = "diapositivas";
const MAX_PAGINAS: u32 = 500;
const LIMITE_PAGINA: u64 = 15 * 1024 * 1024;
const LIMITE_MINIATURA: u64 = 500 * 1024;
const LIMITE_ARCHIVO: u64 = 2 * 1024 * 1024 * 1024;
const ESPERA_REVISION_INICIO: Duration = Duration::from_secs(5);
const VIVO_MS: u64 = 25_000;
const NO_EXISTE: &str = "Esa presentación ya no está en la biblioteca.";
const CONVERSION_CORTADA: &str = "La conversión se interrumpió. Elimínala y vuelve a subir la presentación.";
const KEYNOTE_ILEGIBLE: &str = "Manna no pudo leer esa presentación de Keynote. Si tiene contraseña, quítasela; si es muy antigua, ábrela en Keynote y guárdala de nuevo. También puedes exportarla a PDF (en Keynote, Archivo → Exportar a → PDF) y subir el PDF.";
const EXT_NO_ADMITIDA: &str = "Manna admite presentaciones de PowerPoint (.pptx, .ppt, .ppsx), de Keynote (.key) y PDF.";
const SIN_DECKCRAFT: &str = "Este equipo no tiene con qué convertir la presentación: instala DeckCraft desde la revisión del equipo, o guárdala como PDF (en PowerPoint, Archivo → Exportar) y sube el PDF.";
const SIN_DECKCRAFT_RECONVERTIR: &str = "Este equipo no tiene con qué convertirla: instala DeckCraft desde la revisión del equipo.";
const SIN_ORIGINAL_RECONVERTIR: &str = "Esta presentación no se puede convertir de nuevo: no se guardó su PowerPoint.";
const SIN_ORIGINAL_LIVE: &str = "De esta presentación no se guardó el PowerPoint original (se subió como PDF o antes de la versión 1.14). Súbela de nuevo como PowerPoint.";
const SIN_MOTOR_LIVE: &str = "Para pasarla con animaciones hace falta «DeckCraft con animaciones» (Ajustes → Revisar el equipo).";
const SOLO_EQUIPO: &str = "Esto solo lo pide la ventana del proyector del equipo principal.";
const SIN_DECKCRAFT_VIVO: &str = "Esa presentación no se pasa con DeckCraft.";
const SIN_FALTANTES: &str = "A esta presentación no le falta ninguna letra en este equipo.";
const NO_ES_LETRA: &str = "Ese archivo no es una letra: elige uno .ttf u .otf.";
const LETRAS_EN_NUBE: &str = "Las letras se instalan en el equipo de la iglesia, no en la nube.";

#[derive(Clone, Debug, Default, PartialEq)]
struct Mostrado {
    id: Option<String>,
    pagina: Option<u32>,
    paso: f64,
    en: u64,
    terminada: bool,
}

impl Mostrado {
    // Sin noticias de la ventana del proyector en 25 s, la presentación vuelve a ir como imágenes.
    fn mostrando(&self, id: &str, ahora: u64) -> bool {
        self.id.as_deref() == Some(id) && !self.terminada && ahora.saturating_sub(self.en) < VIVO_MS
    }
}

pub struct Presentaciones {
    guardado: Arc<Almacen>,
    exportador: Exportador,
    probadas: Mutex<HashSet<String>>,
    mostrado: Mutex<Mostrado>,
    cerrado: watch::Sender<bool>,
}

fn lista_mut(d: &mut Value) -> &mut Vec<Value> {
    let l = &mut d["decks"];
    if !l.is_array() {
        *l = valor!([]);
    }
    match l {
        Value::Array(l) => l,
        _ => unreachable!("se acaba de poner una lista"),
    }
}

fn marca_ms(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
        .unwrap_or(0)
}

fn marca_u32(v: &Value) -> u32 {
    v.as_u64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64))
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

fn ext_para_imagen(tipo: &str) -> Option<&'static str> {
    match tipo {
        "jpeg" => Some("jpg"),
        "png" => Some("png"),
        _ => None,
    }
}

fn etiqueta_fuente(fuente: Option<&str>) -> &'static str {
    match fuente {
        Some("pdf") => "PDF",
        Some("powerpoint") => "PowerPoint",
        Some("keynote") => "Keynote",
        _ => "Presentación",
    }
}

fn sufijo_version(deck: &Value) -> String {
    if verdadero(&deck["redone"]) {
        format!("?v={}", texto_js(&deck["redone"]))
    } else {
        String::new()
    }
}

fn url_pagina(deck: &Value, n: u32) -> String {
    let id = texto_js(&deck["id"]);
    let ext = deck["ext"].as_str().filter(|s| !s.is_empty()).unwrap_or("jpg");
    format!("/media/{CARPETA}/{id}/{n}.{ext}{}", sufijo_version(deck))
}

fn url_miniatura(deck: &Value, n: u32) -> String {
    if verdadero(&deck["thumbs"]) {
        let id = texto_js(&deck["id"]);
        let ext = deck["thumbExt"].as_str().filter(|s| !s.is_empty()).unwrap_or("jpg");
        format!("/media/{CARPETA}/{id}/m{n}.{ext}{}", sufijo_version(deck))
    } else {
        url_pagina(deck, n)
    }
}

/// Con animaciones: lo elegido en su menú o, si nadie eligió, si algo se mueve en ella.
fn en_vivo_de(deck: &Value) -> bool {
    verdadero(&deck["original"])
        && if verdadero(&deck["liveChosen"]) {
            verdadero(&deck["live"])
        } else {
            verdadero(&deck["motion"])
        }
}

fn puede_en_vivo(app: &App, deck: &Value) -> bool {
    verdadero(&deck["original"]) && app.programas.tiene("deckcraft-web")
}

fn en_deckcraft(app: &App, deck: &Value) -> bool {
    en_vivo_de(deck) && app.programas.tiene("deckcraft-web")
}

/// Forma pública de una presentación en el espacio `slides` y respuestas HTTP.
fn vista(app: &App, deck: &Value) -> Value {
    let id = texto_js(&deck["id"]);
    let ext = deck["ext"].as_str().filter(|s| !s.is_empty()).unwrap_or("jpg");
    let thumb_ext = deck["thumbExt"].as_str().filter(|s| !s.is_empty()).unwrap_or("jpg");
    let ancho = if verdadero(&deck["width"]) { deck["width"].clone() } else { valor!(0) };
    let alto = if verdadero(&deck["height"]) { deck["height"].clone() } else { valor!(0) };
    let error = if verdadero(&deck["error"]) { deck["error"].clone() } else { Value::Null };
    let mut out = valor!({
        "id": deck["id"],
        "name": deck["name"],
        "source": deck["source"],
        "pages": deck["pages"],
        "width": ancho,
        "height": alto,
        "added": deck["added"],
        "status": deck["status"],
        "error": error,
        "base": format!("/media/{CARPETA}/{id}/"),
        "ext": ext,
        "thumbs": verdadero(&deck["thumbs"]),
        "thumbExt": thumb_ext,
    });
    if verdadero(&deck["atChurch"]) {
        out["atChurch"] = valor!(true);
    }
    if verdadero(&deck["cover"]) {
        out["cover"] = valor!(true);
    }
    for campo in ["missingFonts", "replacedFonts", "soft"] {
        if deck[campo].as_array().is_some_and(|l| !l.is_empty()) {
            out[campo] = deck[campo].clone();
        }
    }
    if verdadero(&deck["redone"]) {
        out["redone"] = deck["redone"].clone();
    }
    out["live"] = valor!(en_vivo_de(deck));
    out["liveable"] = valor!(puede_en_vivo(app, deck));
    out
}

/// Valida `pages` de `POST /api/slides?pages=`: entero entre 1 y 500.
pub fn parsear_paginas(texto: Option<&str>) -> Result<u32, HttpError> {
    let n = texto
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i64>().ok());
    match n {
        Some(v) if v >= 1 && v <= i64::from(MAX_PAGINAS) => Ok(v as u32),
        Some(v) if v > i64::from(MAX_PAGINAS) => Err(HttpError::new(
            413,
            format!("Esa presentación tiene {v} páginas; Manna admite hasta {MAX_PAGINAS}."),
        )),
        _ => Err(HttpError::new(400, "Ese PDF no tiene páginas.")),
    }
}

/// Valida el parámetro `{n}` de `POST /api/slides/{id}/pages/{n}`.
pub fn parsear_numero_pagina(texto: &str, total: u32) -> Option<u32> {
    if texto.is_empty() || !texto.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = texto.parse::<u32>().ok()?;
    (1..=total).contains(&n).then_some(n)
}

/// Valida `page` de `POST /api/slides/deckcraft`: entera entre 1 y `paginas`; si no, `None`.
pub fn pagina_deckcraft(v: &Value, paginas: u32) -> Option<u32> {
    let n = entero_js(v)?;
    u32::try_from(n).ok().filter(|&p| (1..=paginas).contains(&p))
}

fn paso_deckcraft(v: &Value) -> f64 {
    let n = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().unwrap_or(0.0),
        Value::Bool(true) => 1.0,
        _ => 0.0,
    };
    if n.is_finite() { n } else { 0.0 }
}

fn tecla_deckcraft(mostrado: &Mostrado, item: &Value, delta: i64, ahora: u64) -> Option<&'static str> {
    if !verdadero(&item["deckcraft"]) {
        return None;
    }
    let id = item["source"]["data"]["id"].as_str()?;
    if !mostrado.mostrando(id, ahora) {
        return None;
    }
    // «Anterior» en el principio de la primera sigue con lo de antes en el orden.
    if delta < 0 && mostrado.pagina == Some(1) && mostrado.paso == 0.0 {
        return None;
    }
    Some(if delta > 0 { "ArrowRight" } else { "ArrowLeft" })
}

fn dir_diapositivas(app: &App) -> PathBuf {
    app.datos.join("media").join(CARPETA)
}

fn dir_originales(app: &App) -> PathBuf {
    app.datos.join("presentaciones")
}

impl Presentaciones {
    /// Las categorías de Medios aceptan presentaciones: así saben si una existe (`services.slides.has`).
    pub fn tiene(&self, id: &str) -> bool {
        self.guardado.con(|d| {
            d["decks"]
                .as_array()
                .is_some_and(|l| l.iter().any(|x| x["id"].as_str() == Some(id) && x["status"] != "receiving"))
        })
    }

    /// Todos los identificadores publicados, para que `media.order` no anide dos candados de almacén.
    pub fn ids(&self) -> HashSet<String> {
        self.guardado.con(|d| {
            d["decks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["status"] != "receiving")
                .filter_map(|x| x["id"].as_str().map(String::from))
                .collect()
        })
    }

    fn buscar(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| {
            d["decks"]
                .as_array()?
                .iter()
                .find(|x| x["id"].as_str() == Some(id))
                .cloned()
        })
    }

    fn lista_ready(&self, id: &str) -> Option<Value> {
        self.buscar(id).filter(|d| d["status"] == "ready")
    }

    fn publicar(&self, app: &App) {
        let mut fichas: Vec<Value> = self.guardado.con(|d| {
            d["decks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["status"] != "receiving")
                .cloned()
                .collect()
        });
        fichas.sort_by_key(|d| Reverse(marca_ms(&d["added"])));
        let vistas: Vec<Value> = fichas.iter().map(|d| vista(app, d)).collect();
        app.estado.poner("slides", valor!({ "decks": vistas }));
    }

    fn faltantes_de(&self, id: &str) -> Vec<String> {
        self.buscar(id)
            .and_then(|d| {
                d["missingFonts"]
                    .as_array()
                    .map(|l| l.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            })
            .unwrap_or_default()
    }

    /// Pone al día `missingFonts` y `replacedFonts` en la ficha; devuelve los archivos instalados que usa.
    fn revisar_letras(&self, app: &App, id: &str) -> Vec<PathBuf> {
        if activa("MANNA_NUBE") {
            return Vec::new();
        }
        let Some(nombre_orig) = self
            .buscar(id)
            .and_then(|d| d["original"].as_str().map(String::from))
        else {
            return Vec::new();
        };
        let Some(ruta) = ruta_original(&dir_originales(app), &nombre_orig).filter(|r| r.is_file()) else {
            return Vec::new();
        };
        let indice = letras::letras_instaladas();
        let Ok(info) = letras::letras_para(&ruta, &indice) else {
            return Vec::new();
        };
        let nuevas_faltan = valor!(info.faltantes);
        let nuevas_reemp = valor!(info.reemplazadas);
        let cambio = self.guardado.con(|g| {
            let Some(actual) = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id)) else {
                return false;
            };
            let antes_faltan = actual
                .get("missingFonts")
                .filter(|v| v.is_array())
                .cloned()
                .unwrap_or_else(|| valor!([]));
            let antes_reemp = actual
                .get("replacedFonts")
                .filter(|v| v.is_array())
                .cloned()
                .unwrap_or_else(|| valor!([]));
            if antes_faltan == nuevas_faltan && antes_reemp == nuevas_reemp {
                return false;
            }
            if let Some(obj) = actual.as_object_mut() {
                if info.faltantes.is_empty() {
                    obj.shift_remove("missingFonts");
                } else {
                    obj.insert("missingFonts".into(), nuevas_faltan);
                }
                if info.reemplazadas.is_empty() {
                    obj.shift_remove("replacedFonts");
                } else {
                    obj.insert("replacedFonts".into(), nuevas_reemp);
                }
            }
            true
        });
        if cambio {
            let _ = self.guardado.cambiar(|_| Ok::<_, HttpError>(()));
            self.publicar(app);
        }
        info.archivos
    }

    /// Quita una presentación, cancela su conversión si corre, borra original e imágenes y poda orden y proyección.
    pub fn quitar(&self, app: &App, id: &str) -> Result<(), HttpError> {
        let original = self.guardado.cambiar(|d| {
            let lista = lista_mut(d);
            let pos = lista
                .iter()
                .position(|x| x["id"].as_str() == Some(id))
                .ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let orig = lista[pos]["original"].as_str().map(String::from);
            lista.remove(pos);
            Ok(orig)
        })?;
        bloquear(&self.probadas).remove(id);
        self.exportador.cancelar(id);
        olvidar_tareas(app, id);
        if let Some(nombre_orig) = original.as_deref() {
            if let Some(ruta) = ruta_original(&dir_originales(app), nombre_orig) {
                borrar_archivo_en_datos(&app.datos, &ruta);
            }
        }
        if let Some(carpeta) = carpeta_presentacion(&dir_diapositivas(app), id) {
            borrar_carpeta_en_datos(&app.datos, &carpeta);
        }
        self.publicar(app);
        orden::podar(app);
        proyeccion::podar(app);
        Ok(())
    }

    fn esta_cerrado(&self) -> bool {
        *self.cerrado.borrow()
    }

    fn cerrar(&self) {
        let _ = self.cerrado.send_replace(true);
        self.exportador.cerrar();
    }
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("diapositivas", valor!({ "decks": [] }));
    let base = dir_diapositivas(app);
    let originales = dir_originales(app);

    // Lo que quedó a medias al apagar: una subida sin terminar se borra; una conversión, se dice.
    let cambio_inicio = guardado.con(|d| {
        let lista = lista_mut(d);
        let antes = lista.len();
        let mut cambiadas = false;
        let mut conservar = Vec::with_capacity(lista.len());
        for mut deck in lista.drain(..) {
            let id = deck["id"].as_str().unwrap_or("");
            let carpeta = carpeta_presentacion(&base, id);
            let sirve = deck["status"] != "receiving"
                && (deck["status"] != "ready"
                    || verdadero(&deck["atChurch"])
                    || carpeta.as_ref().is_some_and(|p| p.exists()));
            if !sirve {
                if let Some(c) = carpeta {
                    borrar_carpeta_en_datos(&app.datos, &c);
                }
                if let Some(orig) = deck["original"].as_str() {
                    if let Some(r) = ruta_original(&originales, orig) {
                        borrar_archivo_en_datos(&app.datos, &r);
                    }
                }
                continue;
            }
            if deck["status"] == "converting" {
                deck["status"] = valor!("error");
                deck["error"] = valor!(CONVERSION_CORTADA);
                cambiadas = true;
            }
            conservar.push(deck);
        }
        let borro = conservar.len() != antes;
        *lista = conservar;
        borro || cambiadas
    });
    if cambio_inicio {
        let _ = guardado.cambiar(|_| Ok::<_, HttpError>(()));
    }

    let exportador = Exportador::nuevo(app);
    let (cerrado, cerrar_rx) = watch::channel(false);
    let pres = Arc::new(Presentaciones {
        guardado,
        exportador,
        probadas: Mutex::default(),
        mostrado: Mutex::default(),
        cerrado,
    });

    app.estado.registrar("slides", valor!({ "decks": [] }));
    app.estado.registrar("deckcraft", valor!({ "count": 0, "key": null }));
    let dir_deckcraft = app.datos.join("herramientas").join("deckcraft-web");
    app.montar("/deckcraft/", move || dir_deckcraft.clone());

    pres.publicar(app);
    app.dar_servicio(pres.clone());
    app.tipo("slides", Arc::new(TipoDiapositivas { app: app.clone(), pres: pres.clone() }));

    // ---- Órdenes ----
    let p_finish = pres.clone();
    app.accion("slides.finish", Some("slides.edit"), move |app, _, datos| {
        let p = p_finish.clone();
        async move {
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let deck = p.buscar(id).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            if deck["status"] != "receiving" {
                return Ok(vista(&app, &deck));
            }
            let total = marca_u32(&deck["pages"]);
            let base = dir_diapositivas(&app);
            let Some(carpeta) = carpeta_presentacion(&base, id) else {
                return Err(HttpError::new(404, NO_EXISTE));
            };
            let todas = (1..=total).all(|n| carpeta.join(format!("{n}.jpg")).is_file());
            if !todas {
                return Err(HttpError::new(409, "Faltan páginas por llegar. Vuelve a subir la presentación."));
            }
            let tiene_minis = (1..=total).all(|n| carpeta.join(format!("m{n}.jpg")).is_file());
            let actualizada = p.guardado.cambiar(|g| {
                let actual = lista_mut(g)
                    .iter_mut()
                    .find(|x| x["id"].as_str() == Some(id))
                    .ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
                actual["thumbs"] = valor!(tiene_minis);
                actual["status"] = valor!("ready");
                actual["added"] = valor!(ahora_ms());
                Ok(actual.clone())
            })?;
            p.publicar(&app);
            Ok(vista(&app, &actualizada))
        }
    });

    let p_ren = pres.clone();
    app.accion("slides.rename", Some("slides.edit"), move |app, _, datos| {
        let p = p_ren.clone();
        async move {
            let limpio = limpiar_nombre(&datos["name"], 80);
            if limpio.is_empty() {
                return Err(HttpError::new(400, "Escribe un nombre."));
            }
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            p.guardado.cambiar(|g| {
                let actual = lista_mut(g)
                    .iter_mut()
                    .find(|x| x["id"].as_str() == Some(id))
                    .ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
                actual["name"] = valor!(limpio);
                Ok(())
            })?;
            p.publicar(&app);
            proyeccion::refrescar(&app);
            Ok(Value::Null)
        }
    });

    // Guarda la elección de pasar con animaciones o como imágenes.
    let p_live = pres.clone();
    app.accion("slides.live", Some("slides.edit"), move |app, _, datos| {
        let p = p_live.clone();
        async move {
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let encender = verdadero(&datos["on"]);
            let tiene_dcw = app.programas.tiene("deckcraft-web");
            p.guardado.cambiar(|g| {
                let actual = lista_mut(g)
                    .iter_mut()
                    .find(|x| x["id"].as_str() == Some(id))
                    .ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
                if encender {
                    if !tiene_dcw {
                        return Err(HttpError::new(409, SIN_MOTOR_LIVE));
                    }
                    if !verdadero(&actual["original"]) {
                        return Err(HttpError::new(409, SIN_ORIGINAL_LIVE));
                    }
                }
                actual["live"] = valor!(encender);
                actual["liveChosen"] = valor!(true);
                Ok(())
            })?;
            p.publicar(&app);
            proyeccion::refrescar(&app);
            proyeccion::publicar_siguiente(&app);
            Ok(Value::Null)
        }
    });

    let p_reconv = pres.clone();
    app.accion("slides.reconvert", Some("slides.edit"), move |app, _, datos| {
        let p = p_reconv.clone();
        async move {
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            reconvertir(&app, &p, id).await?;
            Ok(Value::Null)
        }
    });

    let p_inst = pres.clone();
    app.accion("slides.installFonts", Some("system.admin"), move |app, _, datos| {
        let p = p_inst.clone();
        async move {
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let deck = p.buscar(id).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let tiene_faltantes = deck["missingFonts"].as_array().is_some_and(|l| !l.is_empty());
            if activa("MANNA_NUBE") || !tiene_faltantes {
                return Err(HttpError::new(409, SIN_FALTANTES));
            }
            instalar_letras(&app, &p, id.to_string());
            Ok(Value::Null)
        }
    });

    let p_rem = pres.clone();
    app.accion("slides.remove", Some("slides.edit"), move |app, _, datos| {
        let p = p_rem.clone();
        async move {
            let id = datos["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            p.quitar(&app, id)?;
            Ok(Value::Null)
        }
    });

    let p_cierre = pres.clone();
    app.al_cerrar(move |_| {
        p_cierre.cerrar();
    });

    // Al terminar el escaneo inicial o instalarse DeckCraft con animaciones, se actualiza `liveable`.
    let cambios = app.estado.suscribir();
    tokio::spawn(vigilar_herramientas(app.clone(), pres.clone(), cambios));
    // A los 5 s de abrir, revisa las letras y `motion` de las presentaciones que ya estaban.
    tokio::spawn(revisar_al_abrir(app.clone(), pres, cerrar_rx));

    Router::new()
        .route("/api/slides", post(crear_pdf))
        .route("/api/slides/{id}/pages/{n}", post(subir_pagina))
        .route("/api/slides/powerpoint", post(subir_powerpoint))
        .route("/api/slides/letra", post(subir_letra))
        .route("/api/slides/deckcraft", post(reportar_deckcraft))
        .route("/api/slides/{id}/original", get(obtener_original))
        .route("/api/slides/{id}/fuentes", get(obtener_fuentes))
}

async fn vigilar_herramientas(
    app: App,
    pres: Arc<Presentaciones>,
    mut cambios: broadcast::Receiver<Arc<crate::estado::Cambio>>,
) {
    loop {
        match cambios.recv().await {
            Ok(c) if c.ns == "tools" => {
                if pres.esta_cerrado() {
                    return;
                }
                pres.publicar(&app);
            }
            Ok(_) => {}
            Err(broadcast::error::RecvError::Lagged(_)) => {
                if pres.esta_cerrado() {
                    return;
                }
                pres.publicar(&app);
            }
            Err(broadcast::error::RecvError::Closed) => return,
        }
    }
}

async fn revisar_al_abrir(
    app: App,
    pres: Arc<Presentaciones>,
    mut cerrar_rx: watch::Receiver<bool>,
) {
    tokio::select! {
        _ = tokio::time::sleep(ESPERA_REVISION_INICIO) => {}
        _ = cerrar_rx.wait_for(|&c| c) => return,
    }
    if activa("MANNA_NUBE") || pres.esta_cerrado() {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        let lista: Vec<(String, String, bool)> = pres.guardado.con(|g| {
            g["decks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| {
                    let id = d["id"].as_str()?.to_string();
                    let orig = d["original"].as_str()?.to_string();
                    let falta_motion = d.get("motion").is_none();
                    Some((id, orig, falta_motion))
                })
                .collect()
        });
        let originales = dir_originales(&app);
        for (id, orig, falta_motion) in lista {
            if pres.esta_cerrado() {
                return;
            }
            if falta_motion {
                if let Some(ruta) = ruta_original(&originales, &orig).filter(|r| r.is_file()) {
                    let mov = tiene_movimiento(&ruta);
                    let cambio = pres.guardado.con(|g| {
                        if let Some(actual) =
                            lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id.as_str()))
                        {
                            actual["motion"] = valor!(mov);
                            return true;
                        }
                        false
                    });
                    if cambio {
                        let _ = pres.guardado.cambiar(|_| Ok::<_, HttpError>(()));
                        pres.publicar(&app);
                    }
                }
            }
            pres.revisar_letras(&app, &id);
        }
    })
    .await;
}

async fn reconvertir(app: &App, pres: &Arc<Presentaciones>, id: &str) -> Result<(), HttpError> {
    let deck = pres.buscar(id).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
    if deck["status"] != "ready" || !verdadero(&deck["original"]) || verdadero(&deck["atChurch"]) {
        return Err(HttpError::new(409, SIN_ORIGINAL_RECONVERTIR));
    }
    if !app.programas.tiene("deckcraft") {
        return Err(HttpError::new(409, SIN_DECKCRAFT_RECONVERTIR));
    }
    let nombre_orig = deck["original"]
        .as_str()
        .ok_or_else(|| HttpError::new(409, SIN_ORIGINAL_RECONVERTIR))?;
    let origen = ruta_original(&dir_originales(app), nombre_orig)
        .filter(|r| r.is_file())
        .ok_or_else(|| HttpError::new(409, SIN_ORIGINAL_RECONVERTIR))?;
    let ext = Path::new(nombre_orig)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .filter(|e| EXTENSIONES_PRESENTACION.contains(&e.as_str()))
        .unwrap_or_else(|| ".pptx".into());
    let dir_tmp = app.datos.join("tmp");
    tokio::fs::create_dir_all(&dir_tmp)
        .await
        .map_err(HttpError::interno)?;
    let copia = dir_tmp.join(format!("presentacion-{id}-{}-{}{ext}", ahora_ms(), azar_hex(3)));
    tokio::fs::copy(&origen, &copia)
        .await
        .map_err(HttpError::interno)?;
    let nombre = texto_js(&deck["name"]);
    convertir(app, pres, id.to_string(), nombre, copia, ext, false);
    Ok(())
}

fn instalar_letras(app: &App, pres: &Arc<Presentaciones>, id: String) {
    let tarea = app.tareas.iniciar("Instalando sus letras", "", Some("slides"), Some(&id), false);
    let Ok(rt) = tokio::runtime::Handle::try_current() else {
        tarea.fallar("No se pudieron instalar.");
        return;
    };
    let app = app.clone();
    let pres = pres.clone();
    rt.spawn(async move {
        let Some(deck) = pres.buscar(&id) else {
            tarea.fallar("No se pudieron instalar.");
            return;
        };
        let prev_faltantes: Vec<String> = deck["missingFonts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        let Some(ruta_orig) = deck["original"]
            .as_str()
            .and_then(|o| ruta_original(&dir_originales(&app), o))
            .filter(|r| r.is_file())
        else {
            tarea.fallar("No se pudieron instalar.");
            return;
        };

        // Las instaladas a mano desde la última vez (con el Finder, en Mac) ya no se buscan.
        let ruta_leer = ruta_orig.clone();
        let faltantes = match tokio::task::spawn_blocking(move || {
            letras::letras_para(&ruta_leer, &letras::letras_instaladas()).map(|r| r.faltantes)
        })
        .await
        {
            Ok(Ok(f)) => f,
            Ok(Err(msg)) => {
                tarea.fallar(&msg);
                return;
            }
            Err(_) => {
                tarea.fallar("No se pudieron instalar.");
                return;
            }
        };

        let mut instaladas = prev_faltantes.iter().filter(|f| !faltantes.contains(f)).count();
        let mut ausentes = Vec::new();
        let dir_usuario = letras::carpeta_letras_usuario();
        for familia in faltantes {
            if pres.esta_cerrado() {
                tarea.terminar(Some("Cancelado"));
                return;
            }
            tarea.avanzar(None, Some(&familia), None);
            let fam_bajar = familia.clone();
            let dir_bajar = dir_usuario.clone();
            match tokio::task::spawn_blocking(move || letras::instalar_letra(&fam_bajar, &dir_bajar)).await {
                Ok(Ok(guardadas)) if !guardadas.is_empty() => instaladas += 1,
                Ok(Ok(_)) => ausentes.push(familia),
                Ok(Err(msg)) => {
                    tarea.fallar(&msg);
                    return;
                }
                Err(_) => {
                    tarea.fallar("No se pudieron instalar.");
                    return;
                }
            }
        }

        let app_rev = app.clone();
        let pres_rev = pres.clone();
        let id_rev = id.clone();
        let _ = tokio::task::spawn_blocking(move || pres_rev.revisar_letras(&app_rev, &id_rev)).await;
        if instaladas > 0 {
            let _ = reconvertir(&app, &pres, &id).await;
        }

        let dirs = letras::carpetas_letras();
        let bloqueado = letras::office_bloqueado();
        let mut en_office: Vec<(String, PathBuf)> = Vec::new();
        let mut en_ninguna: Vec<String> = Vec::new();
        for familia in ausentes {
            if bloqueado {
                if let Some(carpeta) = letras::carpeta_office(&familia, &dirs) {
                    en_office.push((familia, carpeta));
                    continue;
                }
            }
            en_ninguna.push(familia);
        }
        if !en_office.is_empty() {
            let carpetas: Vec<PathBuf> = en_office.iter().map(|(_, c)| c.clone()).collect();
            letras::mostrar_en_finder(&carpetas);
        }

        let mut partes = Vec::new();
        if !en_ninguna.is_empty() {
            let una = en_ninguna.len() == 1;
            partes.push(format!(
                "{} no {} en Google Fonts, Fontsource ni Font Squirrel: si {} tienes, súbe{} con «Subir una letra».",
                en_ninguna.join(", "),
                if una { "está" } else { "están" },
                if una { "la" } else { "las" },
                if una { "la" } else { "las" },
            ));
        }
        if !en_office.is_empty() {
            let una = en_office.len() == 1;
            let nombres: Vec<&str> = en_office.iter().map(|(n, _)| n.as_str()).collect();
            partes.push(format!(
                "{} ya {} bajó Office, pero macOS no deja que Manna {} recoja. {} en el Finder del equipo principal: dale doble clic a {} → Instalar, y pulsa «Revisar de nuevo».",
                nombres.join(", "),
                if una { "la" } else { "las" },
                if una { "la" } else { "las" },
                if una { "Se abrió su carpeta" } else { "Se abrieron sus carpetas" },
                if una { "la letra" } else { "cada letra" },
            ));
        }
        let nota = partes.join(" ");
        if !nota.is_empty() {
            if instaladas > 0 {
                tarea.fallar(&format!("Las demás se instalaron. {nota}"));
            } else {
                tarea.fallar(&nota);
            }
        } else {
            tarea.terminar(Some("Instaladas"));
        }
    });
}

// ---- Conversión en segundo plano y adopción de páginas ----

struct ContextoConversion {
    app: App,
    pres: Arc<Presentaciones>,
    id: String,
    entrada: PathBuf,
    dir_salida: PathBuf,
    ext: String,
    primera: bool,
}

fn convertir(
    app: &App,
    pres: &Arc<Presentaciones>,
    id: String,
    nombre: String,
    entrada: PathBuf,
    ext: String,
    primera: bool,
) {
    let dir_salida = app
        .datos
        .join("tmp")
        .join(format!("diapositivas-{id}-{}", azar_hex(4)));
    let ctx = ContextoConversion {
        app: app.clone(),
        pres: pres.clone(),
        id: id.clone(),
        entrada: entrada.clone(),
        dir_salida: dir_salida.clone(),
        ext,
        primera,
    };

    pres.exportador.encolar(
        app,
        TareaExportar {
            id,
            nombre,
            entrada,
            dir: dir_salida,
            al_terminar: Box::new(move |res| finalizar_conversion(&ctx, res)),
        },
    );
}

fn finalizar_conversion(ctx: &ContextoConversion, res: deckcraft::ResultadoExportacion) {
    let app = &ctx.app;
    let pres = &ctx.pres;
    let id = ctx.id.as_str();
    let sigue = pres.buscar(id).is_some();
    if res.ok && sigue {
        let adopcion = adoptar_en_disco(app, id, &res.paginas, &ctx.entrada, &ctx.ext, ctx.primera);
        match adopcion {
            Ok(meta) => {
                let guardada = pres.guardado.cambiar(|g| {
                    let Some(actual) = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id)) else {
                        return Ok::<_, HttpError>(false);
                    };
                    actual["pages"] = valor!(meta.paginas);
                    actual["ext"] = valor!(meta.ext);
                    actual["thumbs"] = valor!(meta.thumbs);
                    actual["thumbExt"] = valor!(meta.thumb_ext);
                    actual["width"] = valor!(meta.ancho);
                    actual["height"] = valor!(meta.alto);
                    actual["status"] = valor!("ready");
                    actual["error"] = Value::Null;
                    actual["added"] = valor!(ahora_ms());
                    if let Some(orig) = meta.original.as_deref() {
                        actual["original"] = valor!(orig);
                    }
                    if !ctx.primera {
                        actual["redone"] = valor!(ahora_ms());
                    }
                    actual["motion"] = valor!(meta.movimiento);
                    if let Some(obj) = actual.as_object_mut() {
                        if meta.faltantes.is_empty() {
                            obj.shift_remove("missingFonts");
                        } else {
                            obj.insert("missingFonts".into(), valor!(&meta.faltantes));
                        }
                        if meta.reemplazadas.is_empty() {
                            obj.shift_remove("replacedFonts");
                        } else {
                            obj.insert("replacedFonts".into(), valor!(&meta.reemplazadas));
                        }
                    }
                    Ok(true)
                });
                if matches!(guardada, Ok(true)) {
                    pres.publicar(app);
                    if !ctx.primera {
                        orden::refrescar(app, "slides", id);
                        proyeccion::refrescar(app);
                    }
                    // Las que faltan se buscan solas una vez por presentación en cada arranque.
                    if !meta.faltantes.is_empty() && bloquear(&pres.probadas).insert(id.to_string()) {
                        instalar_letras(app, pres, id.to_string());
                    }
                } else {
                    // Se eliminó mientras se movían los archivos: limpia para no dejar restos.
                    if let Some(c) = carpeta_presentacion(&dir_diapositivas(app), id) {
                        borrar_carpeta_en_datos(&app.datos, &c);
                    }
                    if let Some(orig) = meta.original.as_deref() {
                        if let Some(r) = ruta_original(&dir_originales(app), orig) {
                            borrar_archivo_en_datos(&app.datos, &r);
                        }
                    }
                }
            }
            Err(msg) => {
                let _ = pres.guardado.cambiar(|g| {
                    if let Some(actual) = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id)) {
                        actual["status"] = valor!("error");
                        actual["error"] = valor!(msg);
                    }
                    Ok::<_, HttpError>(())
                });
                pres.publicar(app);
            }
        }
    } else if sigue && !res.cancelada {
        let _ = pres.guardado.cambiar(|g| {
            if let Some(actual) = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id)) {
                if ctx.primera {
                    actual["status"] = valor!("error");
                    actual["error"] = res.error.map_or(Value::Null, |e| valor!(e));
                } else {
                    actual["status"] = valor!("ready");
                }
            }
            Ok::<_, HttpError>(())
        });
        pres.publicar(app);
    }

    borrar_carpeta_en_datos(&app.datos, &ctx.dir_salida);
    borrar_archivo_en_datos(&app.datos, &ctx.entrada);
}

struct MetaAdoptada {
    paginas: u32,
    ext: &'static str,
    thumbs: bool,
    thumb_ext: &'static str,
    ancho: u32,
    alto: u32,
    original: Option<String>,
    movimiento: bool,
    faltantes: Vec<String>,
    reemplazadas: Vec<letras::Reemplazada>,
}

fn adoptar_en_disco(
    app: &App,
    id: &str,
    paginas: &[PaginaConvertida],
    entrada: &Path,
    ext_orig: &str,
    primera: bool,
) -> Result<MetaAdoptada, String> {
    if paginas.is_empty() {
        return Err("La conversión no entregó diapositivas.".into());
    }
    if paginas.len() > MAX_PAGINAS as usize {
        return Err(format!(
            "Esa presentación tiene {} diapositivas; Manna admite hasta {MAX_PAGINAS}.",
            paginas.len()
        ));
    }
    let Some((primer_tipo, ancho, alto)) = leer_info_imagen(&paginas[0].archivo) else {
        return Err("La conversión entregó algo que no son imágenes.".into());
    };
    let Some(ext) = ext_para_imagen(primer_tipo) else {
        return Err("La conversión entregó algo que no son imágenes.".into());
    };
    let Some(carpeta) = carpeta_presentacion(&dir_diapositivas(app), id) else {
        return Err("Identificador de presentación no válido.".into());
    };
    fs::create_dir_all(&carpeta).map_err(|_| "No se pudieron guardar las diapositivas.".to_string())?;

    let tipo_mini = paginas[0]
        .miniatura
        .as_deref()
        .and_then(leer_info_imagen)
        .map(|(t, ..)| t)
        .filter(|t| ext_para_imagen(t).is_some());
    let ext_mini = tipo_mini.and_then(ext_para_imagen);
    let mut con_minis = ext_mini.is_some();

    for (i, pagina) in paginas.iter().enumerate() {
        let Some((tipo, ..)) = leer_info_imagen(&pagina.archivo) else {
            return Err("La conversión entregó imágenes de tipos distintos.".into());
        };
        if tipo != primer_tipo {
            return Err("La conversión entregó imágenes de tipos distintos.".into());
        }
        let destino = carpeta.join(format!("{}.{ext}", i + 1));
        mover_archivo(&pagina.archivo, &destino)
            .map_err(|_| "No se pudieron guardar las diapositivas.".to_string())?;
        if con_minis {
            let ok_mini = match (pagina.miniatura.as_deref(), ext_mini) {
                (Some(src), Some(em))
                    if leer_info_imagen(src).is_some_and(|(t, ..)| Some(t) == tipo_mini) =>
                {
                    mover_archivo(src, &carpeta.join(format!("m{}.{em}", i + 1))).is_ok()
                }
                _ => false,
            };
            if !ok_mini {
                con_minis = false;
            }
        }
    }

    let (original, ruta_para_mov) = if primera {
        let nombre_orig = format!("{id}{ext_orig}");
        let destino_orig = ruta_original(&dir_originales(app), &nombre_orig)
            .ok_or_else(|| "No se pudo guardar el PowerPoint original.".to_string())?;
        mover_archivo(entrada, &destino_orig)
            .map_err(|_| "No se pudo guardar el PowerPoint original.".to_string())?;
        (Some(nombre_orig), destino_orig)
    } else {
        (None, entrada.to_path_buf())
    };
    let movimiento = tiene_movimiento(&ruta_para_mov);
    let (faltantes, reemplazadas) = if activa("MANNA_NUBE") {
        (Vec::new(), Vec::new())
    } else {
        match letras::letras_para(&ruta_para_mov, &letras::letras_instaladas()) {
            Ok(info) => (info.faltantes, info.reemplazadas),
            Err(_) => (Vec::new(), Vec::new()),
        }
    };

    Ok(MetaAdoptada {
        paginas: paginas.len() as u32,
        ext,
        thumbs: con_minis,
        thumb_ext: if con_minis { ext_mini.unwrap_or("jpg") } else { "jpg" },
        ancho,
        alto,
        original,
        movimiento,
        faltantes,
        reemplazadas,
    })
}

// ---- Rutas HTTP ----

fn servicio(app: &App) -> Result<Arc<Presentaciones>, HttpError> {
    app.servicio::<Presentaciones>()
        .ok_or_else(|| HttpError::interno("sin presentaciones"))
}

/// Guarda el cuerpo de una petición directo a disco por partes, sin cargarlo en memoria.
async fn guardar_cuerpo_a_disco(req: Request, destino: &Path, limite: u64) -> Result<u64, HttpError> {
    let largo = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if largo.is_some_and(|l| l > limite) {
        return Err(HttpError::new(413, "El archivo o la petición es demasiado grande."));
    }
    let padre = destino
        .parent()
        .ok_or_else(|| HttpError::interno("sin carpeta padre"))?;
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    tokio::fs::create_dir_all(padre).await.map_err(HttpError::interno)?;
    let mut archivo = tokio::fs::File::create(&parcial).await.map_err(HttpError::interno)?;
    let mut flujo = req.into_body().into_data_stream();
    let mut tamano = 0u64;
    while let Some(trozo) = flujo.next().await {
        let trozo = match trozo {
            Ok(t) => t,
            Err(_) => {
                drop(archivo);
                let _ = tokio::fs::remove_file(&parcial).await;
                return Err(HttpError::new(400, "La subida se interrumpió."));
            }
        };
        tamano = tamano.saturating_add(trozo.len() as u64);
        if tamano > limite {
            drop(archivo);
            let _ = tokio::fs::remove_file(&parcial).await;
            return Err(HttpError::new(413, "El archivo o la petición es demasiado grande."));
        }
        if let Err(e) = archivo.write_all(&trozo).await {
            drop(archivo);
            let _ = tokio::fs::remove_file(&parcial).await;
            return Err(HttpError::interno(e));
        }
    }
    if let Err(e) = archivo.flush().await {
        drop(archivo);
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    drop(archivo);
    if tamano == 0 {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    if let Err(e) = tokio::fs::rename(&parcial, destino).await {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    Ok(tamano)
}

async fn crear_pdf(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("slides.edit"))?;
    let consulta = req.uri().query();
    let paginas = parsear_paginas(parametro(consulta, "pages").as_deref())?;
    let nombre_param = parametro(consulta, "name");
    let limpio = limpiar_nombre(&nombre_param.map_or(Value::Null, Value::String), 80);
    let nombre = if limpio.is_empty() { "Presentación".into() } else { limpio };
    let id = azar_hex(6);
    let carpeta = carpeta_presentacion(&dir_diapositivas(&app), &id)
        .ok_or_else(|| HttpError::interno("id de presentación no válido"))?;
    tokio::fs::create_dir_all(&carpeta)
        .await
        .map_err(HttpError::interno)?;
    let ficha = valor!({
        "id": id,
        "name": nombre,
        "source": "pdf",
        "pages": paginas,
        "ext": "jpg",
        "thumbs": false,
        "width": 0,
        "height": 0,
        "added": ahora_ms(),
        "status": "receiving",
        "error": null,
    });
    let pres = servicio(&app)?;
    pres.guardado.cambiar(|g| {
        lista_mut(g).push(ficha);
        Ok::<_, HttpError>(())
    })?;
    Ok(json(valor!({ "id": id })))
}

async fn subir_pagina(
    State(app): State<App>,
    ctx: Ctx,
    RutaParam((id, n_texto)): RutaParam<(String, String)>,
    req: Request,
) -> Result<Response, HttpError> {
    ctx.exigir(Some("slides.edit"))?;
    if !id_valido(&id) {
        return Err(HttpError::new(404, NO_EXISTE));
    }
    let pres = servicio(&app)?;
    let deck = pres.buscar(&id).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
    let total = marca_u32(&deck["pages"]);
    let Some(n) = parsear_numero_pagina(&n_texto, total).filter(|_| deck["status"] == "receiving")
    else {
        return Err(HttpError::new(400, "Esa página no corresponde a esta presentación."));
    };
    let mini = parametro(req.uri().query(), "mini").as_deref() == Some("1");
    let limite = if mini { LIMITE_MINIATURA } else { LIMITE_PAGINA };
    let destino = ruta_pagina_subida(&dir_diapositivas(&app), &id, n, total, mini)
        .ok_or_else(|| HttpError::new(400, "Esa página no corresponde a esta presentación."))?;
    guardar_cuerpo_a_disco(req, &destino, limite).await?;

    let ruta_comprobar = destino.clone();
    let info = tokio::task::spawn_blocking(move || leer_info_imagen(&ruta_comprobar))
        .await
        .map_err(HttpError::interno)?;
    let Some(("jpeg", ancho, alto)) = info else {
        borrar_archivo_en_datos(&app.datos, &destino);
        return Err(HttpError::new(415, "Cada página debe llegar como una imagen JPG."));
    };
    if !mini && n == 1 {
        pres.guardado.con(|g| {
            if let Some(actual) = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id.as_str())) {
                actual["width"] = valor!(ancho);
                actual["height"] = valor!(alto);
            }
        });
    }
    Ok(json(valor!({ "ok": true })))
}

async fn subir_powerpoint(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("slides.edit"))?;
    let consulta = req.uri().query();
    let ext = parametro(consulta, "ext").unwrap_or_default().to_ascii_lowercase();
    let keynote = ext == ".key";
    if !keynote && !EXTENSIONES_PRESENTACION.contains(&ext.as_str()) {
        return Err(HttpError::new(415, EXT_NO_ADMITIDA));
    }
    if !app.programas.tiene("deckcraft") {
        return Err(HttpError::new(409, SIN_DECKCRAFT));
    }
    let nombre_param = parametro(consulta, "name");
    let id = azar_hex(6);
    let dir_tmp = app.datos.join("tmp");
    let entrada = dir_tmp.join(format!("presentacion-{id}{ext}"));
    guardar_cuerpo_a_disco(req, &entrada, LIMITE_ARCHIVO).await?;

    let ruta_cabeza = entrada.clone();
    let valida = tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let Ok(mut f) = fs::File::open(&ruta_cabeza) else {
            return false;
        };
        let mut cabeza = [0u8; 8];
        let n = f.read(&mut cabeza).unwrap_or(0);
        es_presentacion(&cabeza[..n])
    })
    .await
    .map_err(HttpError::interno)?;
    if !valida {
        borrar_archivo_en_datos(&app.datos, &entrada);
        return Err(HttpError::new(415, if keynote { KEYNOTE_ILEGIBLE } else { "Ese archivo no es una presentación de PowerPoint." }));
    }

    // Un Keynote se traduce aquí mismo a PowerPoint, fuera de los hilos de tokio y con tiempo límite: desde aquí es un PowerPoint más.
    let (entrada, ext, soft) = if keynote {
        let salida = dir_tmp.join(format!("presentacion-{id}.pptx"));
        let (de, a) = (entrada.clone(), salida.clone());
        let traducido = tokio::task::spawn_blocking(move || keynote::traducir_a_archivo(&de, &a)).await;
        borrar_archivo_en_datos(&app.datos, &entrada);
        match traducido {
            Ok(Ok(soft)) => (salida, ".pptx".to_string(), soft),
            otro => {
                match otro {
                    Ok(Err(e)) => eprintln!("No se pudo leer una presentación de Keynote: {e}"),
                    _ => eprintln!("No se pudo leer una presentación de Keynote: la traducción se cortó."),
                }
                borrar_archivo_en_datos(&app.datos, &salida);
                return Err(HttpError::new(415, KEYNOTE_ILEGIBLE));
            }
        }
    } else {
        (entrada, ext, Vec::new())
    };

    let limpio = limpiar_nombre(&nombre_param.map_or(Value::Null, Value::String), 80);
    let nombre = if limpio.is_empty() { "Presentación".into() } else { limpio };
    let mut ficha = valor!({
        "id": id,
        "name": nombre,
        "source": if keynote { "keynote" } else { "powerpoint" },
    });
    if !soft.is_empty() {
        ficha["soft"] = valor!(soft);
    }
    for (campo, v) in [
        ("pages", valor!(0)),
        ("ext", valor!("jpg")),
        ("thumbs", valor!(false)),
        ("width", valor!(0)),
        ("height", valor!(0)),
        ("added", valor!(ahora_ms())),
        ("status", valor!("converting")),
        ("error", Value::Null),
        ("original", Value::Null),
        ("live", valor!(false)),
    ] {
        ficha[campo] = v;
    }
    let pres = servicio(&app)?;
    pres.guardado.cambiar(|g| {
        lista_mut(g).push(ficha.clone());
        Ok::<_, HttpError>(())
    })?;
    pres.publicar(&app);
    convertir(&app, &pres, id, nombre, entrada, ext, true);
    Ok(json(vista(&app, &ficha)))
}

async fn obtener_original(
    State(app): State<App>,
    ctx: Ctx,
    RutaParam(id): RutaParam<String>,
    metodo: Method,
    cabeceras: HeaderMap,
) -> Result<Response, HttpError> {
    if !ctx.local {
        return Err(HttpError::new(403, SOLO_EQUIPO));
    }
    if !id_valido(&id) {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    }
    let pres = servicio(&app)?;
    let Some(deck) = pres.lista_ready(&id) else {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    };
    let Some(nombre_orig) = deck["original"].as_str().filter(|s| nombre_archivo_seguro(s)) else {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    };
    if !en_deckcraft(&app, &deck) {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    }
    manna_borde::archivos::servir_carpeta(&metodo, &cabeceras, &dir_originales(&app), nombre_orig)
        .await
        .ok_or_else(|| HttpError::new(404, SIN_DECKCRAFT_VIVO))
}

async fn reportar_deckcraft(
    State(app): State<App>,
    ctx: Ctx,
    req: Request,
) -> Result<Response, HttpError> {
    if !ctx.local {
        return Err(HttpError::new(403, SOLO_EQUIPO));
    }
    let Cuerpo(datos) = Cuerpo::from_request(req, &app).await?;
    let id = texto_js(&datos["id"]);
    if !id_valido(&id) {
        return Ok(json(valor!({ "ok": false })));
    }
    let pres = servicio(&app)?;
    let Some(deck) = pres.lista_ready(&id) else {
        return Ok(json(valor!({ "ok": false })));
    };
    if !en_deckcraft(&app, &deck) {
        return Ok(json(valor!({ "ok": false })));
    }
    // La ventana dejó de pasarla con DeckCraft (equipo justo): se olvida lo dicho y desde ahí los pasos van por imágenes.
    if datos["off"].as_bool() == Some(true) {
        *bloquear(&pres.mostrado) = Mostrado::default();
        proyeccion::publicar_siguiente(&app);
        return Ok(json(valor!({ "ok": true })));
    }
    let deck_id = texto_js(&deck["id"]);
    let paginas = marca_u32(&deck["pages"]);
    let pagina = pagina_deckcraft(&datos["page"], paginas);
    let paso = paso_deckcraft(&datos["step"]);
    let terminada = datos["ended"].as_bool() == Some(true);
    {
        let mut mostrado = bloquear(&pres.mostrado);
        *mostrado = Mostrado {
            id: Some(deck_id.clone()),
            pagina,
            paso,
            en: ahora_ms(),
            terminada,
        };
    }
    // Terminada, «Siguiente» ya no lo decide DeckCraft.
    proyeccion::publicar_siguiente(&app);
    let item = app.estado.leer("projection")["item"].clone();
    if item["kind"] != "slides" || item["source"]["data"]["id"].as_str() != Some(deck_id.as_str()) {
        return Ok(json(valor!({ "ok": true })));
    }
    // Pasada la última, desde la última sigue lo que venga en el orden.
    let en_pagina = if terminada { (paginas > 0).then_some(paginas) } else { pagina };
    if let Some(num) = en_pagina.filter(|&n| item["number"].as_u64() != Some(u64::from(n))) {
        let fuente = proyeccion::Fuente {
            kind: "slides".into(),
            data: valor!({ "id": deck_id }),
            step: Some(i64::from(num - 1)),
            order_id: item["source"]["orderId"].as_str().map(String::from),
            por: None,
        };
        let _ = proyeccion::mostrar_paso(&app, fuente);
    }
    if terminada {
        let _ = proyeccion::avanzar(&app, 1).await;
    }
    Ok(json(valor!({ "ok": true })))
}

async fn obtener_fuentes(
    State(app): State<App>,
    ctx: Ctx,
    RutaParam(id): RutaParam<String>,
) -> Result<Response, HttpError> {
    if !ctx.local {
        return Err(HttpError::new(403, SOLO_EQUIPO));
    }
    if !id_valido(&id) {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    }
    let pres = servicio(&app)?;
    let Some(deck) = pres.lista_ready(&id) else {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    };
    if !verdadero(&deck["original"]) || !en_deckcraft(&app, &deck) {
        return Err(HttpError::new(404, SIN_DECKCRAFT_VIVO));
    }
    let app_leer = app.clone();
    let pres_leer = pres.clone();
    let id_leer = id.clone();
    let fonts = tokio::task::spawn_blocking(move || {
        let mut codificadas = Vec::new();
        for archivo in pres_leer.revisar_letras(&app_leer, &id_leer) {
            if let Ok(bytes) = fs::read(&archivo) {
                codificadas.push(letras::codificar_base64(&bytes));
            }
        }
        codificadas
    })
    .await
    .map_err(HttpError::interno)?;
    Ok(json(valor!({ "fonts": fonts })))
}

async fn subir_letra(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("system.admin"))?;
    if activa("MANNA_NUBE") {
        return Err(HttpError::new(409, LETRAS_EN_NUBE));
    }
    let archivo = app.datos.join("tmp").join(format!("letra-{}", azar_hex(6)));
    guardar_cuerpo_a_disco(req, &archivo, letras::MAX_FONT as u64).await?;

    let pres = servicio(&app)?;
    let app_proc = app.clone();
    let pres_proc = pres.clone();
    let archivo_proc = archivo.clone();
    let tarea = tokio::task::spawn_blocking(move || {
        let dir = letras::carpeta_letras_usuario();
        let familias = letras::agregar_letra(&archivo_proc, &dir);
        borrar_archivo_en_datos(&app_proc.datos, &archivo_proc);
        let familias = familias.map_err(HttpError::interno)?;
        if familias.is_empty() {
            return Err(HttpError::new(415, NO_ES_LETRA));
        }
        let con_faltantes: Vec<(String, Vec<String>)> = pres_proc.guardado.con(|g| {
            g["decks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| {
                    let id = d["id"].as_str()?.to_string();
                    let faltantes: Vec<String> = d["missingFonts"]
                        .as_array()?
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    (!faltantes.is_empty()).then_some((id, faltantes))
                })
                .collect()
        });
        let mut arregladas = Vec::new();
        let mut vistas = HashSet::new();
        let mut para_reconvertir = Vec::new();
        for (id, antes) in con_faltantes {
            pres_proc.revisar_letras(&app_proc, &id);
            let despues = pres_proc.faltantes_de(&id);
            let resueltas: Vec<String> = antes.into_iter().filter(|f| !despues.contains(f)).collect();
            if resueltas.is_empty() {
                continue;
            }
            for f in resueltas {
                if vistas.insert(f.clone()) {
                    arregladas.push(f);
                }
            }
            para_reconvertir.push(id);
        }
        Ok((familias, arregladas, para_reconvertir))
    })
    .await;

    let (familias, arregladas, para_reconvertir) = match tarea {
        Ok(res) => res?,
        Err(e) => {
            borrar_archivo_en_datos(&app.datos, &archivo);
            return Err(HttpError::interno(e));
        }
    };
    for id in para_reconvertir {
        let _ = reconvertir(&app, &pres, &id).await;
    }
    Ok(json(valor!({ "families": familias, "fixed": arregladas })))
}

// ---- Tipo de contenido `slides` ----

struct TipoDiapositivas {
    app: App,
    pres: Arc<Presentaciones>,
}

fn contenido_diapositiva(deck: &Value, n: u32, paginas: u32, deckcraft: bool) -> Value {
    let siguiente = if n < paginas {
        valor!({ "number": n + 1, "thumb": url_miniatura(deck, n + 1) })
    } else {
        Value::Null
    };
    valor!({
        "id": deck["id"],
        "title": deck["name"],
        "reference": format!("Diapositiva {n}"),
        "number": n,
        "pages": paginas,
        "url": url_pagina(deck, n),
        "thumb": url_miniatura(deck, n),
        "width": deck["width"],
        "height": deck["height"],
        "fit": "contain",
        "powerpoint": false,
        "covered": false,
        "deckcraft": deckcraft,
        "next": siguiente,
    })
}

impl Tipo for TipoDiapositivas {
    fn etiqueta(&self) -> &'static str {
        "Diapositivas"
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let id = datos["id"].as_str()?;
        let deck = self.pres.buscar(id)?;
        if deck["status"] == "ready" {
            return Some(valor!({
                "title": deck["name"],
                "subtitle": etiqueta_fuente(deck["source"].as_str()),
                "steps": deck["pages"],
                "data": { "id": deck["id"] },
            }));
        }
        if deck["status"] == "church" {
            return Some(valor!({
                "title": deck["name"],
                "subtitle": "PowerPoint · se prepara en la iglesia",
                "steps": 1,
                "data": { "id": deck["id"] },
            }));
        }
        None
    }

    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value> {
        let deck = self.pres.buscar(datos["id"].as_str()?)?;
        if deck["status"] != "ready" {
            let nombre = texto_js(&deck["name"]);
            let motivo = if deck["status"] == "converting" {
                format!("«{nombre}» aún se está convirtiendo. Estará lista en un momento.")
            } else {
                deck["error"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Esa presentación no se puede proyectar.")
                    .to_string()
            };
            return Some(valor!({ "title": deck["name"], "unavailable": motivo }));
        }
        let paginas = marca_u32(&deck["pages"]);
        if paginas == 0 {
            return None;
        }
        let indice = paso.unwrap_or(0).clamp(0, i64::from(paginas - 1)) as u32;
        Some(contenido_diapositiva(&deck, indice + 1, paginas, en_deckcraft(&self.app, &deck)))
    }

    fn vecino(&self, datos: &Value, paso: Option<i64>, d: i64) -> Option<(Value, Option<i64>)> {
        let deck = self.pres.lista_ready(datos["id"].as_str()?)?;
        let paginas = i64::from(marca_u32(&deck["pages"]));
        let objetivo = paso.unwrap_or(0) + d;
        (0..paginas)
            .contains(&objetivo)
            .then(|| (valor!({ "id": deck["id"] }), Some(objetivo)))
    }

    fn en_vivo(&self, _contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        Some(vista_inicial(&valor!("contain"), previo.map(|(e, _)| e)))
    }

    fn mandar(
        &self,
        estado: &Value,
        parche: &Value,
        _contenido: &Value,
        _ahora: u64,
    ) -> Result<Value, HttpError> {
        let mut ajustado = if parche.is_object() { parche.clone() } else { valor!({}) };
        // Una diapositiva siempre se proyecta completa, nunca recortada con `cover`.
        ajustado["fit"] = valor!("contain");
        Ok(aplicar_vista(estado, &ajustado))
    }

    fn siguiente(&self, item: &Value) -> Option<Value> {
        if !verdadero(&item["deckcraft"]) {
            return None;
        }
        let id = item["source"]["data"]["id"].as_str()?;
        let mostrando = bloquear(&self.pres.mostrado).mostrando(id, ahora_ms());
        mostrando.then(|| valor!({ "animation": true }))
    }

    fn dar_paso<'a>(&'a self, item: &'a Value, delta: i64) -> Paso<'a> {
        Box::pin(async move {
            // Leer y sumar con el candado tomado: dos toques a la vez son dos teclas, no una.
            let mostrado = bloquear(&self.pres.mostrado);
            let Some(tecla) = tecla_deckcraft(&mostrado, item, delta, ahora_ms()) else {
                return false;
            };
            let cuenta = self.app.estado.leer("deckcraft")["count"].as_u64().unwrap_or(0);
            self.app.estado.poner("deckcraft", valor!({ "count": cuenta + 1, "key": tecla }));
            true
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn valida_paginas_y_numeros_de_peticion() {
        assert_eq!(parsear_paginas(Some("1")).unwrap(), 1);
        assert_eq!(parsear_paginas(Some("500")).unwrap(), 500);
        assert_eq!(parsear_paginas(Some("0")).unwrap_err().0.as_u16(), 400);
        assert_eq!(parsear_paginas(Some("-3")).unwrap_err().0.as_u16(), 400);
        assert_eq!(parsear_paginas(Some("abc")).unwrap_err().0.as_u16(), 400);
        assert_eq!(parsear_paginas(None).unwrap_err().0.as_u16(), 400);
        let demasiado = parsear_paginas(Some("501")).unwrap_err();
        assert_eq!(demasiado.0.as_u16(), 413);
        assert!(demasiado.1.contains("501"));

        assert_eq!(parsear_numero_pagina("1", 5), Some(1));
        assert_eq!(parsear_numero_pagina("5", 5), Some(5));
        assert_eq!(parsear_numero_pagina("0", 5), None);
        assert_eq!(parsear_numero_pagina("6", 5), None);
        assert_eq!(parsear_numero_pagina("../1", 5), None);
        assert_eq!(parsear_numero_pagina("+1", 5), None);
        assert_eq!(parsear_numero_pagina("", 5), None);
    }

    #[test]
    fn resuelve_urls_y_version_tras_reconvertir() {
        let deck = valor!({
            "id": "abcdef123456",
            "name": "Culto",
            "ext": "png",
            "thumbs": true,
            "thumbExt": "png",
            "pages": 2,
            "width": 2560,
            "height": 1440,
            "redone": 1700000000000u64,
        });
        assert_eq!(url_pagina(&deck, 1), "/media/diapositivas/abcdef123456/1.png?v=1700000000000");
        assert_eq!(url_miniatura(&deck, 2), "/media/diapositivas/abcdef123456/m2.png?v=1700000000000");

        let sin_mini = valor!({
            "id": "abcdef123456",
            "name": "Culto",
            "ext": "jpg",
            "thumbs": false,
            "pages": 2,
            "width": 16,
            "height": 16,
        });
        let c1 = contenido_diapositiva(&sin_mini, 1, 2, false);
        assert_eq!(c1["url"], "/media/diapositivas/abcdef123456/1.jpg");
        assert_eq!(c1["thumb"], "/media/diapositivas/abcdef123456/1.jpg");
        assert_eq!(c1["deckcraft"], false);
        assert_eq!(c1["next"], valor!({ "number": 2, "thumb": "/media/diapositivas/abcdef123456/2.jpg" }));
        let c2 = contenido_diapositiva(&sin_mini, 2, 2, true);
        assert_eq!(c2["deckcraft"], true);
        assert!(c2["next"].is_null());
    }

    #[test]
    fn mostrando_exige_misma_presentacion_viva_y_en_25_segundos() {
        let vivo = Mostrado {
            id: Some("deck1".into()),
            pagina: Some(1),
            paso: 0.0,
            en: 10_000,
            terminada: false,
        };
        assert!(vivo.mostrando("deck1", 10_000));
        assert!(vivo.mostrando("deck1", 10_000 + VIVO_MS - 1));
        assert!(!vivo.mostrando("deck1", 10_000 + VIVO_MS));
        assert!(!vivo.mostrando("deck1", 10_000 + VIVO_MS + 5_000));
        assert!(!vivo.mostrando("otra", 10_000));

        let terminada = Mostrado { terminada: true, ..vivo };
        assert!(!terminada.mostrando("deck1", 10_000));
        assert!(!Mostrado::default().mostrando("deck1", 10_000));
    }

    #[test]
    fn valida_pagina_de_estado_deckcraft() {
        assert_eq!(pagina_deckcraft(&valor!(1), 5), Some(1));
        assert_eq!(pagina_deckcraft(&valor!(5), 5), Some(5));
        assert_eq!(pagina_deckcraft(&valor!(2.0), 5), Some(2));
        assert_eq!(pagina_deckcraft(&valor!(0), 5), None);
        assert_eq!(pagina_deckcraft(&valor!(-1), 5), None);
        assert_eq!(pagina_deckcraft(&valor!(6), 5), None);
        assert_eq!(pagina_deckcraft(&valor!(1.5), 5), None);
        assert_eq!(pagina_deckcraft(&valor!("2"), 5), None);
        assert_eq!(pagina_deckcraft(&valor!(true), 5), None);
        assert_eq!(pagina_deckcraft(&Value::Null, 5), None);
        assert_eq!(pagina_deckcraft(&valor!(1), 0), None);
    }

    #[test]
    fn decision_de_dar_paso_con_deckcraft() {
        let item = valor!({ "deckcraft": true, "source": { "data": { "id": "deck1" } } });
        let inicio = Mostrado {
            id: Some("deck1".into()),
            pagina: Some(1),
            paso: 0.0,
            en: 10_000,
            terminada: false,
        };
        assert_eq!(tecla_deckcraft(&inicio, &item, 1, 10_500), Some("ArrowRight"));
        assert_eq!(tecla_deckcraft(&inicio, &item, -1, 10_500), None);

        let con_animacion = Mostrado { paso: 1.0, ..inicio.clone() };
        assert_eq!(tecla_deckcraft(&con_animacion, &item, -1, 10_500), Some("ArrowLeft"));

        let segunda = Mostrado { pagina: Some(2), ..inicio.clone() };
        assert_eq!(tecla_deckcraft(&segunda, &item, -1, 10_500), Some("ArrowLeft"));
        assert_eq!(tecla_deckcraft(&segunda, &item, 1, 10_500), Some("ArrowRight"));

        assert_eq!(tecla_deckcraft(&inicio, &item, 1, 10_000 + VIVO_MS), None);
        assert_eq!(tecla_deckcraft(&Mostrado::default(), &item, 1, 10_500), None);
        assert_eq!(tecla_deckcraft(&Mostrado { terminada: true, ..inicio.clone() }, &item, 1, 10_500), None);

        let sin_dc = valor!({ "deckcraft": false, "source": { "data": { "id": "deck1" } } });
        assert_eq!(tecla_deckcraft(&inicio, &sin_dc, 1, 10_500), None);
    }
}
