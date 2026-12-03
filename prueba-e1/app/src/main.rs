// App de prueba de la fase E1 de Manna rust (docs/plan-escritorio-rust.md, secciones 5, 7 y 13). Desechable.
// Una ventana con tres vistas hijas: /control de Manna web (andamio), una barra de direcciones y una pestaña con
// perfil fijo. La proyección va en la segunda pantalla si existe. Con quien la prueba habla por la consola:
// escribe «E1 <marca> ms=<desde el arranque> …» y acepta «cerrar», «tamano <ancho> <alto>», «medir» y «cuadros».
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    io::BufRead,
    net::TcpStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, PageLoadPayload, WebviewBuilder, WebviewWindowBuilder},
    window::WindowBuilder,
    LogicalPosition, LogicalSize, Manager, Rect, Url, WebviewUrl, WindowEvent,
};

const BARRA: f64 = 40.0;
// El perfil de la pestaña, aparte del de la interfaz (sección 5): siempre el mismo, para que la sesión quede.
const PERFIL: [u8; 16] = *b"manna-e1-pestana";
// Solo para la prueba de WhatsApp Web en Mac (sección 5): WKWebView no se presenta como Safari.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
// Marca «control usable» con el mismo criterio que la prueba en Chrome: ya hay botones en el dock.
const USABLE: &str = "if (location.hostname === '127.0.0.1') { const t = setInterval(() => { if (document.querySelector('.dock-item')) { clearInterval(t); location.href = 'https://medida.invalid/control_usable'; } }, 10); }";

static T0: OnceLock<Instant> = OnceLock::new();
static EMERGENTES: AtomicUsize = AtomicUsize::new(0);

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

fn acomodar(w: &tauri::Window) {
    let (Ok(f), Ok(s)) = (w.scale_factor(), w.inner_size()) else { return };
    let s = s.to_logical::<f64>(f);
    let ancho = (s.width * 0.55).round();
    for v in w.webviews() {
        let (x, y, an, al) = match v.label() {
            "control" => (0.0, 0.0, ancho, s.height),
            "barra" => (ancho, 0.0, s.width - ancho, BARRA),
            _ => (ancho, BARRA, s.width - ancho, s.height - BARRA),
        };
        let _ = v.set_bounds(Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(an, al).into() });
    }
}

