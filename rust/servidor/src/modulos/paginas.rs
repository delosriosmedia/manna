//! Módulo Páginas web (`server/modules/web/index.js`): presentaciones y juegos que viven en una dirección
//! (Canva, Google Slides, Genially, Kahoot) o en un archivo HTML guardado en `data/paginas/` y servido
//! encerrado (`sandbox`) con el puente de flechas. Aporta el espacio `web`, el tipo `web`, las órdenes
//! `web.add`, `web.rename` y `web.remove`, y las rutas `POST /api/web` y `GET /paginas/{id}`.
use crate::{
    ahora_ms,
    almacen::Almacen,
    azar_hex,
    http::{json, Ctx, HttpError},
    modulos::{orden, proyeccion, tipos::Tipo},
    programas::{ejecutar_hasta, FinLectura},
    texto_js,
    tiempo_real::parametro,
    usuarios::limpiar_nombre,
    verdadero, App,
};
use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use serde_json::{json as valor, Value};
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::HashMap,
    fs,
    net::Ipv4Addr,
    path::{Path as Ruta, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};
use tokio::io::AsyncWriteExt;
use tokio_stream::StreamExt;
use url::Url;

const LIMITE_ARCHIVO: u64 = 50 * 1024 * 1024;
const CABEZA_HTML: usize = 4096;
const SEGUNDOS_COMPROBAR: u64 = 10;
const TECLAS: [&str; 2] = ["ArrowLeft", "ArrowRight"];
// shortcut: se recuerdan las últimas pulsaciones; una pantalla que se abre tarde no repite las anteriores a estas.
const MAX_PULSACIONES: usize = 300;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

const DIRECCION_MALA: &str = "Escribe la dirección de la página, por ejemplo https://www.canva.com/…";
const SOLO_LOCAL: &str = "Una página del propio equipo o de la red de la iglesia solo se agrega desde el equipo principal.";
const SIN_RESPUESTA: &str = "No se pudo abrir esa dirección. Comprueba que está bien escrita y que el equipo principal tiene internet.";
const NO_ES_HTML: &str = "Ese archivo no es una página HTML.";
const NO_EXISTE: &str = "Esa página ya no está en la biblioteca.";
const YA_NO_ESTA: &str = "Esa página ya no está.";
const MUY_GRANDE: &str = "El archivo o la petición es demasiado grande.";

// Lo que se añade al final de cada archivo HTML: las flechas que manda Manna llegan a la página
// como si se pulsaran en ella (con keyCode, que es lo que miran muchas presentaciones).
const BRIDGE: &str = "\n<script>addEventListener('message',function(e){var d=e.data;if(e.source!==parent||!d||d.manna!=='tecla')return;var c={ArrowLeft:37,ArrowRight:39}[d.key];if(!c)return;['keydown','keyup'].forEach(function(t){var k=new KeyboardEvent(t,{key:d.key,code:d.key,bubbles:true,cancelable:true});try{Object.defineProperty(k,'keyCode',{get:function(){return c}});Object.defineProperty(k,'which',{get:function(){return c}})}catch(_){}(document.activeElement||document.body||document).dispatchEvent(k)})})</script>\n";

pub struct Paginas {
    guardado: Arc<Almacen>,
}

/// Respuesta HTTP reducida al estado y cabeceras del último bloque tras las redirecciones.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Respuesta {
    pub(crate) estado: u16,
    cabeceras: HashMap<String, String>,
}

impl Respuesta {
    fn cabecera(&self, nombre: &str) -> Option<&str> {
        self.cabeceras.get(&nombre.to_ascii_lowercase()).map(String::as_str)
    }
}

/// ¿Se deja mostrar dentro de otra página? Lo dicen sus cabeceras `X-Frame-Options` y `frame-ancestors`
/// (de `Content-Security-Policy`). Lo que una página impida con su propio JavaScript no se ve aquí.
pub fn framable<'a>(cabecera: impl Fn(&str) -> Option<&'a str>) -> bool {
    if cabecera("x-frame-options").is_some_and(|v| {
        let b = v.to_ascii_lowercase();
        b.contains("deny") || b.contains("sameorigin")
    }) {
        return false;
    }
    let Some(csp) = cabecera("content-security-policy") else { return true };
    const DIRECTIVA: &str = "frame-ancestors";
    for directiva in csp.split(';') {
        let limpia = directiva.trim_start();
        if limpia.get(..DIRECTIVA.len()).is_some_and(|p| p.eq_ignore_ascii_case(DIRECTIVA)) {
            return limpia[DIRECTIVA.len()..].split_whitespace().any(|tok| tok == "*");
        }
    }
    true
}

