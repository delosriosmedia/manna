//! Captura de una pestaña compartida (E7, parte 5; decisión 86): mientras el operador ve la pestaña en la ventana
//! principal, se captura ese trozo y se pinta encima de todo en la ventana de proyección. La implementación por sistema
//! vive en `mac.rs` y `windows.rs` con la misma interfaz.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

/// Trozo de la ventana principal que se captura, en píxeles físicos y en coordenadas de su vista web principal
/// (el mismo sistema que el hueco de las pestañas, `Fisico` de navegador.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorte {
    pub x: i32,
    pub y: i32,
    pub ancho: u32,
    pub alto: u32,
}

#[cfg(target_os = "macos")]
pub use mac::{empezar, mostrar, parar};

#[cfg(windows)]
pub use windows::{empezar, mostrar, parar};

/// Empieza a capturar `recorte` de la ventana `principal` y lo pinta encima de todo en la ventana `proyeccion`, ajustado
/// sin deformar y centrado. Si ya captura, solo cambia el recorte (repetir el mismo no hace nada). En el hilo principal.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn empezar(_principal: &tauri::Window, _proyeccion: &tauri::Window, _recorte: Recorte) -> Result<(), String> {
    Err("Compartir una pestaña solo funciona en Windows y en Mac.".into())
}

/// Esconde o vuelve a mostrar la imagen sin parar la captura.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn mostrar(_visible: bool) {}

/// Para la captura y quita la imagen. Sin captura, no hace nada.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn parar() {}
