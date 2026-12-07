//! El módulo de sistema (`server/modules/system/index.js`), en lo que toca al núcleo: entrar (`/api/session`),
//! `/api/ping`, las direcciones de antes, apagar, reiniciar y la carpeta de contenido. Las direcciones de la red, el
//! nombre `manna.local` y el QR son del borde.
use crate::{
    funciones::FUNCIONES,
    http::{json, Ctx, Cuerpo, HttpError},
    red::{self, Revisor},
    activa, texto_js, verdadero, App, Fin, VERSION,
};
use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::Response,
    routing::get,
    Router,
};
use serde_json::{json as valor, Value};
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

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
    // La ventana del sistema para elegir la carpeta: si la elegida no lo parece pero tiene una «Contenido» dentro, se propone esa.
    app.accion("system.contentPick", Some("system.admin"), |app, ctx, _| async move {
        if !ctx.local {
            return Err(HttpError::new(403, "Elegir la carpeta de contenido solo se puede desde el equipo principal."));
        }
        let actual = app.contenido.borrow().dir.to_string_lossy().into_owned();
        let Some(mut dir) = elegir_carpeta(actual, MENSAJE_CONTENIDO).await? else { return Ok(valor!({ "dir": null })) };
        if !parece_contenido(Path::new(&dir)) && parece_contenido(&Path::new(&dir).join("Contenido")) {
            dir = Path::new(&dir).join("Contenido").to_string_lossy().into_owned();
        }
        Ok(valor!({ "looks": parece_contenido(Path::new(&dir)), "dir": dir }))
    });
    app.accion("system.contentOpen", Some("system.admin"), |app, ctx, _| async move {
        if !ctx.local {
            return Err(HttpError::new(403, "Abrir la carpeta de contenido solo se puede desde el equipo principal."));
        }
        let dir = app.contenido.borrow().dir.clone();
        if !dir.exists() {
            return Err(HttpError::new(404, "No se encuentra la carpeta de contenido."));
        }
        abrir_carpeta(&dir);
        Ok(Value::Null)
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

/// ¿Parece una carpeta de contenido? Tiene alguna de sus tres carpetas.
fn parece_contenido(dir: &Path) -> bool {
    ["Biblias", "Himnario", "Medios"].iter().any(|n| dir.join(n).exists())
}

// Los guiones son los de Manna web (`server/modules/system/contenido.js`), letra por letra.
const MENSAJE_CONTENIDO: &str = "Elige la carpeta de contenido de tu iglesia (con Biblias, Himnario y Medios)";
const GUION_MAC: &str = r#"on run argv
  activate
  try
    return POSIX path of (choose folder with prompt (item 2 of argv) default location (POSIX file (item 1 of argv)))
  on error number -128
    return ""
  end try
end run"#;
const GUION_WIN: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$owner = New-Object System.Windows.Forms.Form -Property @{ TopMost = $true; ShowInTaskbar = $false }
$dialog = New-Object System.Windows.Forms.FolderBrowserDialog
$dialog.Description = $env:MANNA_CARPETA_MENSAJE
$dialog.ShowNewFolderButton = $true
if ($env:MANNA_CARPETA_ACTUAL -and (Test-Path -LiteralPath $env:MANNA_CARPETA_ACTUAL)) { $dialog.SelectedPath = $env:MANNA_CARPETA_ACTUAL }
if ($dialog.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $dialog.SelectedPath }
$owner.Dispose()
"#;

/// Programa, argumentos y variables de entorno que abren esa ventana en cada sistema; `None` si no hay ventana.
type Plan = (&'static str, Vec<String>, Vec<(&'static str, String)>);

fn plan_elegir(actual: &str, mensaje: &str, sistema: &str) -> Option<Plan> {
    match sistema {
        "macos" => Some(("osascript", vec!["-e".into(), GUION_MAC.into(), actual.into(), mensaje.into()], vec![])),
        "windows" => {
            // PowerShell recibe el guion en base64 de UTF-16: así no hay comillas que escapar.
            let utf16: Vec<u8> = GUION_WIN.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let args = ["-STA", "-NoProfile", "-NonInteractive", "-EncodedCommand"].map(String::from).into_iter().chain([base64(&utf16)]).collect();
            Some(("powershell.exe", args, vec![("MANNA_CARPETA_ACTUAL", actual.into()), ("MANNA_CARPETA_MENSAJE", mensaje.into())]))
        }
        _ => None,
    }
}

/// Base64 con relleno (no hay otra cosa en el servidor que lo necesite, y no se añade una dependencia por esto).
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|c| {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        (0..4).map(move |i| if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

/// Lo que escribió la ventana: la ruta sin su separador final (o `None` si se cerró sin elegir).
fn carpeta_elegida(salida: &str) -> Option<String> {
    let t = salida.replace('\r', "");
    let t = t.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let sin = t.trim_end_matches(['/', '\\']);
    (!t.is_empty()).then(|| if sin.is_empty() { t } else { sin }.to_string())
}

/// Una sola ventana para elegir carpeta a la vez, para todo el que la use: sin esto, cada clic abre otra.
struct VentanaAbierta;

static ELIGIENDO: AtomicBool = AtomicBool::new(false);

impl Drop for VentanaAbierta {
    fn drop(&mut self) {
        ELIGIENDO.store(false, Ordering::SeqCst);
    }
}

fn reservar_ventana() -> Result<VentanaAbierta, HttpError> {
    if ELIGIENDO.swap(true, Ordering::SeqCst) {
        return Err(HttpError::new(409, "Ya hay una ventana abierta para elegir la carpeta."));
    }
    Ok(VentanaAbierta)
}

/// Abre la ventana del sistema y espera a que se cierre. `MANNA_CARPETA_PRUEBA` (solo pruebas): la ruta que «elige» la
/// persona, sin abrir ninguna ventana. `mensaje` es lo que dice la ventana. También la usa el explorador (`archivos.favoritoElegir`).
pub(crate) async fn elegir_carpeta(actual: String, mensaje: &'static str) -> Result<Option<String>, HttpError> {
    // La guarda viaja con el trabajo, no con esta petición: si se cancela o se recarga, la ventana sigue abierta y sigue
    // contando como abierta hasta que se cierre de verdad.
    let ventana = reservar_ventana()?;
    if let Some(ruta) = std::env::var("MANNA_CARPETA_PRUEBA").ok().filter(|r| !r.is_empty()) {
        // `MANNA_CARPETA_PRUEBA_DEMORA` (ms, solo pruebas): la persona tarda en elegir.
        let demora = std::env::var("MANNA_CARPETA_PRUEBA_DEMORA").ok().and_then(|d| d.parse().ok()).unwrap_or(0);
        return tokio::task::spawn_blocking(move || {
            let _ventana = ventana;
            std::thread::sleep(Duration::from_millis(demora));
            Some(ruta)
        })
        .await
        .map_err(HttpError::interno);
    }
    let (programa, args, entorno) = plan_elegir(&actual, mensaje, std::env::consts::OS)
        .ok_or_else(|| HttpError::new(501, "En este equipo no se puede abrir la ventana para elegir carpetas."))?;
    let salida = tokio::task::spawn_blocking(move || {
        let _ventana = ventana;
        let mut orden = Command::new(programa);
        orden.args(args).envs(entorno).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut orden, 0x0800_0000); // CREATE_NO_WINDOW
        let mut hijo = orden.spawn().map_err(|e| e.to_string())?;
        // Sin límite de tiempo corto: la persona puede tardar en encontrar su carpeta.
        let limite = Instant::now() + Duration::from_secs(600);
        let estado = loop {
            match hijo.try_wait().map_err(|e| e.to_string())? {
                Some(estado) => break estado,
                None if Instant::now() < limite => std::thread::sleep(Duration::from_millis(100)),
                None => {
                    let _ = hijo.kill();
                    let _ = hijo.wait();
                    return Err("tardó más de 10 minutos".to_string());
                }
            }
        };
        let (mut salida, mut error) = (Vec::new(), Vec::new());
        if let Some(mut s) = hijo.stdout.take() { let _ = s.read_to_end(&mut salida); }
        if let Some(mut s) = hijo.stderr.take() { let _ = s.read_to_end(&mut error); }
        if estado.success() { Ok(String::from_utf8_lossy(&salida).into_owned()) } else { Err(String::from_utf8_lossy(&error).trim().chars().take(300).collect()) }
    })
    .await
    .map_err(HttpError::interno)?
    .map_err(|e| {
        eprintln!("No se pudo abrir la ventana para elegir la carpeta: {e}");
        HttpError::new(500, "No se pudo abrir la ventana para elegir la carpeta.")
    })?;
    Ok(carpeta_elegida(&salida))
}

/// La abre en el Explorador o el Finder. No en las pruebas (`MANNA_NO_OPEN`), como el navegador.
fn abrir_carpeta(dir: &Path) {
    if activa("MANNA_NO_OPEN") {
        return;
    }
    let programa = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    match Command::new(programa).arg(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        // Se espera aparte, para no dejar un proceso a medio cerrar.
        Ok(mut hijo) => {
            let _ = std::thread::spawn(move || hijo.wait());
        }
        Err(e) => eprintln!("No se pudo abrir la carpeta de contenido: {e}"),
    }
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn base64_con_y_sin_relleno() {
        assert_eq!(["", "M", "Ma", "Man", "Many"].map(|t| base64(t.as_bytes())), ["", "TQ==", "TWE=", "TWFu", "TWFueQ=="]);
    }

    #[test]
    fn la_orden_de_elegir_carpeta_en_cada_sistema() {
        let (programa, args, entorno) = plan_elegir("/Users/ana/Contenido", "Elige", "macos").unwrap();
        assert_eq!((programa, args.len(), args[0].as_str(), args[2].as_str(), args[3].as_str()), ("osascript", 4, "-e", "/Users/ana/Contenido", "Elige"));
        assert!(entorno.is_empty());
        let (programa, args, entorno) = plan_elegir("C:\\Iglesia", "Elige", "windows").unwrap();
        assert_eq!(programa, "powershell.exe");
        assert_eq!(args[..4], ["-STA", "-NoProfile", "-NonInteractive", "-EncodedCommand"]);
        // El guion empieza por un salto de línea y «Add-Type», en UTF-16 y base64.
        assert!(args[4].starts_with("CgBBAGQAZAAt"), "{}", args[4]);
        assert_eq!(entorno, [("MANNA_CARPETA_ACTUAL", "C:\\Iglesia".to_string()), ("MANNA_CARPETA_MENSAJE", "Elige".to_string())]);
        assert!(plan_elegir("/x", "Elige", "linux").is_none());
    }

    #[test]
    fn solo_una_ventana_de_elegir_a_la_vez() {
        let primera = reservar_ventana().unwrap();
        let e = reservar_ventana().err().unwrap();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (409, "Ya hay una ventana abierta para elegir la carpeta."));
        drop(primera);
        assert!(reservar_ventana().is_ok(), "al cerrarse la primera se puede abrir otra");
    }

    #[test]
    fn la_carpeta_elegida_sale_sin_separador_final() {
        assert_eq!(carpeta_elegida("/Users/ana/Iglesia/\n").as_deref(), Some("/Users/ana/Iglesia"));
        assert_eq!(carpeta_elegida("\u{feff}C:\\Iglesia\\\r\n").as_deref(), Some("C:\\Iglesia"));
        assert_eq!(carpeta_elegida("/\n").as_deref(), Some("/"));
        assert_eq!(carpeta_elegida("  \r\n"), None);
    }
}
