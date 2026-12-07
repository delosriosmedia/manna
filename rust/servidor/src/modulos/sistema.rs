//! El módulo de sistema (`server/modules/system/index.js`), en lo que toca al núcleo: entrar (`/api/session`),
//! `/api/ping`, las direcciones de antes, apagar, reiniciar y la carpeta de contenido. Las direcciones de la red, el
//! nombre `manna.local` y el QR son del borde.
use crate::{
    funciones::FUNCIONES,
    http::{json, Ctx, Cuerpo, HttpError},
    red::{self, Revisor},
    texto_js, verdadero, App, Fin, VERSION,
};
use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::Response,
    routing::get,
    Router,
};
use serde_json::{json as valor, Value};
use std::{fs, path::Path, sync::Arc};

pub fn registrar(app: &App) -> Router<App> {
    app.estado.registrar("system", valor!({
        "name": "Manna", "version": VERSION, "build": VERSION, "stale": false, "addresses": [], "port": null, "altPort": null,
        "portBusy": false, "secure": false, "securePort": null, "hostname": null, "nameUrl": null, "blocked": null, "update": null,
        "content": contenido(app),
    }));
    app.dar_servicio(Arc::new(Revisor::default()));
    app.accion("system.recheck", None, |app, _, _| async move {
        if !app.esta_bloqueado() {
            return Ok(Value::Null);
        }
        Ok(red::revisar(&app).await)
    });
    app.accion("system.shutdown", Some("system.admin"), |app, ctx, d| async move {
        desde_la_ventana(&ctx, "apagar")?;
        // Lo que eligió quien apaga sobre las sesiones del navegador (E7, parte 4); sin elegir, como siempre.
        if let Some(nav) = app.servicio::<crate::modulos::navegador::Navegador>() {
            nav.antes_de_apagar(&d["sesiones"]).await?;
        }
        app.terminar(Fin::Apagar);
        Ok(Value::Null)
    });
    // Cierra y vuelve a abrir con el programa que haya en disco: termina una actualización hecha con Manna abierto.
    app.accion("system.restart", Some("system.admin"), |app, ctx, _| async move {
        desde_la_ventana(&ctx, "reiniciar")?;
        app.terminar(Fin::Reiniciar);
        Ok(Value::Null)
    });
    app.accion("system.clean", Some("system.admin"), |app, _, datos| async move {
        let grupo = texto_js(&datos["group"]);
        if !GRUPOS_LIMPIABLES.contains(&grupo.as_str()) {
            return Err(HttpError::new(
                400,
                "Elige qué borrar: YouTube, videos y audios, imágenes, presentaciones o páginas web.",
            ));
        }
        let dir = app.datos.clone();
        let antes = tokio::task::spawn_blocking(move || uso_disco(&dir).total)
            .await
            .map_err(HttpError::interno)?;
        let mut total = 0usize;
        let mut fallos = 0usize;
        let listas: &[&str] = match grupo.as_str() {
            "youtube" => &["youtube"],
            "images" => &["images"],
            "clips" => &["videos", "audios"],
            _ => &[],
        };
        if !listas.is_empty() {
            let media = app.estado.leer("media");
            let ids: Vec<String> = listas
                .iter()
                .flat_map(|clave| media[*clave].as_array().into_iter().flatten())
                .filter(|m| m["source"] != "folder")
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect();
            total = ids.len();
            if let Some(medios) = app.servicio::<crate::modulos::medios::Medios>() {
                for id in &ids {
                    if let Err(err) = medios.quitar(&app, id) {
                        fallos += 1;
                        eprintln!("Limpiar: no se pudo borrar {id} (media.remove): {}", err.1);
                    }
                }
            } else {
                fallos = total;
            }
        } else if grupo == "pages" {
            let web = app.estado.leer("web");
            let ids: Vec<String> = web["pages"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|p| p["source"] == "file")
                .filter_map(|p| p["id"].as_str().map(String::from))
                .collect();
            total = ids.len();
            if let Some(paginas) = app.servicio::<crate::modulos::paginas::Paginas>() {
                for id in &ids {
                    if let Err(err) = paginas.quitar(&app, id) {
                        fallos += 1;
                        eprintln!("Limpiar: no se pudo borrar {id} (web.remove): {}", err.1);
                    }
                }
            } else {
                fallos = total;
            }
        } else if grupo == "slides" {
            let slides = app.estado.leer("slides");
            let ids: Vec<String> = slides["decks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d["id"].as_str().map(String::from))
                .collect();
            total = ids.len();
            if let Some(presentaciones) = app.servicio::<crate::modulos::presentaciones::Presentaciones>() {
                for id in &ids {
                    if let Err(err) = presentaciones.quitar(&app, id) {
                        fallos += 1;
                        eprintln!("Limpiar: no se pudo borrar {id} (slides.remove): {}", err.1);
                    }
                }
            } else {
                fallos = total;
            }
        }
        crate::modulos::orden::podar(&app);
        crate::modulos::proyeccion::podar(&app);
        let dir = app.datos.clone();
        let despues = tokio::task::spawn_blocking(move || uso_disco(&dir).total)
            .await
            .map_err(HttpError::interno)?;
        Ok(valor!({
            "removed": total.saturating_sub(fallos),
            "failed": fallos,
            "freed": antes.saturating_sub(despues),
        }))
    });
    app.accion("system.contentSet", Some("system.admin"), |app, ctx, datos| async move {
        if !ctx.local {
            return Err(HttpError::new(403, "Cambiar la carpeta de contenido solo se puede desde el equipo principal."));
        }
        usar_contenido(&app, &datos["dir"])?;
        Ok(contenido(&app))
    });

    let mut rutas = Router::new()
        .route("/api/session", get(sesion).post(entrar))
        .route("/api/ping", get(ping))
        .route("/api/system/disk", get(disco));
    // Los marcadores de las funciones que cambiaron siguen llegando.
    for (de, a) in [("/presentador", "/orador"), ("/orden", "/"), ("/guion", "/")] {
        rutas = rutas.route(de, get(move || async move { (StatusCode::FOUND, [(header::LOCATION, a)]) }));
    }
    rutas
}

/// Apagar y reiniciar: desde el equipo principal y, en Manna rust, solo desde su ventana principal, la que tiene la
/// cookie de la clave del arranque (sección 4 del plan). Otro navegador del mismo equipo no la tiene.
fn desde_la_ventana(ctx: &Ctx, verbo: &str) -> Result<(), HttpError> {
    if !ctx.local {
        return Err(HttpError::new(403, format!("Manna solo se puede {verbo} desde el equipo principal.")));
    }
    if !ctx.ventana {
        return Err(HttpError::new(403, format!("Manna solo se puede {verbo} desde su ventana principal.")));
    }
    Ok(())
}

/// El nombre con el que Manna se anuncia en la red (`networkName`): «manna» → manna.local.
fn nombre_de_red() -> String {
    let nombre: String = std::env::var("MANNA_NAME").unwrap_or_default().to_lowercase().chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-').collect();
    if nombre.is_empty() { "manna".into() } else { nombre }
}

async fn sesion(State(app): State<App>, ctx: Ctx) -> Response {
    let s = ctx.sesion.as_ref();
    let usuario = s.and_then(|s| s.usuario.as_ref()).map(|u| valor!({ "id": u.id, "name": u.nombre, "admin": u.admin }));
    // Para entrar se elige el nombre de una lista, con lo que puede usar cada uno; nunca el PIN.
    let usuarios: Vec<Value> = app.sesiones.usuarios.lista().iter().map(|u| valor!({ "id": u.id, "name": u.nombre, "functions": u.funciones, "admin": u.admin })).collect();
    // Desde internet todas piden PIN.
    let funciones: Vec<Value> = FUNCIONES.iter().map(|f| valor!({ "id": f.id, "name": f.nombre, "description": f.descripcion, "path": f.ruta, "requiresPin": f.requiere_pin || ctx.internet })).collect();
    json(valor!({
        "role": s.map(|s| s.funcion.id),
        "permissions": s.map_or(&[][..], |s| s.funcion.permisos),
        "user": usuario,
        "users": usuarios,
        "isLocal": ctx.local,
        "alta": false,
        "internet": ctx.internet,
        "roles": funciones,
        "serverId": app.id,
        "version": VERSION,
        "nameUrl": app.estado.leer("system")["nameUrl"],
        "church": null,
    }))
}

async fn entrar(State(app): State<App>, ctx: Ctx, Cuerpo(cuerpo): Cuerpo) -> Result<Response, HttpError> {
    let (cookie, respuesta) = app.sesiones.entrar(&ctx, &cuerpo).await?;
    let mut r = json(respuesta);
    r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).map_err(HttpError::interno)?);
    Ok(r)
}

