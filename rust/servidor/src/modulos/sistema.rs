//! El módulo de sistema (`server/modules/system/index.js`), en lo que toca al núcleo: entrar (`/api/session`),
//! `/api/ping`, las direcciones de antes, apagar, reiniciar y la carpeta de contenido. Las direcciones de la red, el
//! nombre `manna.local` y el QR son del borde.
use crate::{
    funciones::FUNCIONES,
    http::{json, Ctx, Cuerpo, HttpError},
    red::{self, Revisor},
    verdadero, App, Fin, VERSION,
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
    app.accion("system.shutdown", Some("system.admin"), |app, ctx, _| async move {
        desde_la_ventana(&ctx, "apagar")?;
        app.terminar(Fin::Apagar);
        Ok(Value::Null)
    });
    // Cierra y vuelve a abrir con el programa que haya en disco: termina una actualización hecha con Manna abierto.
    app.accion("system.restart", Some("system.admin"), |app, ctx, _| async move {
        desde_la_ventana(&ctx, "reiniciar")?;
        app.terminar(Fin::Reiniciar);
        Ok(Value::Null)
    });
    app.accion("system.contentSet", Some("system.admin"), |app, ctx, datos| async move {
        if !ctx.local {
            return Err(HttpError::new(403, "Cambiar la carpeta de contenido solo se puede desde el equipo principal."));
        }
        usar_contenido(&app, &datos["dir"])?;
        Ok(contenido(&app))
    });

    let mut rutas = Router::new().route("/api/session", get(sesion).post(entrar)).route("/api/ping", get(ping));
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
