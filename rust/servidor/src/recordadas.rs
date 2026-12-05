//! Órdenes recordadas (sección 8, punto 5 de `docs/plan-escritorio-rust.md`): evita aplicar dos veces una orden cuya
//! respuesta se perdió en un corte de red y permite preguntar si ya terminó.
use crate::{bloquear, http::HttpError};
use axum::http::StatusCode;
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::watch, time::Instant};

const DURACION: Duration = Duration::from_secs(10 * 60);
const TOPE: usize = 5000;
const ESPERA_CONSULTA: Duration = Duration::from_secs(10);
const CLAVE_USADA: &str = "Esa clave de orden ya se usó.";

/// Respuesta guardada de una orden con clave (también si devolvió un error HTTP).
#[derive(Clone, Debug, PartialEq)]
pub struct Guardada {
    pub estado: StatusCode,
    pub cuerpo: Value,
}

enum EstadoEntrada {
    EnCurso(watch::Receiver<Option<Guardada>>),
    Terminada(Guardada),
}

struct Entrada {
    orden: u64,
    cuando: Instant,
    sesion: Option<String>,
    estado: EstadoEntrada,
}

#[derive(Default)]
struct Mapa {
    serie: u64,
    por_clave: HashMap<String, Entrada>,
    // Orden de entrada o cierre: permite olvidar las más viejas sin recorrer todo el mapa.
    cola: VecDeque<(u64, String)>,
}

struct Interior {
    duracion: Duration,
    tope: usize,
    mapa: Mutex<Mapa>,
}

#[derive(Clone)]
pub struct Recordadas(Arc<Interior>);

impl Default for Recordadas {
    fn default() -> Recordadas {
        Recordadas::nuevo(DURACION, TOPE)
    }
}