/// Lo consulta una página abierta por la dirección numérica para saber si puede usar la del nombre: admite otros orígenes.
async fn ping(State(app): State<App>) -> Response {
    let mut r = json(valor!({ "app": "manna", "id": app.id, "version": VERSION, "build": VERSION, "name": nombre_de_red() }));
    r.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    r
}

/// `system.content`: `{ dir, chosen, exists }`.
fn contenido(app: &App) -> Value {
    let dir = app.contenido.borrow().dir.clone();
    valor!({ "dir": dir.to_string_lossy(), "chosen": app.ajustes.con(|v| verdadero(&v["contenido"])), "exists": dir.exists() })
}

/// Cambia la carpeta de contenido: comprueba que exista, le añade lo que le falte, la guarda y la usa.
fn usar_contenido(app: &App, dir: &Value) -> Result<(), HttpError> {
    let texto = dir.as_str().filter(|d| Path::new(d).is_absolute()).ok_or_else(|| HttpError::new(400, "Esa carpeta no es válida."))?;
    let dir = Path::new(texto);
    if !dir.is_dir() {
        return Err(HttpError::new(404, "Esa carpeta no existe."));
    }
    if matches!((fs::canonicalize(dir), fs::canonicalize(&app.datos)), (Ok(d), Ok(datos)) if d.starts_with(&datos)) {
        return Err(HttpError::new(400, "Esa es la carpeta de los datos de Manna, no la del contenido."));
    }
    // Nunca reemplaza, mueve ni borra nada.
    // shortcut: solo las carpetas; los LEEME y la Reina-Valera 1909 que trae el programa, cuando el instalador (E10) diga dónde quedan.
    for sub in ["Biblias", "Himnario/videos", "Himnario/letras", "Himnario/diapositivas", "Medios"] {
        fs::create_dir_all(dir.join(sub)).map_err(HttpError::interno)?;
    }
    // shortcut: siempre en ajustes.json; instalado, Manna web la guarda en carpetas.json (lo decide E10).
    app.ajustes.cambiar(|v| {
        v["contenido"] = valor!(texto);
        Ok::<_, HttpError>(())
    })?;
    app.poner_contenido(dir.into()).map_err(HttpError::interno)?;
    app.estado.poner("system", valor!({ "content": contenido(app) }));
    Ok(())
}

