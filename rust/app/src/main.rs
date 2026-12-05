//! La ventana de Manna rust (fase E3, secciones 4 y 7 de `docs/plan-escritorio-rust.md`): un solo proceso con el
//! servidor dentro. La ventana principal va a pantalla completa en la principal, con la clave del arranque, y la
//! proyección en la segunda pantalla si la hay. La interfaz (`web/`) no llama a Tauri.
//! `--en-ventana`: una ventana normal y sin tomar el foco, para probar sin tapar el escritorio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use manna_servidor::ventana::{arrancar, Arranque};
use std::time::Duration;
use tauri::{AppHandle, Manager, PhysicalPosition, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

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
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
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
            let h = app.handle().clone();
            let arranque = arrancar(move |_| h.exit(0))?;
            principal(app.handle(), &arranque, en_ventana)?;
            proyeccion(app.handle(), arranque.puerto)?;
            app.manage(arranque);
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

fn principal(app: &AppHandle, arranque: &Arranque, en_ventana: bool) -> tauri::Result<()> {
    // La dirección de un solo uso deja la cookie de la clave y lleva a /control (sección 4).
    let entrada = Url::parse(&arranque.entrada).expect("el servidor da una dirección válida");
    let mut ventana = WebviewWindowBuilder::new(app, "principal", WebviewUrl::External(entrada)).title("Manna");
    if en_ventana {
        ventana = ventana.inner_size(1000.0, 700.0).focused(false);
    }
    let ventana = ventana.build()?;
    let h = app.clone();
    ventana.on_window_event(move |e| {
        if matches!(e, WindowEvent::Destroyed) {
            apagar(&h);
        }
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
    Ok(())
}

/// Solo con una segunda pantalla (como Manna web). Se crea y después se lleva a su pantalla: pedir la pantalla
/// completa al crearla falla en Windows (issue 11307). Las posiciones son en píxeles físicos, con cualquier escala.
fn proyeccion(app: &AppHandle, puerto: u16) -> tauri::Result<()> {
    if std::env::var_os("MANNA_SIN_VENTANA").is_some_and(|v| !v.is_empty()) {
        return Ok(());
    }
    let primera = app.primary_monitor()?.map(|m| *m.position());
    let Some(segunda) = app.available_monitors()?.into_iter().find(|m| Some(*m.position()) != primera) else {
        return Ok(());
    };
    let url = Url::parse(&format!("http://127.0.0.1:{puerto}/proyeccion")).expect("dirección válida");
    let ventana = WebviewWindowBuilder::new(app, "proyeccion", WebviewUrl::External(url)).title("Proyección").decorations(false).focused(false).build()?;
    let p = segunda.position();
    ventana.set_fullscreen_on_monitor(PhysicalPosition::new(f64::from(p.x), f64::from(p.y)))
}

/// Pide apagar el servidor; cuando termina, él cierra la app. Si se atascara, la app sale sola a los 15 s.
fn apagar(app: &AppHandle) {
    if let Some(arranque) = app.try_state::<Arranque>() {
        arranque.apagar();
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(15));
            std::process::exit(0);
        });
    }
}
