//! Archivos por trozos (`Range`), como `ctx.file`, `app.mount` y `serveFrom` de `server/core/router.js`.
//! Devuelven `None` si no hay nada que servir; quien llama decide el 404 (y su texto).
use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::Response,
};
use std::{
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

fn tipo(ruta: &Path) -> &'static str {
    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "vtt" => "text/vtt; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        // Chrome reproduce un .mov con H.264 si se le entrega como MP4.
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "3gp" => "video/3gpp",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

/// Lo que pide la cabecera `Range`.
#[derive(Debug, PartialEq, Eq)]
pub enum Rango {
    /// No pide un trozo: se envía entero.
    Entero,
    /// Desde el primer byte hasta el último, ambos incluidos.
    Trozo(u64, u64),
    /// Pide un trozo que no existe (416).
    Imposible,
}

/// Interpreta `bytes=0-499`, `bytes=500-` o `bytes=-500`, igual que `parseRange` de Manna web.
pub fn leer_rango(cabecera: Option<&str>, tamano: u64) -> Rango {
    let Some(pedido) = cabecera.map(str::trim).and_then(|c| c.strip_prefix("bytes=")) else { return Rango::Entero };
    let Some((a, b)) = pedido.split_once('-') else { return Rango::Entero };
    let digitos = |t: &str| t.bytes().all(|c| c.is_ascii_digit());
    if !digitos(a) || !digitos(b) || (a.is_empty() && b.is_empty()) {
        return Rango::Entero;
    }
    // Una cifra que no cabe en u64 es, en la práctica, «más allá del final».
    let numero = |t: &str| t.parse::<u64>().unwrap_or(u64::MAX);
    if a.is_empty() {
        let ultimos = numero(b);
        return if ultimos > 0 && tamano > 0 { Rango::Trozo(tamano.saturating_sub(ultimos), tamano - 1) } else { Rango::Imposible };
    }
    let inicio = numero(a);
    if inicio >= tamano {
        return Rango::Imposible;
    }
    let fin = if b.is_empty() { tamano - 1 } else { numero(b).min(tamano - 1) };
    if inicio <= fin { Rango::Trozo(inicio, fin) } else { Rango::Imposible }
}

fn texto(h: &HeaderMap, nombre: header::HeaderName) -> Option<&str> {
    h.get(nombre).and_then(|v| v.to_str().ok())
}

/// Responde con el archivo `archivo`: con saltos (206 y 416), sin reenviar lo que el navegador ya tiene (ETag, 304) y
/// solo la cabecera si es `HEAD`. `None` si no existe o no es un archivo.
pub async fn servir_archivo(metodo: &Method, cabeceras: &HeaderMap, archivo: &Path) -> Option<Response> {
    let meta = tokio::fs::metadata(archivo).await.ok().filter(|m| m.is_file())?;
    let tamano = meta.len();
    let ms = meta.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0);
    let etag = format!("\"{tamano:x}-{:x}\"", ms.round() as u64);
    let base = |estado: StatusCode| {
        Response::builder()
            .status(estado)
            .header(header::CONTENT_TYPE, tipo(archivo))
            .header(header::CACHE_CONTROL, "no-cache")
            .header("X-Content-Type-Options", "nosniff")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ETAG, HeaderValue::from_str(&etag).unwrap_or(HeaderValue::from_static("")))
    };
    let vacia = |r: axum::http::response::Builder| r.body(Body::empty()).ok();

    if texto(cabeceras, header::IF_NONE_MATCH) == Some(etag.as_str()) {
        return vacia(base(StatusCode::NOT_MODIFIED));
    }
    // Si el archivo cambió desde que el navegador pidió el primer trozo, se envía entero.
    let cambio = texto(cabeceras, header::IF_RANGE).is_some_and(|v| v != etag);
    let rango = if cambio { Rango::Entero } else { leer_rango(texto(cabeceras, header::RANGE), tamano) };
    let (estado, inicio, largo, cabecera) = match rango {
        Rango::Imposible => return vacia(base(StatusCode::RANGE_NOT_SATISFIABLE).header(header::CONTENT_RANGE, format!("bytes */{tamano}"))),
        Rango::Trozo(i, f) => (StatusCode::PARTIAL_CONTENT, i, f - i + 1, Some(format!("bytes {i}-{f}/{tamano}"))),
        Rango::Entero => (StatusCode::OK, 0, tamano, None),
    };
    let mut r = base(estado).header(header::CONTENT_LENGTH, largo);
    if let Some(c) = cabecera {
        r = r.header(header::CONTENT_RANGE, c);
    }
    if *metodo == Method::HEAD || largo == 0 {
        return vacia(r);
    }
    let mut f = tokio::fs::File::open(archivo).await.ok()?;
    f.seek(std::io::SeekFrom::Start(inicio)).await.ok()?;
    // Nunca más bytes de los anunciados: si el archivo creció entre la medida y la lectura, la respuesta sigue siendo válida.
    r.body(Body::from_stream(ReaderStream::new(f.take(largo)))).ok()
}

/// Sirve `relativa` (la parte de la dirección tras el prefijo, ya decodificada) dentro de `base`. Lo que quede fuera de
/// `base`, con `..` o por un enlace simbólico que lleve fuera, no se sirve (auditoría de la fase 9, cerrado en la 36).
pub async fn servir_carpeta(metodo: &Method, cabeceras: &HeaderMap, base: &Path, relativa: &str) -> Option<Response> {
    let archivo: PathBuf = base.join(relativa.trim_start_matches('/'));
    let real = tokio::fs::canonicalize(&archivo).await.ok()?;
    let raiz = tokio::fs::canonicalize(base).await.ok()?;
    if real == raiz || !real.starts_with(&raiz) {
        return None;
    }
    servir_archivo(metodo, cabeceras, &archivo).await
}