/// ¿Es del propio equipo o de la red local? Esas solo las agrega el equipo principal.
// shortcut: se mira la dirección escrita, no la IP a la que lleva su nombre; si hiciera falta, resolverla antes de pedirla.
pub fn es_pagina_local(direccion: &str) -> bool {
    let Ok(url) = Url::parse(direccion) else { return false };
    let Some(host) = url.host_str() else { return false };
    let host = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(host).to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host == "::1"
        || host.starts_with("fc")
        || host.starts_with("fd")
        || host.starts_with("fe80")
    {
        return true;
    }
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        let [a, b, _, _] = ip.octets();
        return a == 127 || a == 10 || a == 0 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168) || (a == 169 && b == 254);
    }
    false
}

fn tiene_esquema(s: &str) -> bool {
    s.split_once("://").is_some_and(|(esq, _)| !esq.is_empty() && esq.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// La dirección que escribe la persona, completa (`canva.com/…` → `https://canva.com/…`).
pub fn leer_direccion(texto: &Value) -> Result<String, HttpError> {
    let texto = texto_js(texto);
    let cruda = texto.trim();
    if cruda.is_empty() || cruda.encode_utf16().count() > 2000 {
        return Err(HttpError::new(400, DIRECCION_MALA));
    }
    let candidata = if tiene_esquema(cruda) { Cow::Borrowed(cruda) } else { Cow::Owned(format!("https://{cruda}")) };
    let Ok(url) = Url::parse(&candidata) else { return Err(HttpError::new(400, DIRECCION_MALA)) };
    let host = url.host_str().unwrap_or("");
    if !matches!(url.scheme(), "http" | "https") || (!host.contains('.') && host != "localhost") {
        return Err(HttpError::new(400, DIRECCION_MALA));
    }
    Ok(url.as_str().to_string())
}

fn es_espacio_latin1(b: u8) -> bool {
    b.is_ascii_whitespace() || b == 0x0b || b == 0xa0
}

fn es_palabra_ascii(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn empieza_con_palabra(slice: &[u8], palabra: &[u8]) -> bool {
    slice.get(..palabra.len()).is_some_and(|p| p.eq_ignore_ascii_case(palabra))
        && slice.get(palabra.len()).is_none_or(|&b| !es_palabra_ascii(b))
}

/// Se reconoce por su contenido: texto (sin bytes nulos) con alguna etiqueta de HTML al principio.
pub fn es_html(bytes: &[u8]) -> bool {
    const ETIQUETAS: [&[u8]; 10] = [b"html", b"head", b"body", b"meta", b"title", b"script", b"style", b"div", b"section", b"svg"];
    let inicio = &bytes[..bytes.len().min(CABEZA_HTML)];
    if inicio.contains(&0) {
        return false;
    }
    for (i, &b) in inicio.iter().enumerate() {
        if b != b'<' {
            continue;
        }
        let resto = &inicio[i + 1..];
        if resto.get(..b"!doctype".len()).is_some_and(|p| p.eq_ignore_ascii_case(b"!doctype")) {
            let tras = &resto[b"!doctype".len()..];
            let espacios = tras.iter().take_while(|&&c| es_espacio_latin1(c)).count();
            if espacios > 0 && empieza_con_palabra(&tras[espacios..], b"html") {
                return true;
            }
        }
        if ETIQUETAS.iter().any(|etq| empieza_con_palabra(resto, etq)) {
            return true;
        }
    }
    false
}

fn codigo_estado(linea: &str) -> Option<u16> {
    let mut partes = linea.strip_prefix("HTTP/")?.split_whitespace();
    let _version = partes.next()?;
    let codigo = partes.next()?;
    if codigo.len() != 3 || !codigo.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    codigo.parse::<u16>().ok().filter(|c| (100..=599).contains(c))
}

/// Lee el último bloque de cabeceras completo de la salida de `curl -D`, uniendo repetidas con `", "`.
pub(crate) fn parsear_cabeceras(texto: &str) -> Option<Respuesta> {
    let mut ultimo: Option<Respuesta> = None;
    let mut actual: Option<Respuesta> = None;
    for linea in texto.lines() {
        let linea = linea.strip_suffix('\r').unwrap_or(linea);
        if linea.is_empty() {
            if let Some(bloque) = actual.take() {
                // Las respuestas 1xx (como 100 Continue) son provisionales, no la respuesta final.
                if bloque.estado >= 200 {
                    ultimo = Some(bloque);
                }
            }
            continue;
        }
        let Some(bloque) = actual.as_mut() else {
            if let Some(estado) = codigo_estado(linea) {
                actual = Some(Respuesta { estado, cabeceras: HashMap::new() });
            }
            continue;
        };
        let Some((nombre, valor_cab)) = linea.split_once(':') else { continue };
        let clave = nombre.trim().to_ascii_lowercase();
        if clave.is_empty() {
            continue;
        }
        let valor_cab = valor_cab.trim();
        bloque
            .cabeceras
            .entry(clave)
            .and_modify(|prev| {
                prev.push_str(", ");
                prev.push_str(valor_cab);
            })
            .or_insert_with(|| valor_cab.to_string());
    }
    ultimo
}

const PREFIJO_HTTP: &[u8] = b"HTTP/";

fn buscar_fin_bloque(bloque: &[u8]) -> Option<usize> {
    for i in 0..bloque.len().saturating_sub(1) {
        if bloque[i..].starts_with(b"\r\n\r\n") {
            return Some(i + 4);
        }
        if bloque[i..].starts_with(b"\n\n") {
            return Some(i + 2);
        }
    }
    None
}

fn fin_cabeceras(bytes: &[u8]) -> usize {
    let mut pos = 0;
    while bytes[pos..].starts_with(PREFIJO_HTTP) {
        let Some(fin) = buscar_fin_bloque(&bytes[pos..]) else { break };
        pos += fin;
    }
    pos
}

fn separar_cabeceras(bytes: &[u8]) -> &[u8] {
    &bytes[..fin_cabeceras(bytes)]
}

/// ¿Llegó ya algún byte del cuerpo tras el último bloque completo de cabeceras `HTTP/…`?
fn hay_cuerpo(bytes: &[u8]) -> bool {
    let fin = fin_cabeceras(bytes);
    if fin == 0 {
        return false;
    }
    let resto = &bytes[fin..];
    // Un trozo parcial de «HTTP/» (como «HT» o «HTTP») o un bloque `HTTP/…` a medias pueden ser otra respuesta.
    !resto.is_empty() && !resto.starts_with(PREFIJO_HTTP) && !PREFIJO_HTTP.starts_with(resto)
}

/// Pide una dirección con `curl` (sin shell) y devuelve el último bloque de cabeceras completo,
/// cortando el proceso en cuanto empieza el cuerpo (como `fetch` en Manna web).
pub(crate) fn pedir(url: &str, segundos: u64) -> Option<Respuesta> {
    let mut orden = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    let max_time = segundos.to_string();
    orden
        .args([
            "-sS",
            "-L",
            "-N",
            "--max-redirs",
            "10",
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
            "--max-time",
            &max_time,
            "-A",
            USER_AGENT,
            "-D",
            "-",
            "--url",
        ])
        .arg(url);
    let (bytes, fin) = ejecutar_hasta(orden, Duration::from_secs(segundos + 5), hay_cuerpo).ok()?;
    let cabeceras = separar_cabeceras(&bytes);
    if cabeceras.is_empty() {
        return None;
    }
    let resp = parsear_cabeceras(&String::from_utf8_lossy(cabeceras))?;
    // Si curl no completó una redirección hasta su destino, no cuenta como respuesta.
    let redireccion = matches!(resp.estado, 301 | 302 | 303 | 307 | 308) && resp.cabecera("location").is_some();
    if matches!(fin, FinLectura::Termino { exito: false } | FinLectura::Tiempo) && redireccion {
        return None;
    }
    Some(resp)
}

fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn ruta_pagina(dir_paginas: &Ruta, id: &str) -> Option<PathBuf> {
    id_valido(id).then(|| dir_paginas.join(format!("{id}.html")))
}

fn borrar_en_paginas(dir_paginas: &Ruta, id: &str) {
    let Some(destino) = ruta_pagina(dir_paginas, id) else { return };
    let Ok(base_real) = fs::canonicalize(dir_paginas) else { return };
    let Some(padre) = destino.parent() else { return };
    let Ok(padre_real) = fs::canonicalize(padre) else { return };
    if padre_real.starts_with(&base_real) && fs::symlink_metadata(&destino).is_ok_and(|meta| meta.file_type().is_file()) {
        let _ = fs::remove_file(&destino);
    }
}

fn lista_mut(d: &mut Value) -> &mut Vec<Value> {
    let l = &mut d["pages"];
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

fn src(pagina: &Value) -> Value {
    if pagina["source"] == "file" {
        valor!(format!("/paginas/{}", texto_js(&pagina["id"])))
    } else {
        pagina["url"].clone()
    }
}

fn subtitulo(pagina: &Value) -> String {
    if pagina["source"] == "file" {
        return "Archivo HTML".into();
    }
    let host = pagina["url"].as_str().and_then(|u| Url::parse(u).ok()).and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    if verdadero(&pagina["framable"]) { host } else { format!("{host} · en su propia ventana") }
}

fn vista(pagina: &Value) -> Value {
    valor!({
        "id": pagina["id"],
        "name": pagina["name"],
        "source": pagina["source"],
        "url": src(pagina),
        "framable": pagina["framable"],
        "added": pagina["added"],
        "subtitle": subtitulo(pagina),
    })
}

impl Paginas {
    fn buscar(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| d["pages"].as_array()?.iter().find(|p| p["id"].as_str() == Some(id)).cloned())
    }

    fn publicar(&self, app: &App) {
        let mut lista = self.guardado.con(|d| d["pages"].as_array().cloned().unwrap_or_default());
        lista.sort_by_key(|p| Reverse(marca_ms(&p["added"])));
        let vistas: Vec<Value> = lista.iter().map(vista).collect();
        // `estado.poner` mezcla el primer nivel: `share` sigue en `null`.
        app.estado.poner("web", valor!({ "pages": vistas }));
    }

    /// Quita una página de la biblioteca, borra su archivo si vivía en `data/paginas/` y poda orden y proyección.
    pub fn quitar(&self, app: &App, id: &str) -> Result<(), HttpError> {
        let archivo = self.guardado.cambiar(|g| {
            let lista = lista_mut(g);
            let pos = lista.iter().position(|p| p["id"].as_str() == Some(id)).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            let quitar_archivo = if lista[pos]["source"] == "file" { lista[pos]["id"].as_str().map(String::from) } else { None };
            lista.remove(pos);
            Ok(quitar_archivo)
        })?;
        if let Some(id_archivo) = archivo {
            borrar_en_paginas(&app.datos.join("paginas"), &id_archivo);
        }
        self.publicar(app);
        orden::podar(app);
        proyeccion::podar(app);
        Ok(())
    }
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("paginas", valor!({ "pages": [] }));
    guardado.con(|d| {
        if !d["pages"].is_array() {
            d["pages"] = valor!([]);
        }
    });
    let p = Arc::new(Paginas { guardado });
    app.estado.registrar("web", valor!({ "pages": [], "share": null }));
    p.publicar(app);
    app.dar_servicio(p.clone());
    app.tipo("web", Arc::new(TipoPagina(p.clone())));

    let p_add = p.clone();
    app.accion("web.add", Some("web.edit"), move |app, ctx, d| {
        let p = p_add.clone();
        async move {
            let direccion = leer_direccion(&d["url"])?;
            if !ctx.local && es_pagina_local(&direccion) {
                return Err(HttpError::new(403, SOLO_LOCAL));
            }
            let dir_pedir = direccion.clone();
            let respuesta = tokio::task::spawn_blocking(move || pedir(&dir_pedir, SEGUNDOS_COMPROBAR))
                .await
                .map_err(HttpError::interno)?
                .ok_or_else(|| HttpError::new(502, SIN_RESPUESTA))?;
            // Una página que responde con error a Manna puede abrirse en un navegador: va en su propia ventana.
            let ok = (200..=299).contains(&respuesta.estado);
            let incrustable = ok && framable(|h| respuesta.cabecera(h));
            let limpio = limpiar_nombre(&d["name"], 80);
            let nombre = if limpio.is_empty() {
                let host = Url::parse(&direccion).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
                host.strip_prefix("www.").unwrap_or(&host).to_string()
            } else {
                limpio
            };
            let ficha = valor!({
                "id": azar_hex(6),
                "name": nombre,
                "source": "url",
                "url": direccion,
                "framable": incrustable,
                "added": ahora_ms(),
            });
            p.guardado.cambiar(|g| {
                lista_mut(g).push(ficha.clone());
                Ok::<_, HttpError>(())
            })?;
            p.publicar(&app);
            Ok(vista(&ficha))
        }
    });

    let p_ren = p.clone();
    app.accion("web.rename", Some("web.edit"), move |app, _, d| {
        let p = p_ren.clone();
        async move {
            let limpio = limpiar_nombre(&d["name"], 80);
            if limpio.is_empty() {
                return Err(HttpError::new(400, "Escribe un nombre."));
            }
            let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            p.guardado.cambiar(|g| {
                let pagina = lista_mut(g).iter_mut().find(|x| x["id"].as_str() == Some(id)).ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
                pagina["name"] = valor!(limpio);
                Ok(())
            })?;
            p.publicar(&app);
            proyeccion::refrescar(&app);
            Ok(Value::Null)
        }
    });

    app.accion("web.remove", Some("web.edit"), move |app, _, d| {
        let p = p.clone();
        async move {
            let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE))?;
            p.quitar(&app, id)?;
            Ok(Value::Null)
        }
    });

    Router::new()
        .route("/api/web", post(subir_pagina))
        .route("/paginas/{id}", get(servir_pagina))
}

// ---- Rutas HTTP ----

fn servicio(app: &App) -> Result<Arc<Paginas>, HttpError> {
    app.servicio::<Paginas>().ok_or_else(|| HttpError::interno("sin páginas"))
}

async fn escribir_html(req: Request, parcial: &Ruta) -> Result<Vec<u8>, HttpError> {
    let mut archivo = tokio::fs::File::create(parcial).await.map_err(HttpError::interno)?;
    let mut flujo = req.into_body().into_data_stream();
    let mut tamano = 0u64;
    let mut cabeza = Vec::new();
    while let Some(trozo) = flujo.next().await {
        let trozo = trozo.map_err(|_| HttpError::new(400, "La subida se interrumpió."))?;
        tamano = tamano.saturating_add(trozo.len() as u64);
        if tamano > LIMITE_ARCHIVO {
            return Err(HttpError::new(413, MUY_GRANDE));
        }
        if cabeza.len() < CABEZA_HTML {
            let falta = CABEZA_HTML - cabeza.len();
            cabeza.extend_from_slice(&trozo[..trozo.len().min(falta)]);
        }
        archivo.write_all(&trozo).await.map_err(HttpError::interno)?;
    }
    archivo.flush().await.map_err(HttpError::interno)?;
    if tamano == 0 {
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    Ok(cabeza)
}

async fn guardar_html(req: Request, dir_paginas: &Ruta, id: &str) -> Result<(), HttpError> {
    let largo = req.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if largo.is_some_and(|l| l > LIMITE_ARCHIVO) {
        return Err(HttpError::new(413, MUY_GRANDE));
    }
    let destino = ruta_pagina(dir_paginas, id).ok_or_else(|| HttpError::interno("identificador de página no válido"))?;
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    tokio::fs::create_dir_all(dir_paginas).await.map_err(HttpError::interno)?;
    let cabeza = match escribir_html(req, &parcial).await {
        Ok(c) => c,
        Err(e) => {
            let _ = tokio::fs::remove_file(&parcial).await;
            return Err(e);
        }
    };
    if !es_html(&cabeza) {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::new(415, NO_ES_HTML));
    }
    if let Err(e) = tokio::fs::rename(&parcial, &destino).await {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    Ok(())
}

async fn subir_pagina(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("web.edit"))?;
    let nombre_param = parametro(req.uri().query(), "name");
    let id = azar_hex(6);
    let dir_paginas = app.datos.join("paginas");
    guardar_html(req, &dir_paginas, &id).await?;
    let limpio = limpiar_nombre(&nombre_param.map_or(Value::Null, Value::String), 80);
    let nombre = if limpio.is_empty() { "Página".into() } else { limpio };
    let ficha = valor!({
        "id": id,
        "name": nombre,
        "source": "file",
        "url": null,
        "framable": true,
        "added": ahora_ms(),
    });
    let paginas = servicio(&app)?;
    paginas.guardado.cambiar(|g| {
        lista_mut(g).push(ficha.clone());
        Ok::<_, HttpError>(())
    })?;
    paginas.publicar(&app);
    Ok(json(vista(&ficha)))
}

async fn servir_pagina(State(app): State<App>, Path(id): Path<String>) -> Result<Response, HttpError> {
    let paginas = servicio(&app)?;
    let pagina = paginas.buscar(&id).filter(|p| p["source"] == "file").ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
    // La ruta se arma siempre con el id guardado, nunca con lo que llega en la dirección.
    let id_guardado = pagina["id"].as_str().ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
    let dir_paginas = app.datos.join("paginas");
    let ruta = ruta_pagina(&dir_paginas, id_guardado).ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
    let ruta_real = tokio::task::spawn_blocking(move || {
        let base = fs::canonicalize(&dir_paginas).ok()?;
        let real = fs::canonicalize(&ruta).ok()?;
        (real.starts_with(&base) && real.is_file()).then_some(real)
    })
    .await
    .map_err(HttpError::interno)?
    .ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
    let mut html = tokio::fs::read(&ruta_real).await.map_err(|_| HttpError::new(404, YA_NO_ESTA))?;
    // En UTF-8 aunque el archivo no lo diga: si no, el navegador lee las tildes como Windows-1252.
    html.extend_from_slice(BRIDGE.as_bytes());
    let cabeceras = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, "sandbox allow-scripts"),
        (header::CACHE_CONTROL, "no-cache"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok((StatusCode::OK, cabeceras, Body::from(html)).into_response())
}

// ---- Tipo proyectable `web` ----

struct TipoPagina(Arc<Paginas>);

impl Tipo for TipoPagina {
    fn etiqueta(&self) -> &'static str {
        "Página web"
    }

    fn capa(&self) -> bool {
        true
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let pagina = self.0.buscar(datos["id"].as_str()?)?;
        Some(valor!({ "title": pagina["name"], "subtitle": subtitulo(&pagina), "steps": 1, "data": { "id": pagina["id"] } }))
    }

    fn resolver(&self, datos: &Value, _paso: Option<i64>) -> Option<Value> {
        let pagina = self.0.buscar(datos["id"].as_str()?)?;
        let ventana = if verdadero(&pagina["framable"]) { Value::Null } else { pagina["url"].clone() };
        Some(valor!({ "id": pagina["id"], "title": pagina["name"], "url": src(&pagina), "file": pagina["source"] == "file", "window": ventana }))
    }

    fn en_vivo(&self, contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        if !(verdadero(&contenido["file"]) || verdadero(&contenido["window"])) {
            return None;
        }
        let presses = previo.and_then(|(e, _)| e.get("presses")).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| valor!([]));
        let count = previo.and_then(|(e, _)| e.get("count")).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| valor!(0));
        Some(valor!({ "presses": presses, "count": count }))
    }

    fn mandar(&self, estado: &Value, parche: &Value, contenido: &Value, _ahora: u64) -> Result<Value, HttpError> {
        let Some(tecla) = parche["key"].as_str().filter(|k| TECLAS.contains(k)) else {
            return Err(HttpError::new(400, "Esa página no se puede pasar desde aquí."));
        };
        if !(verdadero(&contenido["file"]) || verdadero(&contenido["window"])) {
            return Err(HttpError::new(400, "Esa página no se puede pasar desde aquí."));
        }
        let mut pulsaciones = estado["presses"].as_array().cloned().unwrap_or_default();
        pulsaciones.push(valor!(tecla));
        if pulsaciones.len() > MAX_PULSACIONES {
            pulsaciones.drain(..pulsaciones.len() - MAX_PULSACIONES);
        }
        let cuenta = estado["count"].as_u64().unwrap_or(0) + 1;
        Ok(valor!({ "presses": pulsaciones, "count": cuenta }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn framable_segun_cabeceras() {
        assert!(!framable(|h| (h == "x-frame-options").then_some("DENY")));
        assert!(!framable(|h| (h == "x-frame-options").then_some("SAMEORIGIN")));
        assert!(!framable(|h| (h == "content-security-policy").then_some("frame-ancestors 'none'")));
        assert!(framable(|h| (h == "content-security-policy").then_some("frame-ancestors *")));
        assert!(framable(|h| (h == "content-security-policy").then_some("default-src 'self'; frame-ancestors https://a.com *")));
        assert!(framable(|_| None::<&str>));
    }

    #[test]
    fn detecta_paginas_locales() {
        assert!(es_pagina_local("http://127.0.0.1/a"));
        assert!(es_pagina_local("http://10.0.0.5/a"));
        assert!(es_pagina_local("http://172.16.0.1/a"));
        assert!(es_pagina_local("http://172.31.255.254/a"));
        assert!(!es_pagina_local("http://172.32.0.1/a"));
        assert!(es_pagina_local("http://192.168.1.10/a"));
        assert!(es_pagina_local("http://169.254.1.2/a"));
        assert!(es_pagina_local("http://localhost:3000/"));
        assert!(es_pagina_local("http://algo.local/"));
        assert!(es_pagina_local("http://[::1]:8080/"));
        assert!(es_pagina_local("http://[fc00::1]/"));
        assert!(es_pagina_local("http://[fd12:3456::1]/"));
        assert!(es_pagina_local("http://[fe80::1]/"));
        assert!(!es_pagina_local("https://www.canva.com/design"));
    }

    #[test]
    fn lee_y_valida_direcciones() {
        assert_eq!(leer_direccion(&valor!("canva.com/x")).unwrap(), "https://canva.com/x");
        assert!(leer_direccion(&valor!("ftp://a.com")).is_err());
        assert!(leer_direccion(&valor!("esto no es una direccion")).is_err());
        let larga = format!("https://a.com/{}", "a".repeat(2001 - "https://a.com/".len()));
        assert_eq!(larga.len(), 2001);
        assert!(leer_direccion(&valor!(larga)).is_err());
    }

    #[test]
    fn reconoce_html() {
        assert!(!es_html(b"<!doctype html>\0<html></html>"));
        assert!(!es_html(b"solo texto plano sin etiquetas"));
        assert!(es_html(b"<!doctype html><html><body>Hola</body></html>"));
    }

    #[test]
    fn lee_ultimo_bloque_de_cabeceras() {
        let salida = concat!(
            "HTTP/1.1 301 Moved Permanently\r\n",
            "Location: https://ejemplo.com/fin\r\n",
            "X-Frame-Options: DENY\r\n",
            "\r\n",
            "HTTP/1.1 200 OK\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "X-Prueba: uno\r\n",
            "X-Prueba: dos\r\n",
            "\r\n",
        );
        let resp = parsear_cabeceras(salida).unwrap();
        assert_eq!(resp.estado, 200);
        assert_eq!(resp.cabecera("x-frame-options"), None);
        assert_eq!(resp.cabecera("content-type"), Some("text/html; charset=utf-8"));
        assert_eq!(resp.cabecera("x-prueba"), Some("uno, dos"));
        assert!(parsear_cabeceras("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n").is_none());
    }

    #[test]
    fn detecta_cuando_empieza_el_cuerpo() {
        let con_redireccion = concat!(
            "HTTP/1.1 301 Moved Permanently\r\n",
            "Location: https://ejemplo.com/fin\r\n",
            "\r\n",
            "HTTP/1.1 200 OK\r\n",
            "Content-Type: text/html\r\n",
            "\r\n",
            "<html",
        );
        assert!(hay_cuerpo(con_redireccion.as_bytes()));
        assert!(!hay_cuerpo(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n"));
        assert!(!hay_cuerpo(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\nHT"));
        assert!(!hay_cuerpo(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n"));
        assert!(hay_cuerpo(b"HTTP/1.1 200 OK\nContent-Type: text/html\n\n\n<html"));
    }

    #[test]
    fn separa_cabeceras_del_cuerpo() {
        let bloques = concat!(
            "HTTP/1.1 302 Found\r\n",
            "Location: https://ejemplo.com/final\r\n",
            "\r\n",
            "HTTP/1.1 200 OK\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "\r\n",
        );
        let salida = format!("{bloques}<html><body>\r\nHTTP/1.1 500 Error\r\nX-Frame-Options: DENY\r\n\r\n</body></html>");
        let solo = separar_cabeceras(salida.as_bytes());
        assert_eq!(solo, bloques.as_bytes());
        let resp = parsear_cabeceras(&String::from_utf8_lossy(solo)).unwrap();
        assert_eq!(resp.estado, 200);
        assert_eq!(resp.cabecera("x-frame-options"), None);
        assert_eq!(resp.cabecera("content-type"), Some("text/html; charset=utf-8"));
    }
}
