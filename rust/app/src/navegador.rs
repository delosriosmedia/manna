//! Las pestañas del navegador integrado (E7, parte 1; sección 5 de `docs/plan-escritorio-rust.md`): cada una es una vista
//! web hija de la ventana principal (`nav-<id>`), con un perfil propio y fijo, sin depuración ni extensiones. Obedece al
//! servidor (`manna_servidor::modulos::navegador`) y le avisa de lo que pasa en cada vista. La que no está delante se
//! oculta y se duerme: en Mac la suspende WebKit; en Windows, `TrySuspend` de WebView2, que Tauri 2.13 no da.
//! Parte 2: una ventana emergente con tamaño (la de ingreso de Google) va en una ventana sin bordes del mismo perfil, que
//! se ve solo con su pestaña delante; lo demás (`target=_blank`) es una pestaña nueva. Parte 3: las descargas, a la
//! carpeta que da el servidor.
use manna_app::PREFIJO_NAVEGADOR;
use manna_servidor::{
    bloquear,
    modulos::navegador::{Hueco, Motor, Navegador, Paso},
    App,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc, Mutex,
    },
};
use tauri::{
    webview::{DownloadEvent, NewWindowFeatures, NewWindowResponse, PageLoadEvent, PlatformWebview, WebviewBuilder},
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Rect, Url, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

// Siempre el mismo (las sesiones quedan) y aparte del de la interfaz (regla 2).
const PERFIL: [u8; 16] = *b"manna-navegador1";
const VENTANA: &str = "principal";

/// Un hueco en píxeles físicos, como lo pide Windows (E1: wry convierte los lógicos con la escala de la vista hija).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fisico {
    x: i32,
    y: i32,
    ancho: u32,
    alto: u32,
}

fn fisico(h: Hueco, escala: f64) -> Fisico {
    let n = |v: f64| (v * escala).round();
    Fisico { x: n(h.x) as i32, y: n(h.y) as i32, ancho: n(h.ancho).max(1.0) as u32, alto: n(h.alto).max(1.0) as u32 }
}

/// El motor de Tauri. Todo lo hace en el hilo principal; lo único que guarda es la pestaña que dejó a la vista.
#[derive(Clone)]
pub struct Vistas {
    app: AppHandle,
    nav: Arc<Navegador>,
    puesta: Arc<Mutex<Option<(u64, Fisico)>>>,
    pendiente: Arc<AtomicBool>,
    /// Las emergentes abiertas: `(pestaña dueña, etiqueta)`.
    emergentes: Arc<Mutex<Vec<(u64, String)>>>,
    serie: Arc<AtomicU64>,
    /// Lo que se está bajando: dirección → número de la descarga (en Mac, al terminar no llega la ruta).
    bajando: Arc<Mutex<HashMap<String, u64>>>,
    /// Si una emergente toma el foco (en `--en-ventana`, no: es para probar sin tapar el escritorio).
    foco: bool,
}

/// Al arrancar el servidor: conecta el motor, o dice por qué este equipo no puede tener el navegador.
pub fn iniciar(app: &AppHandle, servidor: &App, foco: bool) {
    let Some(nav) = servidor.servicio::<Navegador>() else { return };
    if let Err(motivo) = se_puede() {
        return nav.no_disponible(motivo.into());
    }
    #[cfg(target_os = "macos")]
    if let Some(wv) = app.get_webview(VENTANA) {
        // unsafe: `inner()` es el WKWebView de la ventana principal, vivo durante `with_webview`.
        let _ = wv.with_webview(|w| unsafe { objc::atender_cierre(w.inner()) });
    }
    let vistas = Vistas { app: app.clone(), nav: nav.clone(), puesta: Arc::default(), pendiente: Arc::default(), emergentes: Arc::default(), serie: Arc::default(), bajando: Arc::default(), foco };
    app.manage(vistas.clone());
    nav.conectar(Arc::new(vistas));
}

/// La ventana cambió de tamaño o de pantalla: se vuelven a poner los límites (en Mac, una vista hija se queda pegada abajo).
pub fn recolocar(app: &AppHandle) {
    if let Some(v) = app.try_state::<Vistas>() {
        if let Some(p) = bloquear(&v.puesta).as_mut() {
            p.1 = Fisico::default();
        }
        v.colocar();
    }
}

