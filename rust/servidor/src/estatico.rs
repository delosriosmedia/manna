//! Lo que no es una ruta (`serveStatic` de `server/core/router.js`): la interfaz de `MANNA_WEB` (`/control` es
//! `control.html`), las carpetas montadas (`/media/`…) y, si no hay nada, el 404 en JSON.
use crate::{
    http::{json, Ctx, HttpError, ENTRAR},
    App,
};
use axum::{
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use percent_encoding::percent_decode_str;
use serde_json::json as valor;
use std::path::Path;

pub async fn servir(State(app): State<App>, ctx: Ctx, metodo: Method, uri: Uri, cabeceras: HeaderMap) -> Response {
    let ruta = uri.path();
    if matches!(metodo, Method::GET | Method::HEAD) && !ruta.starts_with("/api/") {
        if let Ok(rel) = percent_decode_str(ruta).decode_utf8() {
            let montada = app.montada(&rel);
            let enviado = match montada {
                Some(_) if ctx.internet && ctx.sesion.is_none() => return HttpError::new(401, ENTRAR).into_response(),
                Some((dir, resto)) => enviar(&dir, &resto, &metodo, &cabeceras).await,
                None => {
                    let mut rel = if rel == "/" { "/index.html".into() } else { rel.into_owned() };
                    if Path::new(&rel).extension().is_none() {
                        rel.push_str(".html");
                    }
                    enviar(&app.web, &rel[1..], &metodo, &cabeceras).await
                }
            };
            if let Some(r) = enviado {
                return r;
            }
        }
    }
    // Una dirección de /api/ que no existe suele ser una interfaz más nueva que el servidor abierto.
    let error = if ruta.starts_with("/api/") { "Manna no reconoce esa orden. Si acabas de actualizarlo, reinícialo desde Ajustes." } else { "No encontrado." };
    let mut r = json(valor!({ "error": error }));
    *r.status_mut() = StatusCode::NOT_FOUND;
    r
}

/// Un archivo de dentro de `base`, nunca de fuera (ni con `..` ni por un enlace simbólico), con trozos (Range) y
/// las mismas cabeceras que Manna web: el borde lo resuelve. `None` si no está.
async fn enviar(base: &Path, rel: &str, metodo: &Method, cabeceras: &HeaderMap) -> Option<Response> {
    manna_borde::archivos::servir_carpeta(metodo, cabeceras, base, rel).await
}
