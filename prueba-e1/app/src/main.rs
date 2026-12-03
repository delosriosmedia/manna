// App de prueba de la fase E1 de Manna rust (docs/plan-escritorio-rust.md, secciones 5, 7 y 13). Desechable.
// Una ventana con una tira arriba y, debajo, o el control de Manna web (andamio) o el navegador, que ocupa todo
// (decisión 86): pestañas que se quedan vivas y ocultas, una página de inicio con las más usadas y las favoritas, y
// la pestaña de delante se puede compartir en la proyección. La proyección va en la segunda pantalla si existe.
// Con quien la prueba habla por la consola: escribe «E1 <marca> ms=<desde el arranque> …» y acepta órdenes
// («cerrar», «tamano <ancho> <alto>», «medir», «cuadros», «modo <control|navegador|alternar>», «clic <botón>»,
// «tecla», «pestana <dirección>», «abrir <dirección>», «orden <lo de orden.invalid>», «recargar <vista>»).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod compartir;

use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::BufRead,
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, PageLoadPayload, WebviewBuilder, WebviewWindowBuilder},
    window::WindowBuilder,
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Rect, Url, WebviewUrl, WindowEvent,
};

// La tira de arriba: una fila con el control; dos con el navegador (pestañas, y dirección con los mandos de Manna).
const TIRA_CONTROL: f64 = 38.0;
const TIRA_NAVEGADOR: f64 = 76.0;
// El perfil de las pestañas, aparte del de la interfaz (sección 5): siempre el mismo, para que la sesión quede.
const PERFIL: [u8; 16] = *b"manna-e1-pestana";
// Solo para la prueba de WhatsApp Web en Mac (sección 5): WKWebView no se presenta como Safari.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
// Marca «control usable» con el mismo criterio que la prueba en Chrome: ya hay botones en el dock.
const USABLE: &str = "if (location.hostname === '127.0.0.1') { const t = setInterval(() => { if (document.querySelector('.dock-item')) { clearInterval(t); location.href = 'https://medida.invalid/control_usable'; } }, 10); }";
const TIRA: &str = include_str!("../ui/tira.js");
// En la app no hay pestaña que cerrar: el aviso «¿Salir del sitio?» del control de Manna web sobra. WebView2 lo
// muestra (al reiniciarse Manna web, el control se recarga); WKWebView no. Se ignora sin tocar web/.
const SIN_AVISO: &str = "{ const a = EventTarget.prototype.addEventListener; EventTarget.prototype.addEventListener = function (t, ...r) { if (t === 'beforeunload' && this === window) return; return a.call(this, t, ...r); }; }";
#[cfg(target_os = "macos")]
const INICIO: &str = "tauri://localhost/inicio.html";
#[cfg(not(target_os = "macos"))]
const INICIO: &str = "http://tauri.localhost/inicio.html";

static T0: OnceLock<Instant> = OnceLock::new();
static CONF: OnceLock<Conf> = OnceLock::new();
static NAVEGADOR: AtomicBool = AtomicBool::new(false);
static COMPARTIENDO: AtomicBool = AtomicBool::new(false);
static MEDIR_TAPADA: AtomicBool = AtomicBool::new(false); // --medir-tapada, solo para medir
static COMPARTIDA_VISIBLE: AtomicBool = AtomicBool::new(false); // false con Negro o Solo fondo
static EMERGENTES: AtomicUsize = AtomicUsize::new(0);
static PESTANAS: Mutex<Pestanas> = Mutex::new(Pestanas { lista: Vec::new(), activa: 0, siguiente: 0 });
// Las páginas más usadas y las favoritas: navegador.json en los datos de la app de prueba.
static GUARDADO: Mutex<Option<(PathBuf, Value)>> = Mutex::new(None);
// Adónde va cada descarga (en Mac, el aviso de que terminó llega sin la ruta).
static DESCARGAS: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

struct Conf {
    puerto: u16,
    descargas: PathBuf,
    ua_safari: bool,
}

struct Pestana {
    etiqueta: String,
    titulo: String,
    url: String,
}

struct Pestanas {
    lista: Vec<Pestana>,
    activa: usize,
    siguiente: usize,
}

