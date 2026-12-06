//! Las tareas largas (`server/core/jobs.js`): convertir un video, descargar algo. Corren en segundo plano y publican su
//! avance y el tiempo que falta en el espacio `jobs`, sin hacer esperar a ninguna orden.
//!
//! `{ id, title, detail, owner, ref, quiet, state: 'running' | 'done' | 'error', progress, eta, error }`
use crate::{ahora_ms, bloquear, estado::Estado};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};

const PUBLICAR_MS: u64 = 250; // como mucho cuatro avisos por segundo
const VENTANA_MS: u64 = 12_000; // el ritmo se mide sobre los últimos segundos
const QUEDA_MS: u64 = 4000; // una tarea terminada se ve un momento y desaparece
const MAX_LISTADAS: usize = 30;

struct Ficha {
    vista: Value,
    muestras: Vec<(u64, f64)>,
}

#[derive(Clone)]
pub struct Tareas(Arc<Interior>);

struct Interior {
    lista: Mutex<Vec<Ficha>>,
    pendiente: AtomicBool,
    cerrada: AtomicBool,
    estado: Estado,
}

/// Segundos que faltan, a partir de muestras `(ms, avance de 0 a 1)` recientes. `None` si aún no se sabe.
pub fn estimar(m: &[(u64, f64)]) -> Option<u64> {
    let (&(t0, p0), &(t1, p1)) = (m.first()?, m.last()?);
    if t1.saturating_sub(t0) < 1500 || p1 <= p0 {
        return None;
    }
    let ritmo = (p1 - p0) / (t1 - t0) as f64;
    Some(((1.0 - p1) / ritmo / 1000.0).round().max(0.0) as u64)
}

impl Tareas {
    pub fn nuevo(estado: Estado) -> Tareas {
        estado.registrar("jobs", json!({ "list": [] }));
        Tareas(Arc::new(Interior { lista: Mutex::default(), pendiente: AtomicBool::new(false), cerrada: AtomicBool::new(false), estado }))
    }

    /// `callada`: no sale en la cola del culto; su avance lo muestra su módulo.
    pub fn iniciar(&self, titulo: &str, detalle: &str, dueno: Option<&str>, referencia: Option<&str>, callada: bool) -> Tarea {
        let id = crate::uuid();
        let vista = json!({ "id": id, "title": titulo, "detail": detalle, "owner": dueno, "ref": referencia, "quiet": callada, "state": "running", "progress": null, "eta": null, "error": null });
        {
            let mut l = bloquear(&self.0.lista);
            l.push(Ficha { vista, muestras: vec![] });
            // Las tareas con error se quedan hasta que alguien las descarta; se limita cuántas se guardan.
            while l.len() > MAX_LISTADAS {
                let Some(i) = l.iter().position(|f| f.vista["state"] != "running") else { break };
                l.remove(i);
            }
        }
        self.publicar_ya();
        Tarea { id, tareas: self.clone() }
    }

    /// Quita de la lista una tarea que ya terminó (bien o con error).
    pub fn descartar(&self, id: &str) {
        let quitada = {
            let mut l = bloquear(&self.0.lista);
            let antes = l.len();
            l.retain(|f| f.vista["id"] != id || f.vista["state"] == "running");
            l.len() != antes
        };
        if quitada {
            self.publicar_ya();
        }
    }

    pub fn lista(&self) -> Vec<Value> {
        bloquear(&self.0.lista).iter().map(|f| f.vista.clone()).collect()
    }

    pub fn cerrar(&self) {
        self.0.cerrada.store(true, SeqCst);
    }

    fn publicar_ya(&self) {
        self.0.pendiente.store(false, SeqCst);
        if !self.0.cerrada.load(SeqCst) {
            self.0.estado.poner("jobs", json!({ "list": self.lista() }));
        }
    }

    fn publicar(&self) {
        if !self.0.pendiente.swap(true, SeqCst) {
            // Desde un hilo que no es de tokio (el que lee la salida de un programa) se publica al momento.
            let Ok(rt) = tokio::runtime::Handle::try_current() else {
                self.publicar_ya();
                return;
            };
            let t = self.clone();
            rt.spawn(async move {
                tokio::time::sleep(Duration::from_millis(PUBLICAR_MS)).await;
                if t.0.pendiente.load(SeqCst) {
                    t.publicar_ya();
                }
            });
        }
    }

