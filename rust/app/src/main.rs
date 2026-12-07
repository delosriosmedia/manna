//! La ventana de Manna rust (fase E3, secciones 4 y 7 de `docs/plan-escritorio-rust.md`): un solo proceso con el
//! servidor dentro. La ventana principal va a pantalla completa en la principal, con la clave del arranque, y la
//! proyección en la segunda pantalla si la hay. La interfaz (`web/`) no llama a Tauri.
//! `--en-ventana`: una ventana normal y sin tomar el foco, para probar sin tapar el escritorio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod compartir;
mod navegador;
mod pantallas;
#[cfg(target_os = "macos")]
mod teclas;

use manna_servidor::ventana::{arrancar, Arranque};
use std::time::Duration;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

// En Windows, la app y todo lo que lanza van en un «job» que Windows cierra entero cuando la app termina, de cualquier forma.
#[cfg(windows)]
fn atar_hijos() {
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // unsafe: llamadas de Win32 sin otra forma de hacerlas; el job es nuestro y la estructura va a cero antes de llenarla.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return eprintln!("No se pudo crear el job de Windows");
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        // BREAKAWAY_OK: solo la copia que abre «Reiniciar» sale del job (la pide con CREATE_BREAKAWAY_FROM_JOB); si no, moría
        // con esta (visto en el PC de Leidy, 2026-12-05). Lo demás que lanza la app sigue atado.
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        let puesto = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&info) as u32) != 0;
        if !(puesto && AssignProcessToJobObject(job, GetCurrentProcess()) != 0) {
            eprintln!("No se pudo atar la app al job de Windows");
        }
        // El handle no se cierra: dura lo que dure la app.
    }
}

// El proceso de WebView2 de la app (lo comparten todas sus vistas, también las del navegador).
#[cfg(windows)]
static WEBVIEW2: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(windows)]
fn anotar_webview2(ventana: &WebviewWindow) {
    let _ = ventana.with_webview(|w| {
        let mut pid = 0;
        // unsafe: COM de WebView2 sobre una vista viva, en su hilo.
        if unsafe { w.controller().CoreWebView2().and_then(|c| c.BrowserProcessId(&mut pid)) }.is_ok() {
            WEBVIEW2.store(pid, std::sync::atomic::Ordering::Relaxed);
        }
    });
}

/// El job mata WebView2 con la app, y Chromium pierde lo que aún no escribió: las cookies van al disco por tandas, cada
/// unos 30 s (E7, parte 4: una sesión recién abierta no sobrevivía a apagar). Se cierran las ventanas y se espera, con
/// tope, a que su proceso termine solo.
#[cfg(windows)]
fn soltar_webview2(app: &AppHandle) {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE}};
    let h = app.clone();
    let _ = app.run_on_main_thread(move || h.windows().into_values().for_each(|v| drop(v.destroy())));
    let pid = WEBVIEW2.load(std::sync::atomic::Ordering::Relaxed);
    // unsafe: llamadas de Win32 sin otra forma de hacerlas; el handle se cierra aquí mismo.
    unsafe {
        let proceso = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if pid != 0 && !proceso.is_null() {
            WaitForSingleObject(proceso, 5000);
            CloseHandle(proceso);
        }
    }
}

#[cfg(not(windows))]
fn soltar_webview2(_: &AppHandle) {}