// Manna web por su vigilante (server/core/vigia.js): cuando esta app muere, de cualquier forma, se corta la
// tubería y el vigilante apaga el servidor. Se guarda para que la tubería siga abierta mientras viva la app.
struct Andamio(#[allow(dead_code)] Mutex<Child>);

fn marca(nombre: &str, extra: &str) {
    println!("E1 {nombre} ms={} {extra}", T0.get().unwrap().elapsed().as_millis());
}

// Canal de medida sin órdenes nativas (regla 1 de la sección 5): la página navega a medida.invalid y se cancela.
fn medida(u: &Url) -> bool {
    if u.host_str() != Some("medida.invalid") {
        return true;
    }
    marca(u.path().trim_start_matches('/'), u.query().unwrap_or(""));
    false
}

fn cargada(wv: tauri::Webview, p: PageLoadPayload<'_>) {
    if p.event() == PageLoadEvent::Finished {
        marca("cargada", &format!("vista={} url={}", wv.label(), p.url()));
    }
}

fn cargada_ventana(w: tauri::WebviewWindow, p: PageLoadPayload<'_>) {
    cargada(w.as_ref().clone(), p)
}

fn principal(app: &AppHandle) -> Option<tauri::Window> {
    app.get_window("principal")
}

fn activa(app: &AppHandle) -> Option<tauri::Webview> {
    let p = PESTANAS.lock().unwrap();
    p.lista.get(p.activa).and_then(|t| app.get_webview(&t.etiqueta))
}

fn alto_tira() -> f64 {
    if NAVEGADOR.load(Ordering::Relaxed) { TIRA_NAVEGADOR } else { TIRA_CONTROL }
}

// Todo ocupa el ancho entero; debajo de la tira se ve el control o la pestaña de delante, y lo demás se oculta vivo.
// En píxeles físicos: en Windows, wry convierte los lógicos con la escala de la vista hija, no con la de la ventana,
// y con la escala de Leidy (más del 100 %) las vistas quedaban chicas, con franjas a la derecha y abajo.
fn acomodar(w: &tauri::Window) {
    let (Ok(f), Ok(s)) = (w.scale_factor(), w.inner_size()) else { return };
    let tira = (alto_tira() * f).round() as u32;
    marca("acomodar", &format!("{}x{} escala={f}", s.width, s.height));
    let navegador = NAVEGADOR.load(Ordering::Relaxed);
    let delante = {
        let p = PESTANAS.lock().unwrap();
        p.lista.get(p.activa).map(|t| t.etiqueta.clone())
    };
    for v in w.webviews() {
        let (y, alto) = if v.label() == "tira" { (0, tira) } else { (tira, s.height.saturating_sub(tira)) };
        let _ = v.set_bounds(Rect { position: PhysicalPosition::new(0, y as i32).into(), size: PhysicalSize::new(s.width, alto).into() });
        let visible = match v.label() {
            "tira" => true,
            "control" => !navegador,
            l => navegador && Some(l) == delante.as_deref(),
        };
        let _ = if visible { v.show() } else { v.hide() };
    }
    #[cfg(target_os = "macos")]
    if COMPARTIENDO.load(Ordering::Relaxed) {
        compartir_mac(w.app_handle());
    }
}

// La tira recibe el modo, las pestañas y la dirección de la de delante.
fn publicar(app: &AppHandle) {
    let Some(tira) = app.get_webview("tira") else { return };
    let estado = {
        let p = PESTANAS.lock().unwrap();
        let lista: Vec<Value> = p.lista.iter().enumerate().map(|(i, t)| json!({ "i": i, "titulo": t.titulo, "url": t.url, "activa": i == p.activa })).collect();
        let url = p.lista.get(p.activa).map(|t| t.url.clone()).unwrap_or_default();
        let fav = favorita(&url);
        json!({ "modo": if NAVEGADOR.load(Ordering::Relaxed) { "navegador" } else { "control" }, "pestanas": lista, "url": if url == INICIO { String::new() } else { url }, "favorita": fav })
    };
    let _ = tira.eval(format!("window.app_estado && app_estado({estado})"));
}

fn cambiar_modo(app: &AppHandle, navegador: bool) {
    NAVEGADOR.store(navegador, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    compartir::pausar(!navegador);
    if let Some(w) = principal(app) {
        acomodar(&w);
    }
    let delante = if navegador { activa(app) } else { app.get_webview("control") };
    if let Some(v) = delante {
        let _ = v.set_focus();
    }
    marca("modo", if navegador { "navegador" } else { "control" });
    publicar(app);
}

fn activar(app: &AppHandle, i: usize) {
    {
        let mut p = PESTANAS.lock().unwrap();
        if i >= p.lista.len() {
            return;
        }
        p.activa = i;
    }
    // Pulsar una pestaña con el control delante lleva al navegador.
    if !NAVEGADOR.load(Ordering::Relaxed) {
        return cambiar_modo(app, true);
    }
    if let Some(w) = principal(app) {
        acomodar(&w);
    }
    if let Some(v) = activa(app) {
        let _ = v.set_focus();
    }
    publicar(app);
}

fn cerrar_pestana(app: &AppHandle, i: usize) {
    let quitada = {
        let mut p = PESTANAS.lock().unwrap();
        if i >= p.lista.len() {
            return;
        }
        let t = p.lista.remove(i);
        if p.activa >= p.lista.len() && p.activa > 0 {
            p.activa -= 1;
        }
        t.etiqueta
    };
    if let Some(v) = app.get_webview(&quitada) {
        let _ = v.close();
    }
    if PESTANAS.lock().unwrap().lista.is_empty() {
        nueva_pestana(app, None);
    }
    let a = PESTANAS.lock().unwrap().activa;
    activar(app, a);
}

fn guardado<T>(f: impl FnOnce(&mut Value) -> T) -> T {
    let mut g = GUARDADO.lock().unwrap();
    let (ruta, datos) = g.as_mut().expect("navegador.json sin abrir");
    let r = f(datos);
    let _ = std::fs::write(ruta, serde_json::to_vec_pretty(datos).unwrap());
    r
}

fn favorita(url: &str) -> bool {
    GUARDADO.lock().unwrap().as_ref().is_some_and(|(_, d)| d["favoritas"].as_array().is_some_and(|l| l.iter().any(|f| f["url"] == url)))
}

// La página de inicio: las favoritas y las más usadas (por sitio).
fn pintar_inicio(v: &tauri::Webview) {
    let datos = GUARDADO.lock().unwrap().as_ref().map(|(_, d)| {
        let mut usadas: Vec<&Value> = d["visitas"].as_object().map(|o| o.values().collect()).unwrap_or_default();
        usadas.sort_by_key(|x| std::cmp::Reverse(x["veces"].as_u64().unwrap_or(0)));
        json!({ "favoritas": d["favoritas"], "usadas": usadas.into_iter().take(8).collect::<Vec<_>>() })
    });
    if let Some(d) = datos {
        let _ = v.eval(format!("window.pintar && pintar({d})"));
    }
}

fn refrescar_inicios(app: &AppHandle) {
    let etiquetas: Vec<String> = PESTANAS.lock().unwrap().lista.iter().filter(|t| t.url == INICIO).map(|t| t.etiqueta.clone()).collect();
    for e in etiquetas {
        if let Some(v) = app.get_webview(&e) {
            pintar_inicio(&v);
        }
    }
    publicar(app);
}

fn fijar(app: &AppHandle, url: &str, titulo: &str, fijada: bool) {
    if url.is_empty() || url == INICIO {
        return;
    }
    guardado(|d| {
        let lista = d["favoritas"].as_array_mut().unwrap();
        lista.retain(|f| f["url"] != url);
        if fijada {
            lista.push(json!({ "url": url, "titulo": titulo }));
        }
    });
    refrescar_inicios(app);
}

// Lo que pide una pestaña o la tira navegando a orden.invalid.
fn orden(app: &AppHandle, u: &Url) {
    let dato = |k: &str| u.query_pairs().find(|(c, _)| c == k).map(|(_, v)| v.into_owned()).unwrap_or_default();
    let ir = |v: String| {
        let v = if v == "tauri-inicio" { INICIO.to_string() } else if v.contains("://") { v } else { format!("https://{v}") };
        Url::parse(&v).ok()
    };
    match u.path() {
        "/listo" => publicar(app),
        "/modo" => {
            let navegador = match dato("m").as_str() {
                "control" => false,
                "navegador" => true,
                _ => !NAVEGADOR.load(Ordering::Relaxed),
            };
            cambiar_modo(app, navegador);
        }
        "/abrir" => {
            if let (Some(v), Some(destino)) = (activa(app), ir(dato("u"))) {
                let _ = v.navigate(destino);
            }
        }
        "/nueva" => nueva_pestana(app, ir(dato("u"))),
        "/pestana" => activar(app, dato("i").parse().unwrap_or(usize::MAX)),
        "/cerrar" => cerrar_pestana(app, dato("i").parse().unwrap_or(usize::MAX)),
        "/atras" => drop(activa(app).map(|v| v.eval("history.back()"))),
        "/adelante" => drop(activa(app).map(|v| v.eval("history.forward()"))),
        "/recargar" => drop(activa(app).map(|v| v.reload())),
        "/fijar" => {
            let (url, titulo) = {
                let p = PESTANAS.lock().unwrap();
                p.lista.get(p.activa).map(|t| (t.url.clone(), t.titulo.clone())).unwrap_or_default()
            };
            let fijada = !favorita(&url);
            fijar(app, &url, &titulo, fijada);
        }
        "/favorita" => fijar(app, &dato("u"), &dato("t"), dato("si") == "1"),
        "/inicio" => drop(activa(app).map(|v| pintar_inicio(&v))),
        "/compartir" => {
            let e = dato("e");
            COMPARTIENDO.store(e != "off", Ordering::Relaxed);
            COMPARTIDA_VISIBLE.store(e == "on", Ordering::Relaxed);
            marca("compartir_estado", &e);
            #[cfg(target_os = "macos")]
            compartir_mac(app);
            #[cfg(not(target_os = "macos"))]
            marca("compartir_error", "en este sistema todavía no (ver RESULTADOS.md)");
        }
        _ => {}
    }
}

// La pestaña de delante, recortada de la ventana principal, a la capa de la proyección (compartir.rs).
#[cfg(target_os = "macos")]
fn compartir_mac(app: &AppHandle) {
    let (Some(w), Some(p)) = (principal(app), app.get_webview_window("proyeccion")) else {
        return marca("compartir_error", "no hay ventana de proyección");
    };
    let Ok(proy) = p.ns_window() else { return };
    if !COMPARTIENDO.load(Ordering::Relaxed) {
        return compartir::parar(proy, true);
    }
    if !COMPARTIDA_VISIBLE.load(Ordering::Relaxed) {
        return compartir::parar(proy, false);
    }
    let (Ok(f), Ok(dentro), Ok(fuera), Ok(ventana)) = (w.scale_factor(), w.inner_size(), w.outer_size(), w.ns_window()) else { return };
    let (dentro, fuera) = (dentro.to_logical::<f64>(f), fuera.to_logical::<f64>(f));
    let titulo = fuera.height - dentro.height;
    let alto = dentro.height - TIRA_NAVEGADOR;
    let escala = f.min(1920.0 / dentro.width);
    compartir::empezar(ventana, proy, compartir::Recorte { x: 0.0, y: titulo + TIRA_NAVEGADOR, ancho: dentro.width, alto, escala });
}

fn nueva_pestana(app: &AppHandle, url: Option<Url>) {
    let conf = CONF.get().unwrap();
    let etiqueta = {
        let mut p = PESTANAS.lock().unwrap();
        p.siguiente += 1;
        format!("pestana-{}", p.siguiente)
    };
    let destino = url.unwrap_or_else(|| Url::parse(INICIO).unwrap());
    let ho = app.clone();
    let he = app.clone();
    let carpeta = conf.descargas.clone();
    let mut b = WebviewBuilder::new(&etiqueta, WebviewUrl::External(destino.clone()))
        .profile_identifier(PERFIL)
        .on_navigation(move |u| {
            if u.host_str() != Some("orden.invalid") {
                return medida(u);
            }
            let (a, u) = (ho.clone(), u.clone());
            let _ = ho.run_on_main_thread(move || orden(&a, &u));
            false
        })
        .on_page_load(|wv, p| {
            if p.event() != PageLoadEvent::Finished {
                return;
            }
            marca("cargada", &format!("vista={} url={}", wv.label(), p.url()));
            let url = p.url().to_string();
            if url == INICIO {
                pintar_inicio(&wv);
            } else if let (Some(host), true) = (p.url().host_str(), p.url().scheme().starts_with("http")) {
                // Las más usadas se cuentan por sitio.
                let titulo = PESTANAS.lock().unwrap().lista.iter().find(|t| t.etiqueta == wv.label()).map(|t| t.titulo.clone()).unwrap_or_default();
                let sitio = format!("{}://{host}/", p.url().scheme());
                guardado(|d| {
                    let v = &mut d["visitas"][host];
                    let veces = v["veces"].as_u64().unwrap_or(0) + 1;
                    *v = json!({ "url": sitio, "titulo": if titulo.is_empty() { host.to_string() } else { titulo }, "veces": veces });
                });
            }
        })
        .on_document_title_changed(|wv, titulo| {
            if let Some(t) = PESTANAS.lock().unwrap().lista.iter_mut().find(|t| t.etiqueta == wv.label()) {
                t.titulo = titulo;
            }
            publicar(wv.app_handle());
        })
        .on_download(move |wv, ev| {
            let mut destinos = DESCARGAS.lock().unwrap();
            let destinos = destinos.get_or_insert_with(HashMap::new);
            match ev {
                DownloadEvent::Requested { url, destination } => {
                    let nombre = destination.file_name().map(|n| n.to_owned()).unwrap_or_else(|| "descarga".into());
                    let _ = std::fs::create_dir_all(&carpeta);
                    *destination = carpeta.join(nombre);
                    destinos.insert(url.to_string(), destination.clone());
                    marca("descarga_pedida", &format!("url={url}"));
                }
                DownloadEvent::Finished { url, success, path } => {
                    // En Mac llega sin ruta (tauri 2.13): se usa la que se le dio al pedirla.
                    let ruta = path.or_else(|| destinos.remove(url.as_str())).unwrap_or_default();
                    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    marca("descarga_terminada", &format!("ok={success} ruta={}", ruta.display()));
                    if let Some(t) = wv.app_handle().get_webview("tira") {
                        let _ = t.eval(format!("aviso({:?})", if success { format!("Descargado: {nombre}") } else { "La descarga falló".into() }));
                    }
                }
                _ => {}
            }
            true
        })
        .on_new_window(move |url, features| {
            // Con tamaño o posición (las de ingreso, como Google): ventana aparte del mismo perfil, para no cortar
            // el vínculo con la página que la abrió. Lo demás (target=_blank) se abre en una pestaña nueva.
            if features.size().is_some() || features.position().is_some() {
                let n = EMERGENTES.fetch_add(1, Ordering::Relaxed);
                let creada = WebviewWindowBuilder::new(&he, format!("emergente-{n}"), WebviewUrl::External("about:blank".parse().unwrap()))
                    .window_features(features)
                    .title(url.as_str())
                    .build();
                return match creada {
                    Ok(window) => {
                        marca("emergente_ventana", &format!("url={url}"));
                        NewWindowResponse::Create { window }
                    }
                    Err(e) => {
                        marca("emergente_error", &e.to_string());
                        NewWindowResponse::Deny
                    }
                };
            }
            marca("emergente_a_pestana", &format!("url={url}"));
            let h = he.clone();
            let _ = he.run_on_main_thread(move || nueva_pestana(&h, Some(url)));
            NewWindowResponse::Deny
        });
    if conf.ua_safari {
        b = b.user_agent(SAFARI);
    }
    let Some(w) = principal(app) else { return };
    if let Err(e) = w.add_child(b, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)) {
        return marca("pestana_error", &e.to_string());
    }
    let i = {
        let mut p = PESTANAS.lock().unwrap();
        p.lista.push(Pestana { etiqueta: etiqueta.clone(), titulo: String::new(), url: destino.to_string() });
        p.lista.len() - 1
    };
    marca("pestana_nueva", &format!("{etiqueta} url={destino}"));
    #[cfg(target_os = "macos")]
    if let (true, Some(v)) = (MEDIR_TAPADA.load(Ordering::Relaxed), app.get_webview(&etiqueta)) {
        compartir::medir_tapada(&v);
    }
    activar(app, i);
}

// En Windows, la app y todo lo que lanza (Node, WebView2 y también el Manna web que se reinicia solo y queda suelto
// del vigilante) van en un «job» que Windows cierra entero cuando la app termina, de cualquier forma.
#[cfg(windows)]
fn atar_hijos() {
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return marca("job", "ok=false");
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let puesto = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&info) as u32) != 0;
        let ok = puesto && AssignProcessToJobObject(job, GetCurrentProcess()) != 0;
        // El handle no se cierra: dura lo que dure la app.
        marca("job", &format!("ok={ok}"));
    }
}