impl Motor for Vistas {
    fn hacer(&self, id: u64, paso: Paso) {
        let v = self.clone();
        let _ = self.app.run_on_main_thread(move || v.paso(id, paso));
    }

    fn colocar(&self) {
        if self.pendiente.swap(true, SeqCst) {
            return;
        }
        let v = self.clone();
        let _ = self.app.run_on_main_thread(move || {
            v.pendiente.store(false, SeqCst);
            v.aplicar();
        });
    }
}

impl Vistas {
    fn vista(&self, id: u64) -> Option<Webview> {
        self.app.get_webview(&format!("{PREFIJO_NAVEGADOR}{id}"))
    }

    fn paso(&self, id: u64, paso: Paso) {
        if let Paso::Abrir(url) = paso {
            return self.abrir(id, url);
        }
        let Some(wv) = self.vista(id) else { return };
        let hecho = match paso {
            Paso::Ir(url) => wv.navigate(url),
            Paso::Recargar => wv.reload(),
            Paso::Atras => wv.with_webview(|w| mover(&w, true)),
            Paso::Adelante => wv.with_webview(|w| mover(&w, false)),
            Paso::Cerrar => {
                // Sus emergentes se van con ella.
                self.cerrar_emergentes(|d| d == id);
                wv.close()
            }
            Paso::Abrir(_) => Ok(()),
        };
        if let Err(e) = hecho {
            eprintln!("El navegador no pudo hacer eso en la pestaña {id}: {e}");
        }
    }