/// De 16 a 64 caracteres `[A-Za-z0-9-]`.
pub fn clave_valida(clave: &str) -> bool {
    (16..=64).contains(&clave.len()) && clave.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn vencida(entrada: &Entrada, ahora: Instant, duracion: Duration) -> bool {
    matches!(entrada.estado, EstadoEntrada::Terminada(_))
        && ahora.saturating_duration_since(entrada.cuando) >= duracion
}

impl Mapa {
    fn limpiar_frente(&mut self, ahora: Instant, duracion: Duration) {
        while let Some((orden, clave)) = self.cola.front() {
            let estado = self.por_clave.get(clave).filter(|e| e.orden == *orden).map(|e| vencida(e, ahora, duracion));
            match estado {
                None => {
                    self.cola.pop_front();
                }
                Some(true) => {
                    if let Some((_, k)) = self.cola.pop_front() {
                        self.por_clave.remove(&k);
                    }
                }
                Some(false) => break,
            }
        }
    }

    fn hacer_hueco(&mut self, ahora: Instant, duracion: Duration, tope: usize) {
        self.limpiar_frente(ahora, duracion);
        if tope == 0 || self.por_clave.len() < tope {
            return;
        }
        self.por_clave.retain(|_, e| !vencida(e, ahora, duracion));
        self.cola.retain(|(o, k)| self.por_clave.get(k).is_some_and(|e| e.orden == *o));
        // Al pasar del tope se olvidan primero las ya terminadas antes que una orden en curso.
        while self.por_clave.len() >= tope {
            let pos = self
                .cola
                .iter()
                .position(|(o, k)| {
                    self.por_clave
                        .get(k)
                        .is_some_and(|e| e.orden == *o && matches!(e.estado, EstadoEntrada::Terminada(_)))
                })
                .or_else(|| (!self.cola.is_empty()).then_some(0));
            let Some(i) = pos else { break };
            if let Some((_, clave)) = self.cola.remove(i) {
                self.por_clave.remove(&clave);
            }
        }
    }
}

enum Paso {
    Nueva {
        orden: u64,
        tx: watch::Sender<Option<Guardada>>,
        rx: watch::Receiver<Option<Guardada>>,
    },
    Esperar(watch::Receiver<Option<Guardada>>),
    Lista(Guardada),
}

/// Si la tarea en curso falla con pánico, limpia la clave para que no quede trabada.
struct EnCurso {
    recordadas: Recordadas,
    clave: String,
    orden: u64,
    tx: Option<watch::Sender<Option<Guardada>>>,
}

impl EnCurso {
    fn terminar(&mut self, respuesta: Guardada) {
        let Some(tx) = self.tx.take() else { return };
        {
            let mut m = bloquear(&self.recordadas.0.mapa);
            let nueva_orden = m.serie + 1;
            let actualizada = if let Some(e) = m.por_clave.get_mut(&self.clave).filter(|e| e.orden == self.orden) {
                e.orden = nueva_orden;
                e.cuando = Instant::now();
                e.estado = EstadoEntrada::Terminada(respuesta.clone());
                true
            } else {
                false
            };
            if actualizada {
                m.serie = nueva_orden;
                m.cola.push_back((nueva_orden, self.clave.clone()));
            }
        }
        let _ = tx.send(Some(respuesta));
    }
}

impl Drop for EnCurso {
    fn drop(&mut self) {
        if self.tx.take().is_some() {
            let mut m = bloquear(&self.recordadas.0.mapa);
            if m.por_clave.get(&self.clave).is_some_and(|e| e.orden == self.orden) {
                m.por_clave.remove(&self.clave);
            }
        }
    }
}

async fn esperar(rx: &mut watch::Receiver<Option<Guardada>>) -> Result<Guardada, HttpError> {
    rx.wait_for(Option::is_some)
        .await
        .ok()
        .and_then(|v| v.clone())
        .ok_or_else(|| HttpError::interno("la orden en curso terminó sin respuesta"))
}

impl Recordadas {
    pub fn nuevo(duracion: Duration, tope: usize) -> Recordadas {
        Recordadas(Arc::new(Interior { duracion, tope, mapa: Mutex::default() }))
    }

    /// Ejecuta la orden en una tarea aparte si la clave es nueva, devuelve la guardada si ya terminó o espera si sigue en curso.
    pub async fn ejecutar<F, R>(&self, clave: &str, sesion: Option<String>, f: F) -> Result<Guardada, HttpError>
    where
        F: FnOnce() -> R,
        R: Future<Output = Guardada> + Send + 'static,
    {
        let paso = {
            let mut m = bloquear(&self.0.mapa);
            let ahora = Instant::now();
            if m.por_clave.get(clave).is_some_and(|e| vencida(e, ahora, self.0.duracion)) {
                m.por_clave.remove(clave);
            }
            if let Some(e) = m.por_clave.get(clave) {
                if e.sesion != sesion {
                    return Err(HttpError::new(409, CLAVE_USADA));
                }
                match &e.estado {
                    EstadoEntrada::Terminada(g) => Paso::Lista(g.clone()),
                    EstadoEntrada::EnCurso(rx) => Paso::Esperar(rx.clone()),
                }
            } else {
                m.hacer_hueco(ahora, self.0.duracion, self.0.tope);
                m.serie += 1;
                let orden = m.serie;
                let (tx, rx) = watch::channel(None);
                if self.0.tope > 0 {
                    let k = clave.to_owned();
                    m.por_clave.insert(
                        k.clone(),
                        Entrada { orden, cuando: ahora, sesion, estado: EstadoEntrada::EnCurso(rx.clone()) },
                    );
                    m.cola.push_back((orden, k));
                }
                Paso::Nueva { orden, tx, rx }
            }
        };
        match paso {
            Paso::Lista(g) => Ok(g),
            Paso::Esperar(mut rx) => esperar(&mut rx).await,
            Paso::Nueva { orden, tx, mut rx } => {
                // La tarea corre aparte para terminar aunque el celular pierda la conexión a medias.
                let mut guardia = EnCurso { recordadas: self.clone(), clave: clave.to_owned(), orden, tx: Some(tx) };
                let fut = f();
                tokio::spawn(async move {
                    let respuesta = fut.await;
                    guardia.terminar(respuesta);
                });
                esperar(&mut rx).await
            }
        }
    }

    /// `true` si esa sesión mandó esa clave y ya terminó (espera hasta 10 s si sigue en curso).
    pub async fn hecha(&self, clave: &str, sesion: Option<&str>) -> bool {
        self.hecha_en(clave, sesion, ESPERA_CONSULTA).await
    }

    async fn hecha_en(&self, clave: &str, sesion: Option<&str>, espera: Duration) -> bool {
        let mut rx = {
            let mut m = bloquear(&self.0.mapa);
            let ahora = Instant::now();
            if m.por_clave.get(clave).is_some_and(|e| vencida(e, ahora, self.0.duracion)) {
                m.por_clave.remove(clave);
                return false;
            }
            let Some(e) = m.por_clave.get(clave) else {
                return false;
            };
            if e.sesion.as_deref() != sesion {
                return false;
            }
            match &e.estado {
                EstadoEntrada::Terminada(_) => return true,
                EstadoEntrada::EnCurso(rx) => rx.clone(),
            }
        };
        let listo = tokio::time::timeout(espera, rx.wait_for(Option::is_some)).await;
        matches!(listo, Ok(Ok(_)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use tokio::sync::oneshot;

    fn ok(n: u64) -> Guardada {
        Guardada { estado: StatusCode::OK, cuerpo: json!({ "result": n }) }
    }

    #[test]
    fn valida_el_formato_de_la_clave() {
        assert!(!clave_valida(""));
        assert!(!clave_valida("123456789012345"));
        assert!(clave_valida("1234567890123456"));
        assert!(clave_valida("abcdef0123456789-ABCDEF0123456789"));
        assert!(clave_valida(&"a".repeat(64)));
        assert!(!clave_valida(&"a".repeat(65)));
        assert!(!clave_valida("123456789012345_"));
        assert!(!clave_valida("123456789012345 "));
        assert!(!clave_valida("123456789012345ñ"));
    }

    #[tokio::test]
    async fn misma_clave_dos_veces_seguidas_ejecuta_una_vez() {
        let rec = Recordadas::nuevo(Duration::from_secs(60), 10);
        let veces = Arc::new(AtomicUsize::new(0));
        let clave = "clave-repetida-0001";

        let v = veces.clone();
        let r1 = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                let n = v.fetch_add(1, SeqCst) as u64 + 1;
                ok(n)
            })
            .await
            .unwrap();
        let v = veces.clone();
        let r2 = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                let n = v.fetch_add(1, SeqCst) as u64 + 1;
                ok(n)
            })
            .await
            .unwrap();

        assert_eq!(veces.load(SeqCst), 1);
        assert_eq!(r1, ok(1));
        assert_eq!(r2, r1);
        assert!(rec.hecha(clave, Some("s1")).await);

        // También recuerda respuestas de error (p. ej. 409) sin volver a ejecutar la orden.
        let clave_err = "clave-error-000001";
        let err_guardada = Guardada { estado: StatusCode::CONFLICT, cuerpo: json!({ "error": "Ya estaba." }) };
        let v = veces.clone();
        let e1 = rec
            .ejecutar(clave_err, Some("s1".into()), move || async move {
                v.fetch_add(1, SeqCst);
                Guardada { estado: StatusCode::CONFLICT, cuerpo: json!({ "error": "Ya estaba." }) }
            })
            .await
            .unwrap();
        let v = veces.clone();
        let e2 = rec
            .ejecutar(clave_err, Some("s1".into()), move || async move {
                v.fetch_add(1, SeqCst);
                ok(99)
            })
            .await
            .unwrap();
        assert_eq!(veces.load(SeqCst), 2);
        assert_eq!(e1, err_guardada);
        assert_eq!(e2, err_guardada);
    }

    #[tokio::test]
    async fn dos_copias_a_la_vez_ejecutan_una_vez() {
        let rec = Recordadas::nuevo(Duration::from_secs(60), 10);
        let veces = Arc::new(AtomicUsize::new(0));
        let clave = "clave-simultanea-01";

        let correr = || {
            let rec = rec.clone();
            let v = veces.clone();
            async move {
                rec.ejecutar(clave, Some("s1".into()), move || async move {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    let n = v.fetch_add(1, SeqCst) as u64 + 1;
                    ok(n)
                })
                .await
                .unwrap()
            }
        };

        let (r1, r2) = tokio::join!(correr(), correr());
        assert_eq!(veces.load(SeqCst), 1);
        assert_eq!(r1, ok(1));
        assert_eq!(r2, r1);
        assert!(rec.hecha(clave, Some("s1")).await);
    }

    #[tokio::test]
    async fn otra_sesion_no_ejecuta_nada() {
        let rec = Recordadas::nuevo(Duration::from_secs(60), 10);
        let veces = Arc::new(AtomicUsize::new(0));
        let clave = "clave-otra-sesion-1";

        let v = veces.clone();
        let r1 = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                v.fetch_add(1, SeqCst);
                ok(1)
            })
            .await
            .unwrap();
        assert_eq!(r1, ok(1));

        let v = veces.clone();
        let err = rec
            .ejecutar(clave, Some("s2".into()), move || async move {
                v.fetch_add(1, SeqCst);
                ok(2)
            })
            .await
            .unwrap_err();
        assert_eq!((err.0, err.1.as_str()), (StatusCode::CONFLICT, CLAVE_USADA));

        let v = veces.clone();
        let err_sin = rec
            .ejecutar(clave, None, move || async move {
                v.fetch_add(1, SeqCst);
                ok(3)
            })
            .await
            .unwrap_err();
        assert_eq!(err_sin.0, StatusCode::CONFLICT);

        assert_eq!(veces.load(SeqCst), 1);
        assert!(!rec.hecha(clave, Some("s2")).await);
        assert!(!rec.hecha(clave, None).await);
    }

    #[tokio::test]
    async fn termina_aunque_se_corte_quien_esperaba() {
        let rec = Recordadas::nuevo(Duration::from_secs(60), 10);
        let veces = Arc::new(AtomicUsize::new(0));
        let clave = "clave-desconectada1";
        let (empezo_tx, empezo_rx) = oneshot::channel();
        let (soltar_tx, soltar_rx) = oneshot::channel();

        let v = veces.clone();
        let ejecucion = rec.ejecutar(clave, Some("s1".into()), move || async move {
            let _ = empezo_tx.send(());
            let _ = soltar_rx.await;
            v.fetch_add(1, SeqCst);
            ok(7)
        });
        tokio::select! {
            _ = ejecucion => panic!("no debió terminar antes de soltar"),
            _ = empezo_rx => {}
        }
        // Si la consulta agota su tiempo mientras sigue en curso, devuelve false; al terminar, true.
        assert!(!rec.hecha_en(clave, Some("s1"), Duration::from_millis(20)).await);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(15)).await;
            let _ = soltar_tx.send(());
        });
        assert!(rec.hecha(clave, Some("s1")).await);

        let v = veces.clone();
        let r = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                v.fetch_add(1, SeqCst);
                ok(99)
            })
            .await
            .unwrap();
        assert_eq!(veces.load(SeqCst), 1);
        assert_eq!(r, ok(7));
    }

    #[tokio::test]
    async fn pasada_la_duracion_se_olvida() {
        let rec = Recordadas::nuevo(Duration::from_millis(40), 10);
        let veces = Arc::new(AtomicUsize::new(0));
        let clave = "clave-que-caduca-01";

        let v = veces.clone();
        let r1 = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                let n = v.fetch_add(1, SeqCst) as u64 + 1;
                ok(n)
            })
            .await
            .unwrap();
        assert_eq!(r1, ok(1));
        assert!(rec.hecha(clave, Some("s1")).await);

        tokio::time::sleep(Duration::from_millis(60)).await;
        assert!(!rec.hecha(clave, Some("s1")).await);

        let v = veces.clone();
        let r2 = rec
            .ejecutar(clave, Some("s1".into()), move || async move {
                let n = v.fetch_add(1, SeqCst) as u64 + 1;
                ok(n)
            })
            .await
            .unwrap();
        assert_eq!(veces.load(SeqCst), 2);
        assert_eq!(r2, ok(2));
    }

    #[tokio::test]
    async fn pasado_el_tope_olvida_las_mas_viejas() {
        let rec = Recordadas::nuevo(Duration::from_secs(60), 2);
        let veces = Arc::new(AtomicUsize::new(0));
        let pedir = |clave: &'static str| {
            let rec = rec.clone();
            let v = veces.clone();
            async move {
                rec.ejecutar(clave, Some("s1".into()), move || async move {
                    let n = v.fetch_add(1, SeqCst) as u64 + 1;
                    ok(n)
                })
                .await
                .unwrap()
            }
        };

        assert_eq!(pedir("clave-tope-00000001").await, ok(1));
        assert_eq!(pedir("clave-tope-00000002").await, ok(2));
        assert_eq!(pedir("clave-tope-00000003").await, ok(3));
        assert!(!rec.hecha("clave-tope-00000001", Some("s1")).await);
        assert!(rec.hecha("clave-tope-00000002", Some("s1")).await);
        assert!(rec.hecha("clave-tope-00000003", Some("s1")).await);
        // La tercera sigue recordada; la primera se volvió a ejecutar.
        assert_eq!(pedir("clave-tope-00000003").await, ok(3));
        assert_eq!(pedir("clave-tope-00000001").await, ok(4));
        assert_eq!(veces.load(SeqCst), 4);
    }
}
