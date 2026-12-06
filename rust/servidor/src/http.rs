//! Lo común de cada petición (`server/core/router.js`): los errores con su mensaje en español, el contexto de quién
//! llama (el equipo principal, la red o internet, y su sesión), el cuerpo JSON y las dos puertas: una orden que no
//! viene de Manna no pasa, y desde internet sin sesión solo se entra.
use crate::{iguales, sesiones::{galleta, Sesion}, App};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, FromRequest, FromRequestParts, Request, State},
    http::{header, request::Parts, HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{json as valor, Value};
use std::{
    convert::Infallible,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};
use tokio_stream::StreamExt;

const ALGO_FALLO: &str = "Algo falló en Manna. Inténtalo de nuevo; si sigue pasando, reinicia Manna desde Ajustes.";
const MUY_GRANDE: &str = "El archivo o la petición es demasiado grande.";
pub const ENTRAR: &str = "Escribe el PIN de Manna para entrar.";
pub const BLOQUEADO: &str = "Este Manna no funciona mientras haya otro en la red: usa ese, o apágalo y pulsa «Volver a comprobar».";
const ABIERTO_BLOQUEADO: [&str; 3] = ["/api/session", "/api/events/sound", "/api/action"];
const LIMITE_JSON: usize = 1024 * 1024;
const TOPE_DESCARTE: usize = 64 * 1024 * 1024;
// Un túnel o un proxy abierto en este mismo equipo entrega desde 127.0.0.1 lo que llega de fuera, y lo marca así.
const REENVIADO: [&str; 6] = ["x-forwarded-for", "x-forwarded-proto", "forwarded", "x-real-ip", "cf-connecting-ip", "cf-ray"];
// Desde internet todo pide sesión, salvo la interfaz misma y lo necesario para entrar con el PIN.
const ABIERTO_DESDE_INTERNET: [&str; 2] = ["/api/session", "/api/ping"];

/// Un error con su estado HTTP y el mensaje que la interfaz muestra tal cual (`HttpError` de Manna web).
#[derive(Debug)]
pub struct HttpError(pub StatusCode, pub String);

impl HttpError {
    pub fn new(estado: u16, mensaje: impl Into<String>) -> HttpError {
        HttpError(StatusCode::from_u16(estado).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR), mensaje.into())
    }

    /// Un fallo que no es de quien pide: se apunta y se contesta el mensaje de siempre.
    pub fn interno(causa: impl std::fmt::Display) -> HttpError {
        eprintln!("Error al atender una petición: {causa}");
        HttpError(StatusCode::INTERNAL_SERVER_ERROR, ALGO_FALLO.into())
    }
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        let mut r = json_con(self.0, &valor!({ "error": self.1 }));
        // Lo que pasa del límite no se lee: se responde y se corta la conexión.
        if self.0 == StatusCode::PAYLOAD_TOO_LARGE {
            r.headers_mut().insert(header::CONNECTION, header::HeaderValue::from_static("close"));
        }
        r
    }
}

/// Una respuesta JSON como las de Manna web (`sendJson`).
pub fn json(v: Value) -> Response {
    json_con(StatusCode::OK, &v)
}

pub fn json_con(estado: StatusCode, v: &Value) -> Response {
    (estado, [(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], v.to_string()).into_response()
}

/// Quién llama (`ctx` de Manna web).
#[derive(Clone, Debug)]
pub struct Ctx {
    /// El equipo principal: llega desde este equipo, sin reenviar y con cabecera `Host` de Manna.
    pub local: bool,
    /// Llega reenviada por un túnel o un proxy.
    pub internet: bool,
    pub ip: String,
    pub sesion: Option<Sesion>,
    /// La ventana principal: el equipo, con la cookie de la clave de este arranque (sección 4 del plan).
    pub ventana: bool,
    pub https: bool,
}

impl Ctx {
    fn de(app: &App, cabeceras: &HeaderMap, remota: Option<IpAddr>) -> Ctx {
        let texto = |nombre: &str| cabeceras.get(nombre).and_then(|v| v.to_str().ok()).unwrap_or("").trim();
        let internet = REENVIADO.iter().any(|h| cabeceras.contains_key(*h));
        let remota = remota.map(|ip| ip.to_canonical());
        let mut hosts = cabeceras.get_all(header::HOST).iter();
        let host = match (hosts.next(), hosts.next()) {
            (Some(v), None) => v.to_str().unwrap_or(""),
            _ => "",
        };
        // Sin Host propio de Manna no cuenta como el equipo principal (defensa contra DNS rebinding).
        let local = !internet
            && matches!(remota, Some(ip) if ip == Ipv4Addr::LOCALHOST || ip == Ipv6Addr::LOCALHOST)
            && es_host_de_manna(host, &app.nombre_red, app.ips_locales.borrow().as_slice());
        // Lo que llega por el túnel viene de 127.0.0.1: para el bloqueo del PIN vale la dirección que dice Cloudflare.
        let ip = Some(texto("cf-connecting-ip")).filter(|ip| internet && !ip.is_empty()).map(String::from)
            .unwrap_or_else(|| remota.map(|ip| ip.to_string()).unwrap_or_default());
        let cookies = cabeceras.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).collect::<Vec<_>>().join("; ");
        let ventana = local && galleta(&cookies, "manna-arranque").is_some_and(|c| iguales(c.as_bytes(), app.clave_arranque.as_bytes()));
        Ctx { local, internet, ip, sesion: app.sesiones.de_cookie(&cookies), ventana, https: texto("x-forwarded-proto") == "https" }
    }

    /// Lanza 401 sin sesión y 403 si su función no tiene ese permiso.
    pub fn exigir(&self, permiso: Option<&str>) -> Result<(), HttpError> {
        match (permiso, &self.sesion) {
            (None, _) => Ok(()),
            (Some(p), Some(s)) if s.puede(p) => Ok(()),
            (_, s) => Err(HttpError::new(if s.is_some() { 403 } else { 401 }, "Esta función no tiene permiso para hacer eso.")),
        }
    }
}

