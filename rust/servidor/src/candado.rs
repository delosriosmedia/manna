//! Una sola copia de Manna por carpeta de datos. En Nueva Vida (2026-12-05), tres clics en el icono abrieron tres
//! Manna web con los mismos datos, que se peleaban la proyección. Aquí es un candado del sistema sobre
//! `<datos>/manna.lock`: lo suelta el sistema al terminar el proceso, también si Manna se cae.
use std::{
    fs::{self, OpenOptions, TryLockError},
    io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const PUERTO: &str = "manna-puerto.txt";

pub enum Copia {
    /// Este proceso tiene los datos.
    Unica,
    /// Ya hay otro Manna con estos datos; su puerto, si lo abrió a tiempo.
    Otra(Option<u16>),
}

/// Toma el candado. Tras un reinicio espera a que lo suelte la copia anterior, que se está cerrando.
pub fn tomar(datos: &Path, tras_reinicio: bool) -> io::Result<Copia> {
    fs::create_dir_all(datos)?;
    let archivo = OpenOptions::new().write(true).create(true).truncate(false).open(datos.join("manna.lock"))?;
    let hasta = Instant::now() + if tras_reinicio { Duration::from_secs(15) } else { Duration::ZERO };
    loop {
        match archivo.try_lock() {
            Ok(()) => {
                let _ = fs::remove_file(datos.join(PUERTO)); // de un arranque anterior
                // Queda tomado hasta que termine el proceso.
                std::mem::forget(archivo);
                return Ok(Copia::Unica);
            }
            Err(TryLockError::WouldBlock) if Instant::now() < hasta => thread::sleep(Duration::from_millis(100)),
            Err(TryLockError::WouldBlock) => return Ok(Copia::Otra(esperar_puerto(datos))),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// Lo anota quien tiene el candado al abrir su puerto, para que otra copia muestre su control.
pub fn anotar_puerto(datos: &Path, puerto: u16) -> io::Result<()> {
    fs::write(datos.join(PUERTO), puerto.to_string())
}

/// El otro puede estar arrancando todavía (pasa con dos clics seguidos): se le da un rato para abrir su puerto.
fn esperar_puerto(datos: &Path) -> Option<u16> {
    let hasta = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(p) = fs::read_to_string(datos.join(PUERTO)).ok().and_then(|t| t.trim().parse().ok()) {
            return Some(p);
        }
        if Instant::now() >= hasta {
            return None;
        }
        thread::sleep(Duration::from_millis(200));
    }
}