fn main() {
    T0.set(Instant::now()).unwrap();
    #[cfg(windows)]
    atar_hijos();
    let args: Vec<String> = std::env::args().collect();
    let tiene = |f: &str| args.iter().any(|a| a == f);
    let pestana = args.iter().position(|a| a == "--pestana").and_then(|i| args.get(i + 1)).map(|u| Url::parse(u).expect("--pestana: dirección no válida"));
    let (sin_foco, aqui, completa) = (tiene("--sin-foco"), tiene("--proyeccion-aqui"), tiene("--pantalla-completa"));
    // Solo para probar: la ventana principal en otra pantalla (por su nombre), para no tapar la de quien usa el equipo.
    let en_pantalla = args.iter().position(|a| a == "--en-pantalla").and_then(|i| args.get(i + 1)).cloned();
    MEDIR_TAPADA.store(tiene("--medir-tapada"), Ordering::Relaxed);

    let puerto: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8123);
    let base = std::env::var_os("MANNA_E1_BASE").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("manna-e1"));
    let raiz = std::env::var_os("MANNA_WEB").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")));
    let direccion = ([127, 0, 0, 1], puerto).into();
    if TcpStream::connect_timeout(&direccion, Duration::from_millis(300)).is_ok() {
        eprintln!("E1 error: el puerto {puerto} ya está ocupado (¿la demostración u otra prueba?). Ciérrala y vuelve a abrir.");
        std::process::exit(2);
    }
    let _ = CONF.set(Conf { puerto, descargas: base.join("descargas"), ua_safari: tiene("--ua-safari") });

    // Abierta desde el Finder, el PATH no trae el Node de Homebrew.
    let node = std::env::var("MANNA_E1_NODE").unwrap_or_else(|_| ["/opt/homebrew/bin/node", "/usr/local/bin/node"].into_iter().find(|p| std::path::Path::new(p).exists()).unwrap_or("node").into());
    let mut cmd = Command::new(&node);
    cmd.current_dir(&raiz).args(["server/core/vigia.js", &node, "server/index.js"]).stdin(Stdio::piped());
    // Sin la consola negra de node.exe (la app no tiene consola: Windows le abriría una). El vigilante lanza el
    // servidor con windowsHide.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // CREATE_NO_WINDOW
    // Como dicen las reglas de pruebas: sin abrir navegador, sin ventana propia, datos temporales y puerto de prueba.
    let defecto = [
        ("MANNA_NAME", "manna-prueba".into()),
        ("MANNA_NO_OPEN", "1".into()),
        ("MANNA_SIN_VENTANA", "1".into()),
        ("PORT", puerto.to_string()),
        ("MANNA_DATA", base.join("datos").display().to_string()),
        ("MANNA_HIMNARIO", base.join("himnario").display().to_string()),
    ];
    for (k, v) in defecto {
        if std::env::var_os(k).is_none() {
            cmd.env(k, v);
        }
    }
    let hijo = cmd.spawn().unwrap_or_else(|e| {
        eprintln!("E1 error: no se pudo abrir Manna web con «{node}» en {}: {e}", raiz.display());
        std::process::exit(2);
    });
    marca("manna_web_lanzada", &format!("pid={} app_pid={}", hijo.id(), std::process::id()));

    let builder = tauri::Builder::default().manage(Andamio(Mutex::new(hijo)));
    // El atajo para pasar del control al navegador y de vuelta, en el menú de Mac (funciona tenga el foco quien lo
    // tenga). En Windows el menú saldría en cada ventana, también en la proyección: ver RESULTADOS.md.
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(|app| {
            use tauri::menu::{Menu, MenuItem, Submenu};
            let menu = Menu::default(app)?;
            let alternar = MenuItem::with_id(app, "alternar", "Control o navegador", true, Some("CmdOrCtrl+Shift+M"))?;
            menu.append(&Submenu::with_items(app, "Manna", true, &[&alternar])?)?;
            Ok(menu)
        })
        .on_menu_event(|app, e| {
            if e.id().as_ref() == "alternar" {
                cambiar_modo(app, !NAVEGADOR.load(Ordering::Relaxed));
            }
        });
    builder
        .setup(move |app| {
            let h = app.handle().clone();
            let datos = app.path().app_data_dir()?;
            std::fs::create_dir_all(&datos)?;
            let ruta = datos.join("navegador.json");
            let leido = std::fs::read(&ruta).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|v| v["favoritas"].is_array());
            *GUARDADO.lock().unwrap() = Some((ruta, leido.unwrap_or_else(|| json!({ "favoritas": [], "visitas": {} }))));

            let ventana = WindowBuilder::new(app, "principal").title("Manna E1").inner_size(1280.0, 800.0).focused(!sin_foco);
            // En Mac, el estilo por defecto (Visible) pone el contenido debajo de la barra de título: las vistas
            // hijas de arriba quedaban 32 px tapadas (medido en macOS 27). Con Transparent el contenido empieza debajo.
            #[cfg(target_os = "macos")]
            let ventana = ventana.title_bar_style(tauri::TitleBarStyle::Transparent);
            let ventana = ventana.build()?;
            marca("ventana_creada", "");
            let uno = LogicalSize::new(1.0, 1.0);
            let origen = LogicalPosition::new(0.0, 0.0);

            ventana.add_child(
                WebviewBuilder::new("control", WebviewUrl::App("espera.html".into())).initialization_script(SIN_AVISO).initialization_script(USABLE).on_navigation(medida).on_page_load(cargada),
                origen,
                uno,
            )?;
            marca("vista_creada", "control");
            // La tira se inyecta en una página de Manna web para hablarle a su API desde su mismo origen.
            let ht = h.clone();
            ventana.add_child(
                WebviewBuilder::new("tira", WebviewUrl::App("espera.html".into())).initialization_script(SIN_AVISO).initialization_script(TIRA).on_page_load(cargada).on_navigation(move |u| {
                    if u.host_str() != Some("orden.invalid") {
                        return medida(u);
                    }
                    // Fuera de la llamada de WebKit: puede crear o cerrar vistas.
                    let (a, u) = (ht.clone(), u.clone());
                    let _ = ht.run_on_main_thread(move || orden(&a, &u));
                    false
                }),
                origen,
                uno,
            )?;
            marca("vista_creada", "tira");
            nueva_pestana(&h, pestana);
            acomodar(&ventana);
            let (w, hc) = (ventana.clone(), h.clone());
            ventana.on_window_event(move |e| match e {
                // Al cambiar de pantalla, Windows cambia la escala y el tamaño: también se vuelve a acomodar.
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => acomodar(&w),
                WindowEvent::Destroyed => hc.exit(0),
                _ => {}
            });
            if let Some(m) = en_pantalla.and_then(|n| ventana.available_monitors().ok()?.into_iter().find(|m| m.name().is_some_and(|x| x.contains(&n)))) {
                ventana.set_position(*m.position())?;
                marca("en_pantalla", &format!("{:?}", m.name()));
            }
            if completa {
                ventana.set_fullscreen(true)?;
                marca("pantalla_completa", "");
            }
            // En Windows, el cambio de tamaño de la pantalla completa (y el de escala al cambiar de pantalla) hecho
            // aquí no llega como evento: las vistas se quedaban con el tamaño de antes, con franjas a la derecha y
            // abajo. Se acomodan otra vez cuando la ventana ya tiene su tamaño.
            let ha = h.clone();
            std::thread::spawn(move || {
                for espera in [300, 1500] {
                    std::thread::sleep(Duration::from_millis(espera));
                    let hb = ha.clone();
                    let _ = ha.run_on_main_thread(move || {
                        if let Some(w) = principal(&hb) {
                            acomodar(&w);
                        }
                    });
                }
            });

            // La proyección: solo en una segunda pantalla (CLAUDE.md:56). Se crea y después se lleva a su pantalla
            // (sección 7, issue 11307 de Windows). --proyeccion-aqui la abre siempre en una ventana pequeña, para medir.
            let primera = ventana.primary_monitor()?.map(|m| *m.position());
            let pantallas = ventana.available_monitors()?;
            marca("pantallas", &format!("{}", pantallas.len()));
            let segunda = pantallas.into_iter().find(|m| Some(*m.position()) != primera);
            let espera = WebviewUrl::App("espera.html".into());
            match (segunda, aqui) {
                (_, true) => {
                    WebviewWindowBuilder::new(&h, "proyeccion", espera).title("Proyección (prueba)").inner_size(640.0, 360.0).focused(false).initialization_script(SIN_AVISO).on_navigation(medida).on_page_load(cargada_ventana).build()?;
                    marca("proyeccion_abierta", "pantalla=ventana de prueba");
                }
                (Some(m), false) => {
                    let p = m.position();
                    let proy = WebviewWindowBuilder::new(&h, "proyeccion", espera).title("Proyección").decorations(false).focused(false).initialization_script(SIN_AVISO).on_navigation(medida).on_page_load(cargada_ventana).build()?;
                    marca("proyeccion_creada", "");
                    proy.set_fullscreen_on_monitor(tauri::PhysicalPosition::new(p.x as f64, p.y as f64))?;
                    marca("proyeccion_abierta", &format!("pantalla={:?}", m.name()));
                }
                (None, false) => marca("sin_segunda_pantalla", "la proyección no se abre"),
            }

            // La ventana no espera al servidor: cuando Manna web abre su puerto, cada vista va a su página.
            let hs = h.clone();
            std::thread::spawn(move || {
                let limite = Instant::now() + Duration::from_secs(90);
                while TcpStream::connect_timeout(&direccion, Duration::from_millis(200)).is_err() {
                    if Instant::now() > limite {
                        return marca("error", "Manna web no abrió su puerto en 90 s");
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                marca("manna_web_puerto", "");
                for (vista, ruta) in [("control", "control"), ("proyeccion", "proyeccion"), ("tira", "privacidad.html?tira")] {
                    if let Some(v) = hs.get_webview(vista) {
                        let _ = v.navigate(Url::parse(&format!("http://127.0.0.1:{}/{ruta}", CONF.get().unwrap().puerto)).unwrap());
                    }
                }
            });

            // La dirección de la pestaña de delante, también cuando una página la cambia sin cargar (YouTube).
            let hu = h.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(500));
                let Some(v) = activa(&hu) else { continue };
                let Ok(url) = v.url() else { continue };
                let cambio = {
                    let mut p = PESTANAS.lock().unwrap();
                    let activa = p.activa;
                    p.lista.get_mut(activa).filter(|t| t.url != url.as_str()).map(|t| t.url = url.to_string()).is_some()
                };
                if cambio {
                    publicar(&hu);
                }
            });

            // Órdenes de quien prueba, por la consola.
            std::thread::spawn(move || {
                for linea in std::io::stdin().lock().lines().map_while(Result::ok) {
                    let partes: Vec<&str> = linea.split_whitespace().collect();
                    let a = h.clone();
                    let en_principal = |f: Box<dyn FnOnce(&AppHandle) + Send>| drop(h.run_on_main_thread(move || f(&a)));
                    match partes.as_slice() {
                        ["cerrar"] => drop(principal(&h).map(|w| w.close())),
                        ["tamano", an, al] => {
                            if let (Ok(an), Ok(al), Some(w)) = (an.parse::<f64>(), al.parse::<f64>(), principal(&h)) {
                                let _ = w.set_size(LogicalSize::new(an, al));
                            }
                        }
                        ["medir"] => {
                            if let Some(w) = principal(&h) {
                                marca("ventana", &format!("interior={:?} exterior={:?} escala={:?}", w.inner_size().ok(), w.outer_size().ok(), w.scale_factor().ok()));
                                for v in w.webviews() {
                                    marca("limites", &format!("vista={} {:?}", v.label(), v.bounds().ok()));
                                }
                            }
                            let mut vistas = vec!["control".to_string(), "tira".to_string()];
                            vistas.extend(activa(&h).map(|v| v.label().to_string()));
                            for v in vistas {
                                if let Some(wv) = h.get_webview(&v) {
                                    let n = if v.starts_with("pestana") { "pestana" } else { v.as_str() };
                                    let _ = wv.eval(format!("{{ const v = document.querySelector('video'); location.href = 'https://medida.invalid/vista?' + new URLSearchParams({{ n: '{n}', w: innerWidth, h: innerHeight, visible: document.visibilityState === 'visible', dpr: devicePixelRatio, desde: Math.round(performance.now()), p: location.pathname, dir: document.getElementById('direccion')?.value ?? '', aviso: document.getElementById('aviso')?.textContent ?? '', video: v ? (v.paused ? 'pausado' : 'corre') + ':' + Math.round(v.currentTime) : 'no', salir: (e => (window.dispatchEvent(e), e.defaultPrevented))(new Event('beforeunload', {{ cancelable: true }})) }}); }}"));
                                }
                            }
                        }
                        // Punto 6: cuadros del video al aire en la proyección (getVideoPlaybackQuality).
                        ["cuadros"] => {
                            if let Some(wv) = h.get_webview("proyeccion") {
                                let _ = wv.eval("{ const q = [...document.querySelectorAll('video')].map((v) => v.getVideoPlaybackQuality()); location.href = 'https://medida.invalid/cuadros?videos=' + q.length + '&total=' + q.reduce((s, x) => s + x.totalVideoFrames, 0) + '&perdidos=' + q.reduce((s, x) => s + x.droppedVideoFrames, 0); }");
                            }
                        }
                        ["modo", m] => {
                            let m = m.to_string();
                            en_principal(Box::new(move |a| orden(a, &Url::parse(&format!("https://orden.invalid/modo?m={m}")).unwrap())));
                        }
                        // Pulsa un botón de la tira, como el operador (el mismo camino que un clic).
                        ["clic", id] => drop(h.get_webview("tira").map(|t| t.eval(format!("document.getElementById('{id}').click()")))),
                        // El atajo, por el camino de la tira (el del menú se prueba en la sesión manual).
                        ["tecla"] => drop(h.get_webview("tira").map(|t| t.eval("document.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyM', key: 'M', shiftKey: true, metaKey: true }))"))),
                        ["pestana", u] => {
                            let u = Url::parse(u).ok();
                            en_principal(Box::new(move |a| nueva_pestana(a, u)));
                        }
                        ["orden", q] => {
                            let q = q.to_string();
                            en_principal(Box::new(move |a| orden(a, &Url::parse(&format!("https://orden.invalid/{q}")).unwrap())));
                        }
                        // Vuelve a cargar una vista (para ver que el control no pide «¿Abandonar sitio?»).
                        ["recargar", v] => drop(h.get_webview(v).map(|w| w.reload())),
                        ["abrir", u] => drop(Url::parse(u).ok().zip(activa(&h)).map(|(u, v)| v.navigate(u))),
                        _ => {}
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo abrir la app de prueba");
}
