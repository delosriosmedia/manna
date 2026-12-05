//! Lo que no es una ruta (`serveStatic` de `server/core/router.js`): la interfaz de `MANNA_WEB` (`/control` es
//! `control.html`), las carpetas montadas (`/media/`…) y, si no hay nada, el 404 en JSON.
use crate::{
    http::{json, Ctx, HttpError, ENTRAR},
    App,
};
use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use percent_encoding::percent_decode_str;
use serde_json::json as valor;
use std::{
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

const TIPOS: [(&str, &str); 31] = [
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("json", "application/json; charset=utf-8"),
    ("txt", "text/plain; charset=utf-8"),
    ("vtt", "text/vtt; charset=utf-8"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("ico", "image/x-icon"),
    ("woff2", "font/woff2"),
    ("pdf", "application/pdf"),
    ("wasm", "application/wasm"),
    // Chrome reproduce un .mov con H.264 si se le entrega como MP4.
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/mp4"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("3gp", "video/3gpp"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("flac", "audio/flac"),
];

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

/// Un archivo de dentro de `base`, nunca de fuera: ni con `..` ni por un enlace simbólico. `None` si no está.
// shortcut: entero y sin trozos (Range) ni compresión; los trozos son del borde (manna_borde), que aún no los ofrece.
async fn enviar(base: &Path, rel: &str, metodo: &Method, cabeceras: &HeaderMap) -> Option<Response> {
    let mut ruta = base.to_path_buf();
    for parte in Path::new(rel).components() {
        match parte {
            Component::Normal(p) => ruta.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let (base, real): (PathBuf, PathBuf) = (tokio::fs::canonicalize(base).await.ok()?, tokio::fs::canonicalize(&ruta).await.ok()?);
    let meta = tokio::fs::metadata(&real).await.ok()?;
    if !real.starts_with(&base) || !meta.is_file() {
        return None;
    }
    let ms = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
    let etiqueta = format!("\"{:x}-{:x}\"", meta.len(), ms);
    let extension = real.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let tipo = TIPOS.iter().find(|(e, _)| *e == extension).map_or("application/octet-stream", |(_, t)| t);
    let comunes = [
        (header::CONTENT_TYPE, tipo.to_string()),
        (header::CACHE_CONTROL, "no-cache".into()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        (header::ETAG, etiqueta.clone()),
    ];
    if cabeceras.get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == etiqueta.as_bytes()) {
        return Some((StatusCode::NOT_MODIFIED, comunes).into_response());
    }
    if metodo == Method::HEAD {
        return Some((comunes, [(header::CONTENT_LENGTH, meta.len().to_string())], Body::empty()).into_response());
    }
    let datos = tokio::fs::read(&real).await.ok()?;
    Some((comunes, datos).into_response())
}
