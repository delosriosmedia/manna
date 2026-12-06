//! La ventana de Manna rust (fase E3, secciones 4 y 7 de `docs/plan-escritorio-rust.md`): un solo proceso con el
//! servidor dentro. La ventana principal va a pantalla completa en la principal, con la clave del arranque, y la
//! proyección en la segunda pantalla si la hay. La interfaz (`web/`) no llama a Tauri.
//! `--en-ventana`: una ventana normal y sin tomar el foco, para probar sin tapar el escritorio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod navegador;
mod pantallas;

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

fn main() {
    #[cfg(windows)]
    atar_hijos();
    let en_ventana = std::env::args().any(|a| a == "--en-ventana");
    let app = tauri::Builder::default()
        .setup(move |app| {
            // La ventana (y WebView2, que tarda en arrancar) se crea ya, mientras el servidor busca otro Manna en la red
            // antes de abrir su puerto (cerca de 1 s): así los dos tiempos se pisan en vez de sumarse (E5, parte 1).
            let ventana = principal(app.handle(), en_ventana)?;
            let h = app.handle().clone();
            std::thread::spawn(move || {
                let salir = h.clone();
                match arrancar(move |_| salir.exit(0)) {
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