fn main() {
    T0.set(Instant::now()).unwrap();
    let args: Vec<String> = std::env::args().collect();
    let tiene = |f: &str| args.iter().any(|a| a == f);
    let pestana = args.iter().position(|a| a == "--pestana").and_then(|i| args.get(i + 1)).cloned();
    let (sin_foco, aqui, completa, ua_safari) = (tiene("--sin-foco"), tiene("--proyeccion-aqui"), tiene("--pantalla-completa"), tiene("--ua-safari"));

    let puerto: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8123);
    let base = std::env::var_os("MANNA_E1_BASE").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("manna-e1"));
    let raiz = std::env::var_os("MANNA_WEB").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")));
    let direccion = ([127, 0, 0, 1], puerto).into();
    if TcpStream::connect_timeout(&direccion, Duration::from_millis(300)).is_ok() {
        eprintln!("E1 error: el puerto {puerto} ya está ocupado (¿la demostración u otra prueba?). Ciérrala y vuelve a abrir.");
        std::process::exit(2);
    }

    // Abierta desde el Finder, el PATH no trae el Node de Homebrew.
    let node = std::env::var("MANNA_E1_NODE").unwrap_or_else(|_| ["/opt/homebrew/bin/node", "/usr/local/bin/node"].into_iter().find(|p| std::path::Path::new(p).exists()).unwrap_or("node").into());
    let mut cmd = Command::new(&node);
    cmd.current_dir(&raiz).args(["server/core/vigia.js", &node, "server/index.js"]).stdin(Stdio::piped());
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

    tauri::Builder::default()
        .manage(Andamio(Mutex::new(hijo)))
        .setup(move |app| {
            let h = app.handle().clone();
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
                WebviewBuilder::new("control", WebviewUrl::App("espera.html".into())).initialization_script(USABLE).on_navigation(medida).on_page_load(cargada),
                origen,
                uno,
            )?;

            let hb = h.clone();
            ventana.add_child(
                WebviewBuilder::new("barra", WebviewUrl::App("barra.html".into())).on_navigation(move |u| {
                    if u.host_str() != Some("orden.invalid") {
                        return medida(u);
                    }
                    let Some(tab) = hb.get_webview("pestana") else { return false };
                    let valor = u.query_pairs().find(|(k, _)| k == "u").map(|(_, v)| v.into_owned()).unwrap_or_default();
                    match u.path() {
                        "/atras" => drop(tab.eval("history.back()")),
                        _ => {
                            let valor = if valor.contains("://") { valor } else { format!("https://{valor}") };
                            if let Ok(destino) = Url::parse(&valor) {
                                let _ = tab.navigate(destino);
                            }
                        }
                    }
                    false
                }),
                origen,
                uno,
            )?;

            let carpeta = base.join("descargas");
            let he = h.clone();
            let mut tab = WebviewBuilder::new("pestana", pestana.map_or(WebviewUrl::App("inicio.html".into()), |u| WebviewUrl::External(u.parse().expect("--pestana: dirección no válida"))))
                .profile_identifier(PERFIL)
                .on_navigation(medida)
                .on_page_load(cargada)
                .on_download(move |wv, ev| {
                    match ev {
                        DownloadEvent::Requested { url, destination } => {
                            let nombre = destination.file_name().map(|n| n.to_owned()).unwrap_or_else(|| "descarga".into());
                            let _ = std::fs::create_dir_all(&carpeta);
                            *destination = carpeta.join(nombre);
                            marca("descarga_pedida", &format!("url={url}"));
                        }
                        DownloadEvent::Finished { url, success, path } => {
                            // En Mac llega sin ruta (tauri 2.13): se dice la dirección.
                            let ruta = path.map(|p| p.display().to_string()).unwrap_or_else(|| url.to_string());
                            marca("descarga_terminada", &format!("ok={success} ruta={ruta}"));
                            if let Some(b) = wv.app_handle().get_webview("barra") {
                                let _ = b.eval(format!("aviso({:?})", if success { format!("Descargado: {ruta}") } else { "La descarga falló".into() }));
                            }
                        }
                        _ => {}
                    }
                    true
                })
                .on_new_window(move |url, features| {
                    // Con tamaño o posición (las de ingreso, como Google): ventana aparte del mismo perfil, para no
                    // cortar el vínculo con la página que la abrió. Lo demás (target=_blank) va a la pestaña.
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
                    if let Some(t) = he.get_webview("pestana") {
                        let _ = t.navigate(url);
                    }
                    NewWindowResponse::Deny
                });
            if ua_safari {
                tab = tab.user_agent(SAFARI);
            }
            ventana.add_child(tab, origen, uno)?;
            acomodar(&ventana);
            let (w, hc) = (ventana.clone(), h.clone());
            ventana.on_window_event(move |e| match e {
                WindowEvent::Resized(_) => acomodar(&w),
                WindowEvent::Destroyed => hc.exit(0),
                _ => {}
            });
            if completa {
                ventana.set_fullscreen(true)?;
            }

            // La proyección: solo en una segunda pantalla (CLAUDE.md:56). Se crea y después se lleva a su pantalla
            // (sección 7, issue 11307 de Windows). --proyeccion-aqui la abre en una ventana pequeña, para medir.
            let principal = ventana.primary_monitor()?.map(|m| *m.position());
            let segunda = ventana.available_monitors()?.into_iter().find(|m| Some(*m.position()) != principal);
            let espera = WebviewUrl::App("espera.html".into());
            match (segunda, aqui) {
                (Some(m), _) => {
                    let p = m.position();
                    let proy = WebviewWindowBuilder::new(&h, "proyeccion", espera).title("Proyección").decorations(false).focused(false).on_navigation(medida).on_page_load(cargada_ventana).build()?;
                    proy.set_fullscreen_on_monitor(tauri::PhysicalPosition::new(p.x as f64, p.y as f64))?;
                    marca("proyeccion_abierta", &format!("pantalla={:?}", m.name()));
                }
                (None, true) => {
                    WebviewWindowBuilder::new(&h, "proyeccion", espera).title("Proyección (prueba)").inner_size(640.0, 360.0).focused(false).on_navigation(medida).on_page_load(cargada_ventana).build()?;
                    marca("proyeccion_abierta", "pantalla=ventana de prueba");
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
                for (vista, ruta) in [("control", "control"), ("proyeccion", "proyeccion")] {
                    if let Some(v) = hs.get_webview(vista) {
                        let _ = v.navigate(Url::parse(&format!("http://127.0.0.1:{puerto}/{ruta}")).unwrap());
                    }
                }
            });

            // Órdenes de quien prueba, por la consola.
            std::thread::spawn(move || {
                for linea in std::io::stdin().lock().lines().map_while(Result::ok) {
                    let partes: Vec<&str> = linea.split_whitespace().collect();
                    match partes.as_slice() {
                        ["cerrar"] => drop(h.get_window("principal").map(|w| w.close())),
                        ["tamano", an, al] => {
                            if let (Ok(an), Ok(al), Some(w)) = (an.parse::<f64>(), al.parse::<f64>(), h.get_window("principal")) {
                                let _ = w.set_size(LogicalSize::new(an, al));
                            }
                        }
                        ["medir"] => {
                            if let Some(w) = h.get_window("principal") {
                                marca("ventana", &format!("interior={:?} exterior={:?} pos_interior={:?} pos_exterior={:?}", w.inner_size().ok(), w.outer_size().ok(), w.inner_position().ok(), w.outer_position().ok()));
                            }
                            for v in ["control", "barra", "pestana"] {
                                if let Some(wv) = h.get_webview(v) {
                                    let _ = wv.eval(format!("location.href = 'https://medida.invalid/vista?n={v}&w=' + innerWidth + '&h=' + innerHeight + '&p=' + encodeURIComponent(location.pathname)"));
                                }
                            }
                        }
                        // Punto 6: cuadros del video al aire en la proyección (getVideoPlaybackQuality).
                        ["cuadros"] => {
                            if let Some(wv) = h.get_webview("proyeccion") {
                                let _ = wv.eval("{ const q = [...document.querySelectorAll('video')].map((v) => v.getVideoPlaybackQuality()); location.href = 'https://medida.invalid/cuadros?videos=' + q.length + '&total=' + q.reduce((s, x) => s + x.totalVideoFrames, 0) + '&perdidos=' + q.reduce((s, x) => s + x.droppedVideoFrames, 0); }");
                            }
                        }
                        _ => {}
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo abrir la app de prueba");
}
