//! Copias de vista previa a unos 360p para celulares (`server/modules/media/previews.js`): corren en la misma cola de
//! conversiones cediendo el paso a lo demás y las que nadie pide en 30 días se borran al abrir Manna.

use super::{
    clips::{sha1_hex, AccionPlan, ModoPista, Plan},
    conversion::{Convertidor, TareaConversion},
    imagenes::{borrar_en_medios, ruta_relativa_segura},
    Medios,
};
use crate::{
    ahora_ms, bloquear,
    modulos::{himnario::Himnario, proyeccion},
    App,
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CARPETA_PREVIA: &str = "vista-previa";
const VIEJA_MS: u64 = 30 * 86_400_000;
const TOCAR_MS: u64 = 86_400_000;
const ESPERA_MS: u64 = 2000;

#[derive(Clone)]
pub struct VistasPrevias(Arc<Interior>);

struct Interior {
    dir_medios: PathBuf,
    convertidor: Convertidor,
    pedidas: Mutex<HashSet<String>>,
    fallidas: Mutex<HashSet<String>>,
    turno: AtomicU64,
    cerrado: AtomicBool,
}

fn modificado_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// Clave única por archivo original (ruta, tamaño y fecha): si cambia el original, es otra copia.
pub fn clave_vista_previa(ruta: &str, tamano: u64, modificado: u64) -> String {
    let huella = sha1_hex(format!("{ruta}|{tamano}|{modificado}").as_bytes());
    huella[..20].to_string()
}

pub fn clave_de(archivo: &Path) -> Option<String> {
    let meta = fs::metadata(archivo).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some(clave_vista_previa(&archivo.to_string_lossy(), meta.len(), modificado_ms(&meta)))
}

/// Borra al arrancar las copias de vista previa sin uso durante más de 30 días.
fn limpiar_viejas(dir_medios: &Path, ahora: u64) {
    let carpeta = dir_medios.join(CARPETA_PREVIA);
    let Ok(entradas) = fs::read_dir(&carpeta) else {
        return;
    };
    for entrada in entradas.flatten() {
        let Ok(meta) = entrada.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if ahora.saturating_sub(modificado_ms(&meta)) > VIEJA_MS {
            let nombre = entrada.file_name().to_string_lossy().into_owned();
            borrar_en_medios(dir_medios, &format!("{CARPETA_PREVIA}/{nombre}"));
        }
    }
}

impl VistasPrevias {
    pub fn nuevo(dir_medios: PathBuf, convertidor: Convertidor) -> VistasPrevias {
        limpiar_viejas(&dir_medios, ahora_ms());
        VistasPrevias(Arc::new(Interior {
            dir_medios,
            convertidor,
            pedidas: Mutex::default(),
            fallidas: Mutex::default(),
            turno: AtomicU64::new(0),
            cerrado: AtomicBool::new(false),
        }))
    }

    pub fn url_para(&self, archivo: &Path) -> Option<String> {
        let clave = clave_de(archivo)?;
        let rel = format!("{CARPETA_PREVIA}/{clave}.mp4");
        let salida = ruta_relativa_segura(&self.0.dir_medios, &rel)?;
        salida.is_file().then(|| format!("/media/{rel}"))
    }

    /// Agrupa cambios seguidos al montar un orden antes de revisar qué copias faltan.
    pub fn revisar_pronto(&self, app: &App, medios: &Arc<Medios>) {
        if self.0.cerrado.load(SeqCst) {
            return;
        }
        let mio = self.0.turno.fetch_add(1, SeqCst) + 1;
        let vp = self.clone();
        let app = app.clone();
        let medios = medios.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(ESPERA_MS)).await;
            if vp.0.turno.load(SeqCst) == mio && !vp.0.cerrado.load(SeqCst) {
                vp.revisar(&app, &medios);
            }
        });
    }

    /// Revisa lo que está al aire y lo del orden en uso, de lo primero a lo último.
    pub fn revisar(&self, app: &App, medios: &Medios) {
        if !app.programas.tiene("ffmpeg") || self.0.cerrado.load(SeqCst) {
            return;
        }
        let mut elementos = Vec::new();
        let proy = app.estado.leer("projection");
        if !proy["item"].is_null() {
            let fuente = &proy["item"]["source"];
            let titulo = proy["item"]["title"].as_str().map(String::from);
            elementos.push((fuente["kind"].as_str().unwrap_or("").to_string(), fuente["data"].clone(), titulo));
        }
        let orden = app.estado.leer("order");
        for item in orden["items"].as_array().into_iter().flatten() {
            let titulo = item["title"].as_str().map(String::from);
            elementos.push((item["kind"].as_str().unwrap_or("").to_string(), item["data"].clone(), titulo));
        }

        let himnario = app.servicio::<Himnario>();
        for (kind, datos, titulo) in elementos {
            let candidato = match kind.as_str() {
                "video" | "youtube" => medios
                    .archivo_vista_previa(app, &datos)
                    .map(|ruta| (ruta, titulo.filter(|t| !t.is_empty()).unwrap_or_else(|| "Video".into()))),
                "song" => himnario
                    .as_ref()
                    .and_then(|h| h.archivo_vista_previa(app, &datos))
                    .map(|ruta| (ruta, titulo.filter(|t| !t.is_empty()).unwrap_or_else(|| "Himno".into()))),
                _ => None,
            };
            if let Some((ruta, nombre)) = candidato {
                self.hacer(app, &ruta, &nombre);
            }
        }
    }

    fn hacer(&self, app: &App, archivo: &Path, nombre: &str) {
        let Some(clave) = clave_de(archivo) else {
            return;
        };
        let rel = format!("{CARPETA_PREVIA}/{clave}.mp4");
        let Some(salida) = ruta_relativa_segura(&self.0.dir_medios, &rel) else {
            return;
        };
        if let Ok(meta) = fs::metadata(&salida) {
            // Sigue haciendo falta: se refresca la fecha pasado un día para no cambiar el ETag en cada paso.
            if ahora_ms().saturating_sub(modificado_ms(&meta)) > TOCAR_MS {
                if let Ok(f) = fs::File::options().write(true).open(&salida) {
                    let _ = f.set_modified(SystemTime::now());
                }
            }
            return;
        }
        if bloquear(&self.0.fallidas).contains(&clave) {
            return;
        }
        if !bloquear(&self.0.pedidas).insert(clave.clone()) {
            return;
        }
        let _ = fs::create_dir_all(self.0.dir_medios.join(CARPETA_PREVIA));

        let vp = self.clone();
        let app_fin = app.clone();
        let clave_fin = clave.clone();
        self.0.convertidor.encolar(
            app,
            TareaConversion {
                id: format!("previa-{clave}"),
                nombre: nombre.to_string(),
                entrada: archivo.to_path_buf(),
                salida,
                forma: "video",
                plan: Plan {
                    accion: AccionPlan::Transcodificar,
                    video: Some(ModoPista::VistaPrevia),
                    audio: None,
                },
                duracion: None,
                ancho: 0,
                callada: true,
                al_terminar: Box::new(move |res| {
                    bloquear(&vp.0.pedidas).remove(&clave_fin);
                    if res.ok {
                        proyeccion::refrescar(&app_fin);
                    } else if !res.cancelada {
                        bloquear(&vp.0.fallidas).insert(clave_fin);
                    }
                }),
            },
        );
    }

    pub fn cerrar(&self) {
        self.0.cerrado.store(true, SeqCst);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn clave_cambia_si_cambia_el_archivo_original() {
        let a = clave_vista_previa("/medios/video.mp4", 1000, 5000);
        let b = clave_vista_previa("/medios/video.mp4", 1001, 5000);
        let c = clave_vista_previa("/medios/video.mp4", 1000, 5001);
        assert_eq!(a.len(), 20);
        assert_ne!(a, b);
        assert_ne!(a, c);
    }
}