fn main() {
    #[cfg(windows)]
    atar_hijos();
    let en_ventana = std::env::args().any(|a| a == "--en-ventana");
    EN_VENTANA.store(en_ventana, std::sync::atomic::Ordering::Relaxed);
    let app = tauri::Builder::default()
        .setup(move |app| {
            // La ventana (y WebView2, que tarda en arrancar) se crea ya, mientras el servidor busca otro Manna en la red
            // antes de abrir su puerto (cerca de 1 s): así los dos tiempos se pisan en vez de sumarse (E5, parte 1).
            let ventana = principal(app.handle(), en_ventana)?;
            #[cfg(windows)]
            anotar_webview2(&ventana);
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let (soltar, salir) = (h.clone(), h.clone());
                match arrancar(move || { pantallas::soltar_candado(&soltar); soltar_webview2(&soltar) }, move |_| salir.exit(0)) {
                    Ok(arranque) => {
                        let entrada = Url::parse(&arranque.entrada).expect("el servidor da una dirección válida");
                        if let Err(e) = ventana.navigate(entrada) {
                            eprintln!("No se pudo abrir la ventana principal: {e}");
                        }
                        pantallas::vigilar(h.clone(), arranque.app(), arranque.puerto);
                        navegador::iniciar(&h, &arranque.app(), !en_ventana);
                        h.manage(arranque);
                    }
                    Err(e) => {
                        eprintln!("No se pudo abrir Manna: {e}");
                        h.exit(1);
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo abrir Manna");
    // Cerrar la última ventana o Cmd+Q: primero se apaga el servidor (guarda lo pendiente) y él pide salir.
    app.run(|h, evento| {
        if let RunEvent::ExitRequested { api, code: None, .. } = evento {
            api.prevent_exit();
            apagar(h);
        }
    });
}

/// Abre con la página propia de la app (vacía, con el fondo de Manna); cuando el servidor está listo, navega a la dirección
/// de un solo uso, que deja la cookie de la clave y lleva a /ventana (sección 4).
fn principal(app: &AppHandle, en_ventana: bool) -> tauri::Result<WebviewWindow> {
    let mut ventana = WebviewWindowBuilder::new(app, "principal", WebviewUrl::App("index.html".into())).title("Manna");
    if !en_ventana {
        // Cada página que carga (el arranque, /ventana) recibe el alto del notch.
        ventana = ventana.on_page_load(|w, carga| {
            if carga.event() == tauri::webview::PageLoadEvent::Finished {
                poner_arriba(w.as_ref());
            }
        });
    }
    // En macOS 27, con la barra de título normal la interfaz empieza 32 px más abajo que las pestañas del navegador (E1).
    #[cfg(target_os = "macos")]
    {
        ventana = ventana.title_bar_style(tauri::TitleBarStyle::Transparent);
    }
    if en_ventana {
        ventana = ventana.inner_size(1000.0, 700.0).focused(false);
    }
    let ventana = ventana.build()?;
    let h = app.clone();
    ventana.on_window_event(move |e| match e {
        WindowEvent::Destroyed => apagar(&h),
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => navegador::recolocar(&h),
        _ => {}
    });
    if !en_ventana {
        // El Windows de varias pantallas puede abrirla en otra: se lleva a la principal antes de llenarla.
        if let Some(m) = app.primary_monitor()? {
            ventana.set_position(*m.position())?;
        }
        // En Mac, la «simple»: la completa del sistema deja la barra de menús sobre los mandos de Manna (E1).
        #[cfg(target_os = "macos")]
        ventana.set_simple_fullscreen(true)?;
        #[cfg(not(target_os = "macos"))]
        ventana.set_fullscreen(true)?;
    }
    Ok(ventana)
}

/// En Mac, la pantalla completa «simple» tapa también la franja del notch: la interfaz deja arriba ese alto, que se le da
/// en `--manna-arriba` (CSS). Sin notch, o fuera de Mac, 0.
#[cfg(target_os = "macos")]
fn poner_arriba(w: &tauri::Webview) {
    let Ok(ns) = w.window().ns_window() else { return };
    // unsafe: `ns` es el NSWindow vivo de esta ventana; se lee en el hilo principal, donde corren estas llamadas.
    let arriba = unsafe { (*(ns as *const objc2_app_kit::NSWindow)).screen().map_or(0.0, |p| p.safeAreaInsets().top) };
    let _ = w.eval(format!("document.documentElement.style.setProperty('--manna-arriba', '{arriba}px')"));
}

#[cfg(not(target_os = "macos"))]
fn poner_arriba(_: &tauri::Webview) {}

// `--en-ventana`: una ventana normal, que no se llena ni se reacomoda.
static EN_VENTANA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cambiaron las pantallas (se conectó un televisor, otra resolución). En Mac la ventana principal no se reacomoda sola:
/// se sale de la pantalla completa, se lleva a la pantalla principal y se vuelve a llenar; después, el notch de nuevo.
pub fn reajustar_principal(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            // La ventana, no `get_webview_window`: con pestañas del navegador dentro, Tauri ya no la da como «ventana con vista».
            let Some(w) = h.get_window("principal") else { return };
            if EN_VENTANA.load(std::sync::atomic::Ordering::Relaxed) {
                return; // en `--en-ventana`, como esté
            }
            let _ = w.set_simple_fullscreen(false);
            if let Ok(Some(m)) = h.primary_monitor() {
                let _ = w.set_position(tauri::LogicalPosition::new(f64::from(m.position().x) / m.scale_factor(), f64::from(m.position().y) / m.scale_factor()));
            }
            let _ = w.set_simple_fullscreen(true);
        });
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            let h2 = h.clone();
            let _ = h.run_on_main_thread(move || {
                if let Some(w) = h2.get_webview("principal") {
                    poner_arriba(&w);
                }
            });
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Pide apagar el servidor; cuando termina, él cierra la app. Si se atascara, la app sale sola a los 15 s.
fn apagar(app: &AppHandle) {
    if let Some(arranque) = app.try_state::<Arranque>() {
        arranque.apagar();
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(15));
            std::process::exit(0);
        });
    } else {
        // Cerrada antes de que el servidor estuviera listo: no hay nada que guardar.
        app.exit(0);
    }
}