struct GrupoDisco {
    id: &'static str,
    etiqueta: &'static str,
    medios: &'static [&'static str],
    datos: &'static [&'static str],
}

const GRUPOS_DISCO: [GrupoDisco; 6] = [
    GrupoDisco { id: "youtube", etiqueta: "Videos de YouTube", medios: &["youtube"], datos: &[] },
    GrupoDisco { id: "clips", etiqueta: "Videos y audios subidos", medios: &["videos", "audios"], datos: &[] },
    GrupoDisco {
        id: "copies",
        etiqueta: "Copias para celulares, imágenes de los videos y subtítulos",
        medios: &["convertidos", "miniaturas", "subtitulos", "vista-previa"],
        datos: &[],
    },
    GrupoDisco { id: "images", etiqueta: "Imágenes", medios: &["imagenes"], datos: &[] },
    GrupoDisco { id: "slides", etiqueta: "Presentaciones", medios: &["diapositivas"], datos: &["presentaciones"] },
    GrupoDisco { id: "pages", etiqueta: "Páginas web (archivos)", medios: &[], datos: &["paginas"] },
];

const GRUPOS_LIMPIABLES: [&str; 5] = ["youtube", "clips", "images", "slides", "pages"];

struct UsoDisco {
    grupos: Vec<(&'static str, &'static str, u64)>,
    total: u64,
}

impl UsoDisco {
    fn como_json(&self, espacio: Option<(u64, u64)>) -> Value {
        let grupos: Vec<Value> = self
            .grupos
            .iter()
            .map(|(id, etiqueta, bytes)| valor!({ "id": id, "label": etiqueta, "bytes": bytes }))
            .collect();
        valor!({ "groups": grupos, "total": self.total, "free": espacio.map(|e| e.0), "size": espacio.map(|e| e.1) })
    }
}

async fn disco(State(app): State<App>, ctx: Ctx) -> Result<Response, HttpError> {
    ctx.exigir(Some("system.admin"))?;
    let dir = app.datos.clone();
    let (uso, espacio) = tokio::task::spawn_blocking(move || (uso_disco(&dir), crate::modulos::archivos::espacio(&dir)))
        .await
        .map_err(HttpError::interno)?;
    Ok(json(uso.como_json(espacio)))
}

fn bytes_carpeta(dir: &Path) -> u64 {
    let Ok(entradas) = fs::read_dir(dir) else { return 0 };
    let mut total: u64 = 0;
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if entrada.file_type().is_ok_and(|t| t.is_dir()) {
            total = total.saturating_add(bytes_carpeta(&ruta));
        } else if let Ok(meta) = fs::metadata(&ruta) {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

fn uso_disco(datos: &Path) -> UsoDisco {
    let medios = datos.join("media");
    let mut total: u64 = 0;
    let grupos = GRUPOS_DISCO
        .iter()
        .map(|g| {
            let bytes = g
                .medios
                .iter()
                .map(|d| bytes_carpeta(&medios.join(d)))
                .chain(g.datos.iter().map(|d| bytes_carpeta(&datos.join(d))))
                .fold(0u64, u64::saturating_add);
            total = total.saturating_add(bytes);
            (g.id, g.etiqueta, bytes)
        })
        .collect();
    UsoDisco { grupos, total }
}