impl FromRequestParts<App> for Ctx {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Ctx, Infallible> {
        if let Some(ctx) = parts.extensions.get::<Ctx>() {
            return Ok(ctx.clone());
        }
        Ok(Ctx::de(app, &parts.headers, parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip())))
    }
}

/// La primera puerta, para todo: una página de otro sitio (también de otro puerto: «same-site»), o una encerrada de
/// las que sirve Manna (origen «null»), no da órdenes. Deja hecho el contexto de la petición.
pub async fn contexto(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let lee = matches!(*req.method(), Method::GET | Method::HEAD);
    let h = req.headers();
    let ajena = h.get(header::ORIGIN).is_some_and(|o| o == "null") || h.get("sec-fetch-site").is_some_and(|s| s == "cross-site" || s == "same-site");
    if !lee && ajena {
        return HttpError::new(403, "Esa orden no viene de Manna.").into_response();
    }
    if !lee && !ABIERTO_BLOQUEADO.contains(&req.uri().path()) && app.esta_bloqueado() {
        return HttpError::new(409, BLOQUEADO).into_response();
    }
    let remota = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
    let ctx = Ctx::de(&app, req.headers(), remota);
    req.extensions_mut().insert(ctx);
    next.run(req).await
}

/// La segunda, solo para las rutas: desde internet sin sesión, solo entrar.
pub async fn con_sesion_desde_internet(ctx: Ctx, req: Request, next: Next) -> Response {
    if ctx.internet && ctx.sesion.is_none() && !ABIERTO_DESDE_INTERNET.contains(&req.uri().path()) {
        return HttpError::new(401, ENTRAR).into_response();
    }
    next.run(req).await
}

/// El cuerpo de una orden: JSON de hasta 1 MB (`ctx.json()`). Vacío es `{}`.
pub struct Cuerpo(pub Value);

impl FromRequest<App> for Cuerpo {
    type Rejection = HttpError;

    async fn from_request(req: Request, _: &App) -> Result<Cuerpo, HttpError> {
        let tipo = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
        if !tipo.starts_with("application/json") {
            return Err(HttpError::new(415, "Se esperaba JSON."));
        }
        let bytes = leer(req, LIMITE_JSON).await?;
        if bytes.is_empty() {
            return Ok(Cuerpo(valor!({})));
        }
        serde_json::from_slice(&bytes).map(Cuerpo).map_err(|_| HttpError::new(400, "JSON no válido."))
    }
}

/// Un cuerpo pequeño, en memoria (`ctx.raw`). Lo que dice de entrada que pasa del límite no se lee.
pub async fn leer(req: Request, limite: usize) -> Result<Bytes, HttpError> {
    let largo = req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if largo.is_some_and(|l| l > limite as u64) {
        // No se guarda, pero se deja llegar (con tope): cortada antes, el navegador no recibía el aviso, solo «se cerró
        // la conexión».
        let mut resto = req.into_body().into_data_stream();
        tokio::spawn(tokio::time::timeout(Duration::from_secs(30), async move {
            let mut llegado = 0;
            while let Some(Ok(trozo)) = resto.next().await {
                llegado += trozo.len();
                if llegado > TOPE_DESCARTE {
                    break;
                }
            }
        }));
        return Err(HttpError::new(413, MUY_GRANDE));
    }
    axum::body::to_bytes(req.into_body(), limite).await.map_err(|_| HttpError::new(413, MUY_GRANDE))
}