    fn abrir(&self, id: u64, url: Url) {
        let (n1, n2, n3, v1, v2) = (self.nav.clone(), self.nav.clone(), self.nav.clone(), self.clone(), self.clone());
        let b = WebviewBuilder::new(format!("{PREFIJO_NAVEGADOR}{id}"), WebviewUrl::External(url))
            .profile_identifier(PERFIL)
            .devtools(false)
            .focused(false)
            // Regla 3: también lo que la página pida por su cuenta (un enlace, una redirección, un marco en Mac).
            .on_navigation(move |u| !n1.de_manna(u))
            .on_page_load(move |wv, p| {
                let (url, cargando) = (p.url().to_string(), p.event() == PageLoadEvent::Started);
                n2.pestana(id, |t| {
                    t.url = url;
                    t.cargando = cargando;
                });
                historial(&wv, id, &n2);
            })
            // Una página que cambia de dirección sin cargar (YouTube) también cambia de título.
            .on_document_title_changed(move |wv, titulo| {
                let url = wv.url().map(|u| u.to_string()).ok();
                n3.pestana(id, |t| {
                    t.titulo = titulo;
                    t.url = url.unwrap_or_else(|| t.url.clone());
                });
                historial(&wv, id, &n3);
            })
            .on_new_window(move |u, f| v1.emergente(id, u, f))
            .on_download(move |_, e| v2.descarga(e));
        #[cfg(target_os = "macos")]
        let b = b.background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Suspend);
        let creada = match self.app.get_window(VENTANA) {
            Some(w) => w.add_child(b, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)),
            None => Err(tauri::Error::WindowNotFound),
        };
        match creada {
            Ok(wv) => {
                let _ = wv.hide();
                self.aplicar();
            }
            Err(e) => {
                eprintln!("No se pudo abrir la pestaña {id}: {e}");
                self.nav.quitar(id);
            }
        }
    }

    /// Deja a la vista la pestaña que dice el servidor, en su hueco, y oculta la de antes. Solo toca lo que cambió:
    /// primero se muestra la nueva y después se oculta la vieja, para que no parpadee el fondo.
    fn aplicar(&self) {
        let Some(escala) = self.app.get_window(VENTANA).and_then(|w| w.scale_factor().ok()) else { return };
        let nueva = self.nav.delante().map(|(id, h)| (id, fisico(h, escala))).filter(|(id, _)| self.vista(*id).is_some());
        let antes = std::mem::replace(&mut *bloquear(&self.puesta), nueva);
        if nueva == antes {
            return;
        }
        if let Some((id, f)) = nueva {
            if let Some(wv) = self.vista(id) {
                let _ = wv.set_bounds(Rect { position: PhysicalPosition::new(f.x, f.y).into(), size: PhysicalSize::new(f.ancho, f.alto).into() });
                if antes.map(|a| a.0) != Some(id) {
                    let _ = wv.show();
                }
            }
        }
        if let Some((id, _)) = antes.filter(|a| Some(a.0) != nueva.map(|n| n.0)) {
            if let Some(wv) = self.vista(id) {
                let _ = wv.hide();
                dormir(&wv);
            }
        }
        // Las emergentes: con el navegador cerrado, se cierran; si no, se ven solo las de la pestaña de delante.
        let delante = nueva.map(|n| n.0);
        if !self.nav.visible() {
            self.cerrar_emergentes(|_| true);
        } else if delante != antes.map(|a| a.0) {
            let emergentes = bloquear(&self.emergentes).clone();
            for (dueña, etiqueta) in emergentes {
                if let Some(w) = self.app.get_webview_window(&etiqueta) {
                    let _ = if Some(dueña) == delante { w.show() } else { w.hide() };
                }
            }
        }
    }

    fn cerrar_emergentes(&self, de: impl Fn(u64) -> bool) {
        let cuales: Vec<String> = bloquear(&self.emergentes).iter().filter(|(d, _)| de(*d)).map(|(_, e)| e.clone()).collect();
        for etiqueta in cuales {
            if let Some(w) = self.app.get_webview_window(&etiqueta) {
                let _ = w.destroy();
            }
        }
    }

    /// Lo que pide una página al abrir otra ventana. Solo la pestaña de delante abre algo, y nunca una dirección de Manna.
    fn emergente(&self, dueña: u64, url: Url, rasgos: NewWindowFeatures) -> NewWindowResponse<tauri::Wry> {
        if self.nav.de_manna(&url) || self.nav.delante().map(|d| d.0) != Some(dueña) {
            return NewWindowResponse::Deny;
        }
        if rasgos.size().is_none() && rasgos.position().is_none() {
            let nav = self.nav.clone();
            // Fuera de este aviso del motor: crear una vista dentro de él se traba en Windows (wry 583).
            tauri::async_runtime::spawn(async move { nav.abrir_desde_pagina(&url) });
            return NewWindowResponse::Deny;
        }
        match self.crear_emergente(dueña, rasgos) {
            Ok(window) => NewWindowResponse::Create { window },
            Err(e) => {
                eprintln!("No se pudo abrir la ventana emergente: {e}");
                NewWindowResponse::Deny
            }
        }
    }

    /// Con `window_features` la ventana nueva usa la configuración que da el motor: el mismo perfil y el vínculo con la
    /// página que la abrió (`window.opener`), que el ingreso con Google necesita.
    fn crear_emergente(&self, dueña: u64, rasgos: NewWindowFeatures) -> tauri::Result<WebviewWindow> {
        let etiqueta = format!("{PREFIJO_NAVEGADOR}{dueña}-{}", self.serie.fetch_add(1, SeqCst) + 1);
        let vacia = Url::parse("about:blank").map_err(tauri::Error::InvalidUrl)?;
        let (n, v1, v2) = (self.nav.clone(), self.clone(), self.clone());
        let b = WebviewWindowBuilder::new(&self.app, &etiqueta, WebviewUrl::External(vacia))
            .window_features(rasgos)
            .profile_identifier(PERFIL)
            .devtools(false)
            .title("Manna")
            .decorations(false)
            .focused(self.foco)
            .on_navigation(move |u| !n.de_manna(u))
            .on_new_window(move |u, f| v1.emergente(dueña, u, f))
            .on_download(move |_, e| v2.descarga(e));
        // Encima de la ventana principal, también a pantalla completa, y se va con ella.
        let principal = self.app.get_window(VENTANA);
        #[cfg(target_os = "macos")]
        let b = match principal.as_ref().and_then(|w| w.ns_window().ok()) {
            Some(p) => b.parent_raw(p),
            None => b,
        };
        #[cfg(windows)]
        let b = match principal.as_ref().and_then(|w| w.hwnd().ok()) {
            Some(h) => b.owner_raw(h),
            None => b,
        };
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = principal;
        let ventana = b.build()?;
        let (lista, quitar) = (self.emergentes.clone(), etiqueta.clone());
        ventana.on_window_event(move |e| {
            if matches!(e, WindowEvent::Destroyed) {
                bloquear(&lista).retain(|(_, et)| *et != quitar);
            }
        });
        bloquear(&self.emergentes).push((dueña, etiqueta));
        Ok(ventana)
    }

    /// Una descarga va a la carpeta que da el servidor; al terminar se le avisa desde tokio (su tarea lo necesita).
    fn descarga(&self, e: DownloadEvent<'_>) -> bool {
        match e {
            DownloadEvent::Requested { url, destination } => {
                let sugerido = destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let Some((id, ruta)) = self.nav.descarga_pedida(&sugerido) else { return false };
                *destination = ruta;
                // shortcut: dos descargas a la vez de la misma dirección se confunden al terminar; poco probable en un culto.
                bloquear(&self.bajando).insert(url.to_string(), id);
                true
            }
            DownloadEvent::Finished { url, success, .. } => {
                if let Some(id) = bloquear(&self.bajando).remove(url.as_str()) {
                    let nav = self.nav.clone();
                    tauri::async_runtime::spawn(async move { nav.descarga_terminada(id, success) });
                }
                true
            }
            _ => true,
        }
    }
}

