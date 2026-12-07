//! Captura de una pestaña compartida (E7, parte 5; decisión 86): se captura un trozo de una ventana propia (el origen)
//! y se pinta, ajustado sin deformar y centrado, encima de todo en otra (el destino). Dos usos, nunca a la vez: mientras
//! el operador ve la pestaña en la ventana principal, de ese trozo a la proyección entera; y (V9) mientras la pestaña
//! está en la ventana de proyección, de esa ventana al rectángulo del Control donde se ve lo que está al aire (el
//! espejo). La implementación por sistema vive en `mac.rs` y `windows.rs` con la misma interfaz.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

use std::sync::OnceLock;

/// Un rectángulo de una ventana, en píxeles físicos y en coordenadas de su vista web principal (el mismo sistema que el
/// hueco de las pestañas, `Fisico` de navegador.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorte {
    pub x: i32,
    pub y: i32,
    pub ancho: u32,
    pub alto: u32,
}

type Aviso = Box<dyn Fn(String) + Send + Sync>;
static AVISO: OnceLock<Aviso> = OnceLock::new();

/// A quién avisar si la captura falla después de que `empezar` respondió bien (en Mac arranca sin esperar).
pub fn al_fallar(f: impl Fn(String) + Send + Sync + 'static) {
    let _ = AVISO.set(Box::new(f));
}

#[cfg(target_os = "macos")]
fn avisar(motivo: String) {
    if let Some(f) = AVISO.get() {
        f(motivo);
    }
}

#[cfg(target_os = "macos")]
pub use mac::{empezar, mostrar, parar};

#[cfg(windows)]
pub use windows::{empezar, mostrar, parar};

/// Empieza a capturar `recorte` de la ventana `origen` y lo pinta encima de todo en `destino`: entera, o en `donde`
/// (píxeles físicos de su área de cliente), ajustado sin deformar y centrado. Si ya captura entre las mismas ventanas,
/// solo cambia el recorte y el sitio (repetir lo mismo no hace nada). En el hilo principal.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn empezar(_origen: &tauri::Window, _recorte: Recorte, _destino: &tauri::Window, _donde: Option<Recorte>) -> Result<(), String> {
    Err("Compartir una pestaña solo funciona en Windows y en Mac.".into())
}

/// Esconde o vuelve a mostrar la imagen sin parar la captura.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn mostrar(_visible: bool) {}

/// Para la captura y quita la imagen. Sin captura, no hace nada.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn parar() {}