/// ¿Es esta cabecera `Host` una dirección propia de Manna? (sección 5, regla 3).
pub fn es_host_de_manna(host: &str, nombre_red: &str, ips: &[Ipv4Addr]) -> bool {
    let h = host.trim();
    if h.is_empty() {
        return false;
    }
    if let Some(resto) = h.strip_prefix('[') {
        let Some((ipv6, cola)) = resto.split_once(']') else {
            return false;
        };
        let puerto_ok = cola.is_empty() || cola.strip_prefix(':').is_some_and(puerto_valido);
        return puerto_ok && ipv6.parse::<Ipv6Addr>() == Ok(Ipv6Addr::LOCALHOST);
    }
    let nombre = match h.split_once(':') {
        Some((n, p)) if puerto_valido(p) => n,
        Some(_) => return false,
        None => h,
    };
    if let Ok(ip) = nombre.parse::<Ipv4Addr>() {
        return ip == Ipv4Addr::LOCALHOST || ips.contains(&ip);
    }
    let dominio = nombre.strip_suffix('.').unwrap_or(nombre);
    dominio.eq_ignore_ascii_case("localhost") || es_nombre_mdns(dominio, nombre_red)
}

fn puerto_valido(p: &str) -> bool {
    !p.is_empty() && p.as_bytes().iter().all(u8::is_ascii_digit) && p.parse::<u16>().is_ok()
}

fn es_nombre_mdns(dominio: &str, nombre_red: &str) -> bool {
    if nombre_red.is_empty() {
        return false;
    }
    let Some(corte) = dominio.len().checked_sub(".local".len()) else {
        return false;
    };
    let (Some(etiqueta), Some(sufijo)) = (dominio.get(..corte), dominio.get(corte..)) else {
        return false;
    };
    if !sufijo.eq_ignore_ascii_case(".local") {
        return false;
    }
    if etiqueta.eq_ignore_ascii_case(nombre_red) {
        return true;
    }
    // Sufijos de desempate mDNS: `<nombre>-2.local` … `<nombre>-5.local` (`MAX_SUFIJO` de `mdns.rs`).
    etiqueta.get(..nombre_red.len()).is_some_and(|p| p.eq_ignore_ascii_case(nombre_red))
        && matches!(etiqueta.get(nombre_red.len()..), Some("-2" | "-3" | "-4" | "-5"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_host_de_manna() {
        let ips = [Ipv4Addr::new(192, 168, 1, 10), Ipv4Addr::new(10, 0, 0, 5)];

        for valido in [
            "127.0.0.1",
            "127.0.0.1:8000",
            "localhost",
            "LOCALHOST",
            "LocalHost:80",
            "localhost.",
            "[::1]",
            "[::1]:8000",
            "[0:0:0:0:0:0:0:1]:80",
            "manna.local",
            "MANNA.LOCAL",
            "manna.local:8000",
            "manna.local.",
            "manna.local.:8000",
            "manna-2.local",
            "manna-3.local:8000",
            "MANNA-4.LOCAL.",
            "manna-5.local",
            "192.168.1.10",
            "192.168.1.10:8000",
            "10.0.0.5",
        ] {
            assert!(es_host_de_manna(valido, "manna", &ips), "debía aceptar {valido}");
        }

        // Con otro MANNA_NAME, solo vale ese nombre y sus sufijos.
        assert!(es_host_de_manna("iglesia.local:8000", "iglesia", &ips));
        assert!(es_host_de_manna("IGLESIA-2.LOCAL.", "iglesia", &ips));
        assert!(!es_host_de_manna("manna.local", "iglesia", &ips));

        for rechazado in [
            "",
            "   ",
            "otro.ejemplo",
            "otro.ejemplo:8000",
            "otro.local",
            "sub.manna.local",
            "xmanna.local",
            ".local",
            "manna.local..",
            "manna-1.local",
            "manna-6.local",
            "manna-20.local",
            "::1",
            "[::1",
            "[::2]",
            "[::1]:abc",
            "[::1]:",
            "127.0.0.2",
            "192.168.1.99",
            "192.168.1.10.",
            "127.0.0.1:",
            "127.0.0.1:abc",
            "127.0.0.1:+80",
            "127.0.0.1:99999",
            "localhost:80:80",
        ] {
            assert!(!es_host_de_manna(rechazado, "manna", &ips), "debía rechazar {rechazado}");
        }
    }
}