/// Duerme una pestaña ya oculta (decisión 90): deja de gastar procesador y suelta memoria; WebView2 la despierta solo al
/// volver a mostrarla.
#[cfg(windows)]
fn dormir(wv: &Webview) {
    let _ = wv.with_webview(|w| {
        use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler};
        use windows_core::Interface;
        // unsafe: COM de WebView2 en el hilo principal, donde corre `with_webview`.
        unsafe {
            let Ok(core) = w.controller().CoreWebView2() else { return };
            let Ok(core3) = core.cast::<ICoreWebView2_3>() else { return };
            let _ = core3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
        }
    });
}

#[cfg(not(windows))]
fn dormir(_: &Webview) {}

/// Si la pestaña puede ir atrás o adelante, preguntado al motor: la página no puede mentir sobre eso.
fn historial(wv: &Webview, id: u64, nav: &Arc<Navegador>) {
    let nav = nav.clone();
    let _ = wv.with_webview(move |w| {
        if let Some((atras, adelante)) = puede_moverse(&w) {
            nav.pestana(id, |t| {
                t.atras = atras;
                t.adelante = adelante;
            });
        }
    });
}

// Tauri 2.13 no da el WKWebView con tipo fuera de Android: se le habla con `objc_msgSend`, de libobjc del sistema.
#[cfg(target_os = "macos")]
mod objc {
    use std::ffi::{c_char, c_void, CStr};

    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn sel_registerName(nombre: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    type ASi = unsafe extern "C" fn(*mut c_void, *const c_void) -> i8;
    type AObjeto = unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void;

    /// Un mensaje sin argumentos que devuelve un BOOL. `objeto` tiene que estar vivo y entender `selector`.
    pub unsafe fn si(objeto: *mut c_void, selector: &CStr) -> bool {
        let f = std::mem::transmute::<unsafe extern "C" fn(), ASi>(objc_msgSend);
        f(objeto, sel_registerName(selector.as_ptr())) != 0
    }

    /// Un mensaje sin argumentos que devuelve un objeto (o nulo).
    pub unsafe fn mandar(objeto: *mut c_void, selector: &CStr) -> *mut c_void {
        let f = std::mem::transmute::<unsafe extern "C" fn(), AObjeto>(objc_msgSend);
        f(objeto, sel_registerName(selector.as_ptr()))
    }

    #[link(name = "objc", kind = "dylib")]
    extern "C" {
        fn object_getClass(objeto: *mut c_void) -> *mut c_void;
        fn class_addMethod(clase: *mut c_void, selector: *const c_void, imp: *const c_void, tipos: *const c_char) -> i8;
    }

    /// WebKit pide `webViewDidClose:` cuando una emergente hace `window.close()` (el ingreso con Google, al terminar); wry
    /// 0.58 no lo atiende y la ventana, sin bordes, se quedaría. Se le añade a la clase de su delegado (la de `vista`, que
    /// es la de todas): cierra la ventana de esa vista. `vista` tiene que ser un WKWebView de wry, vivo.
    pub unsafe fn atender_cierre(vista: *mut c_void) {
        extern "C" fn cerrada(_yo: *mut c_void, _sel: *const c_void, vista: *mut c_void) {
            // unsafe: WebKit da su vista viva; `window` y `close` son de NSView y NSWindow, en el hilo principal.
            unsafe {
                let ventana = mandar(vista, c"window");
                if !ventana.is_null() {
                    mandar(ventana, c"close");
                }
            }
        }
        let delegado = mandar(vista, c"UIDelegate");
        if delegado.is_null() {
            return eprintln!("La vista no tiene delegado de WebKit: una ventana emergente no se cerrará sola.");
        }
        // Añadir un método a una clase ya registrada; si ya lo tiene, no hace nada.
        class_addMethod(object_getClass(delegado), sel_registerName(c"webViewDidClose:".as_ptr()), cerrada as *const c_void, c"v@:@".as_ptr());
    }
}

// unsafe: `inner()` es el WKWebView de wry, vivo mientras dura `with_webview`, que corre en el hilo principal.
#[cfg(target_os = "macos")]
fn puede_moverse(w: &PlatformWebview) -> Option<(bool, bool)> {
    unsafe { Some((objc::si(w.inner(), c"canGoBack"), objc::si(w.inner(), c"canGoForward"))) }
}

#[cfg(target_os = "macos")]
fn mover(w: &PlatformWebview, atras: bool) {
    // unsafe: como arriba.
    unsafe {
        objc::mandar(w.inner(), if atras { c"goBack" } else { c"goForward" });
    }
}

// unsafe: llamadas COM de WebView2 sobre el controlador vivo que da `with_webview`, en el hilo principal.
#[cfg(windows)]
fn puede_moverse(w: &PlatformWebview) -> Option<(bool, bool)> {
    unsafe {
        let wv = w.controller().CoreWebView2().ok()?;
        let (mut atras, mut adelante) = (Default::default(), Default::default());
        wv.CanGoBack(&mut atras).ok()?;
        wv.CanGoForward(&mut adelante).ok()?;
        Some((atras.as_bool(), adelante.as_bool()))
    }
}

#[cfg(windows)]
fn mover(w: &PlatformWebview, atras: bool) {
    // unsafe: como arriba.
    unsafe {
        if let Ok(wv) = w.controller().CoreWebView2() {
            let _ = if atras { wv.GoBack() } else { wv.GoForward() };
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn puede_moverse(_: &PlatformWebview) -> Option<(bool, bool)> {
    None
}

#[cfg(not(any(target_os = "macos", windows)))]
fn mover(_: &PlatformWebview, _: bool) {}

/// El número mayor de una versión («14.6.1» → 14).
fn mayor(version: &str) -> Option<u32> {
    version.trim().split('.').next()?.parse().ok()
}

// Antes de macOS 14, wry usa sin avisar el almacén de la interfaz: las pestañas no tendrían su perfil (regla 2).
#[cfg(target_os = "macos")]
fn se_puede() -> Result<(), &'static str> {
    let salida = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output().ok();
    let version = salida.map(|s| String::from_utf8_lossy(&s.stdout).into_owned()).unwrap_or_default();
    if mayor(&version).is_some_and(|m| m >= 14) { Ok(()) } else { Err("El navegador de Manna necesita macOS 14 o más nuevo.") }
}

// Con WebView2 anterior a la 101, `profile_identifier` se ignora sin avisar: las pestañas usarían el perfil de la interfaz.
#[cfg(windows)]
fn se_puede() -> Result<(), &'static str> {
    let version = tauri::webview_version().unwrap_or_default();
    if mayor(&version).is_some_and(|m| m >= 101) { Ok(()) } else { Err("El navegador de Manna necesita WebView2 101 o más nuevo: actualiza Microsoft Edge WebView2.") }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn se_puede() -> Result<(), &'static str> {
    Err("El navegador de Manna solo funciona en Windows y en Mac.")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_version_y_el_hueco_en_pixeles_fisicos() {
        assert_eq!(mayor("14.6.1\n"), Some(14));
        assert_eq!(mayor("131.0.2903.70"), Some(131));
        assert_eq!(mayor(""), None);
        let h = Hueco { x: 10.4, y: 48.5, ancho: 1280.0, alto: 0.2 };
        assert_eq!(fisico(h, 1.5), Fisico { x: 16, y: 73, ancho: 1920, alto: 1 });
        assert_ne!(fisico(h, 1.0), Fisico::default());
    }
}