    /// Cambia una tarea que sigue en marcha. `false` si ya terminó o no está.
    fn cambiar(&self, id: &str, f: impl FnOnce(&mut Ficha)) -> bool {
        let mut l = bloquear(&self.0.lista);
        match l.iter_mut().find(|x| x.vista["id"] == id && x.vista["state"] == "running") {
            Some(x) => {
                f(x);
                true
            }
            None => false,
        }
    }
}

/// Una tarea en marcha, para quien la lanzó.
pub struct Tarea {
    pub id: String,
    tareas: Tareas,
}

impl Tarea {
    pub fn estado(&self) -> String {
        let l = bloquear(&self.tareas.0.lista);
        l.iter().find(|f| f.vista["id"] == self.id.as_str()).and_then(|f| f.vista["state"].as_str()).unwrap_or("done").into()
    }

    /// Cualquiera de los tres; el avance, de 0 a 1.
    pub fn avanzar(&self, progreso: Option<f64>, detalle: Option<&str>, titulo: Option<&str>) {
        let cambio = self.tareas.cambiar(&self.id, |f| {
            if let Some(d) = detalle {
                f.vista["detail"] = json!(d);
            }
            if let Some(t) = titulo.filter(|t| !t.is_empty()) {
                f.vista["title"] = json!(t);
            }
            if let Some(p) = progreso.filter(|p| p.is_finite()) {
                let (p, t) = (p.clamp(0.0, 1.0), ahora_ms());
                f.muestras.push((t, p));
                while f.muestras.len() > 2 && t.saturating_sub(f.muestras[0].0) > VENTANA_MS {
                    f.muestras.remove(0);
                }
                f.vista["progress"] = json!(p);
                f.vista["eta"] = json!(estimar(&f.muestras));
            }
        });
        if cambio {
            self.tareas.publicar();
        }
    }

    pub fn terminar(&self, detalle: Option<&str>) {
        let cambio = self.tareas.cambiar(&self.id, |f| {
            f.vista["state"] = json!("done");
            f.vista["progress"] = json!(1);
            f.vista["eta"] = json!(0);
            if let Some(d) = detalle {
                f.vista["detail"] = json!(d);
            }
        });
        if !cambio {
            return;
        }
        self.tareas.publicar_ya();
        let (tareas, id) = (self.tareas.clone(), self.id.clone());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(QUEDA_MS)).await;
            tareas.descartar(&id);
        });
    }

    pub fn fallar(&self, mensaje: &str) {
        let mensaje = if mensaje.is_empty() { "No se pudo completar." } else { mensaje };
        if self.tareas.cambiar(&self.id, |f| {
            f.vista["state"] = json!("error");
            f.vista["eta"] = Value::Null;
            f.vista["error"] = json!(mensaje);
        }) {
            self.tareas.publicar_ya();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tiempo_que_falta() {
        assert_eq!(estimar(&[]), None);
        assert_eq!(estimar(&[(0, 0.1), (1000, 0.2)]), None); // menos de 1,5 s
        assert_eq!(estimar(&[(0, 0.2), (2000, 0.2)]), None); // sin avance
        assert_eq!(estimar(&[(0, 0.0), (2000, 0.5)]), Some(2));
    }

    #[tokio::test]
    async fn una_tarea_de_principio_a_fin() {
        let estado = Estado::default();
        let tareas = Tareas::nuevo(estado.clone());
        let t = tareas.iniciar("Convertir", "", Some("media"), None, false);
        t.avanzar(Some(0.5), Some("a medias"), None);
        tareas.descartar(&t.id); // en marcha no se descarta
        assert_eq!(estado.leer("jobs")["list"][0]["state"], "running");
        t.fallar("");
        assert_eq!(estado.leer("jobs")["list"][0]["error"], "No se pudo completar.");
        assert_eq!(estado.leer("jobs")["list"][0]["detail"], "a medias");
        tareas.descartar(&t.id);
        assert_eq!(estado.leer("jobs")["list"], json!([]));
    }
}
