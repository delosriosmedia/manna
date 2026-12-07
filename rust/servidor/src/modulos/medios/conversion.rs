//! Cola de conversiones con ffmpeg (`server/modules/media/convert.js`): una a la vez, prioridad baja,
//! cediendo el paso a lo que suena (SIGSTOP/SIGCONT en Mac y Linux; cortar y repetir en Windows).

use super::clips::{
    args_ffmpeg, codificadores_para, intentos_para, leer_progreso, leer_sondeo, InfoSondeo,
    ModoPista, OpcionesFfmpeg, Plan,
};
use crate::{bloquear, programas, tareas::Tarea, App};
use serde_json::Value;
use std::{
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Notify;

const ESPERANDO: &str = "En pausa mientras se reproduce";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoPausa {
    Congelar,
    Reiniciar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionCeder {
    Ninguna,
    Congelar,
    CortarYReintentar,
}

/// En Windows no se puede congelar un proceso con señales: se corta y se repite después.
pub fn modo_pausa_para(es_windows: bool) -> ModoPausa {
    if es_windows { ModoPausa::Reiniciar } else { ModoPausa::Congelar }
}

/// Qué hacer con la conversión en curso cuando empieza a sonar algo al aire.
pub fn accion_al_ceder(modo: ModoPausa, hay_proceso: bool, ya_congelado: bool) -> AccionCeder {
    if !hay_proceso || ya_congelado {
        return AccionCeder::Ninguna;
    }
    match modo {
        ModoPausa::Congelar => AccionCeder::Congelar,
        ModoPausa::Reiniciar => AccionCeder::CortarYReintentar,
    }
}

/// Si algo está sonando al aire ahora mismo (mismo criterio que `playingNow` de Manna web).
pub fn esta_sonando(proyeccion: &Value, vivo: &Value) -> bool {
    proyeccion["mode"] == "live" && vivo["state"]["clock"]["playing"] == true
}

pub fn etiqueta_trabajo(plan: Plan, forma: &str) -> &'static str {
    if plan.video == Some(ModoPista::Codificar) || forma == "audio" {
        "Convirtiendo"
    } else {
        "Cambiando el formato"
    }
}

/// Identificadores con prioridad en la cola: primero lo que está al aire y luego el orden en uso.
pub fn ids_prioritarios_de(proyeccion: &Value, orden: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    let mut agregar = |fuente: &Value| {
        if let Some(id) = fuente["data"]["id"].as_str().filter(|s| !s.is_empty()) {
            if !ids.iter().any(|x: &String| x == id) {
                ids.push(id.to_string());
            }
        }
    };
    if !proyeccion["item"].is_null() {
        agregar(&proyeccion["item"]["source"]);
    }
    for item in orden["items"].as_array().into_iter().flatten() {
        agregar(item);
    }
    ids
}

#[derive(Clone, Copy, Debug)]
pub struct CandidatoCola<'a> {
    pub id: &'a str,
    pub es_previa: bool,
    pub reintento: bool,
}

/// Elige el siguiente índice de la cola: conversiones antes que vistas previas y lo del orden en uso primero.
pub fn elegir_siguiente(cola: &[CandidatoCola<'_>], prioritarios: &[String]) -> Option<usize> {
    cola.iter()
        .enumerate()
        .min_by_key(|&(indice, c)| {
            let pos = prioritarios
                .iter()
                .position(|id| id == c.id)
                .unwrap_or(usize::MAX);
            (c.es_previa, pos, !c.reintento, indice)
        })
        .map(|(indice, _)| indice)
}

pub struct ResultadoConversion {
    pub ok: bool,
    pub cancelada: bool,
    pub interrumpida: bool,
}

pub struct TareaConversion {
    pub id: String,
    pub nombre: String,
    pub entrada: PathBuf,
    pub salida: PathBuf,
    pub forma: &'static str,
    pub plan: Plan,
    pub duracion: Option<f64>,
    pub ancho: u32,
    pub callada: bool,
    pub al_terminar: Box<dyn FnOnce(ResultadoConversion) + Send>,
}

struct EntradaCola {
    tarea: TareaConversion,
    job: Arc<Tarea>,
    reintento: bool,
}

struct EnCurso {
    id: String,
    pid: Option<u32>,
    cancelada: bool,
    interrumpida: bool,
    congelado: bool,
    etiqueta: &'static str,
    job: Arc<Tarea>,
}

#[derive(Default)]
struct EstadoCola {
    cola: Vec<EntradaCola>,
    en_curso: Option<EnCurso>,
    pausado: bool,
    cerrado: bool,
}

#[derive(Clone)]
pub struct Convertidor(Arc<Interior>);

struct Interior {
    estado: Mutex<EstadoCola>,
    codificadores: Mutex<Option<Vec<&'static str>>>,
    aviso: Notify,
    espera_ms: u64,
    modo_pausa: ModoPausa,
}

enum AccionProceso {
    Congelar(u32, Arc<Tarea>),
    Cortar(u32, Arc<Tarea>),
    Seguir(Option<u32>, Arc<Tarea>, &'static str),
    SoloDetalle(Arc<Tarea>, &'static str),
}

#[cfg(unix)]
fn congelar_si_unix(pid: u32) -> bool {
    programas::congelar_grupo(pid)
}

#[cfg(not(unix))]
fn congelar_si_unix(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn seguir_si_unix(pid: u32) {
    let _ = programas::seguir_grupo(pid);
}

#[cfg(not(unix))]
fn seguir_si_unix(_pid: u32) {}

fn plataforma_ffmpeg() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

impl Convertidor {
    pub fn nuevo(app: &App) -> Convertidor {
        let espera_ms = std::env::var("MANNA_CONVERSION_LENTA")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let conv = Convertidor(Arc::new(Interior {
            estado: Mutex::default(),
            codificadores: Mutex::default(),
            aviso: Notify::new(),
            espera_ms,
            modo_pausa: modo_pausa_para(cfg!(windows)),
        }));
        tokio::spawn(bucle_cola(app.clone(), conv.clone()));
        conv
    }

    /// `None` si falta ffmpeg; `Some(None)` si el archivo no tiene video ni sonido; `Some(Some(info))` si es válido.
    pub async fn sondear(&self, app: &App, ruta: &Path) -> Option<Option<InfoSondeo>> {
        if !app.programas.tiene("ffmpeg") {
            return None;
        }
        let app = app.clone();
        let ruta = ruta.to_path_buf();
        let info = tokio::task::spawn_blocking(move || {
            let args: [OsString; 7] = [
                "-v".into(),
                "error".into(),
                "-print_format".into(),
                "json".into(),
                "-show_format".into(),
                "-show_streams".into(),
                ruta.into_os_string(),
            ];
            let hijo = app.programas.lanzar("ffmpeg", Some("ffprobe"), &args).ok()?;
            let salida = hijo.wait_with_output().ok()?;
            if !salida.status.success() {
                return None;
            }
            let texto = String::from_utf8_lossy(&salida.stdout);
            leer_sondeo(&texto)
        })
        .await
        .ok()
        .flatten();
        Some(info)
    }

    /// Extrae una imagen del video en el segundo `en_seg` como JPG pequeño.
    pub async fn miniatura(&self, app: &App, entrada: &Path, salida: &Path, en_seg: f64) -> bool {
        if !app.programas.tiene("ffmpeg") {
            return false;
        }
        let app = app.clone();
        let entrada = entrada.to_path_buf();
        let salida = salida.to_path_buf();
        tokio::task::spawn_blocking(move || {
            let seg = en_seg.max(0.0).to_string();
            let args: [OsString; 16] = [
                "-hide_banner".into(),
                "-nostdin".into(),
                "-y".into(),
                "-loglevel".into(),
                "error".into(),
                "-ss".into(),
                seg.into(),
                "-i".into(),
                entrada.into_os_string(),
                "-frames:v".into(),
                "1".into(),
                "-vf".into(),
                "scale=480:-2".into(),
                "-q:v".into(),
                "4".into(),
                salida.as_os_str().to_os_string(),
            ];
            let Ok(mut hijo) = app.programas.lanzar("ffmpeg", None, &args) else {
                return false;
            };
            let ok = hijo.wait().is_ok_and(|s| s.success());
            ok && salida.is_file()
        })
        .await
        .unwrap_or(false)
    }

    pub fn encolar(&self, app: &App, tarea: TareaConversion) {
        let pausado = bloquear(&self.0.estado).pausado;
        let detalle = if pausado { ESPERANDO } else { "En cola" };
        let job = Arc::new(app.tareas.iniciar(
            &format!("Preparando «{}»", tarea.nombre),
            detalle,
            Some("media"),
            Some(&tarea.id),
            tarea.callada,
        ));
        bloquear(&self.0.estado).cola.push(EntradaCola { tarea, job, reintento: false });
        self.0.aviso.notify_one();
    }

    /// Cancela un elemento en cola o en curso sin dejar procesos vivos.
    pub fn cancelar(&self, id: &str) {
        let (quitadas, pid_matar) = {
            let mut e = bloquear(&self.0.estado);
            let mut quitadas = Vec::new();
            let mut restantes = Vec::with_capacity(e.cola.len());
            for entrada in e.cola.drain(..) {
                if entrada.tarea.id == id {
                    quitadas.push(entrada.job);
                } else {
                    restantes.push(entrada);
                }
            }
            e.cola = restantes;
            let pid = if let Some(cur) = e.en_curso.as_mut().filter(|c| c.id == id) {
                cur.cancelada = true;
                cur.pid
            } else {
                None
            };
            (quitadas, pid)
        };
        for job in quitadas {
            job.terminar(Some("Cancelado"));
        }
        if let Some(pid) = pid_matar {
            programas::cerrar_arbol_pid(pid);
        }
    }

    pub fn ocupado(&self, id: &str) -> bool {
        let e = bloquear(&self.0.estado);
        e.en_curso.as_ref().is_some_and(|c| c.id == id) || e.cola.iter().any(|x| x.tarea.id == id)
    }

    /// Cede el paso mientras algo se reproduce en pantalla y reanuda al pausarse o terminar.
    pub fn ceder(&self, pausar: bool) {
        let (en_cola, accion) = {
            let mut e = bloquear(&self.0.estado);
            if e.pausado == pausar {
                return;
            }
            e.pausado = pausar;
            let detalle_cola = if pausar { ESPERANDO } else { "En cola" };
            let en_cola: Vec<(Arc<Tarea>, &'static str)> =
                e.cola.iter().map(|x| (x.job.clone(), detalle_cola)).collect();
            let accion = if pausar {
                if let Some(cur) = e.en_curso.as_mut() {
                    match accion_al_ceder(self.0.modo_pausa, cur.pid.is_some(), cur.congelado) {
                        AccionCeder::Congelar => {
                            cur.congelado = true;
                            cur.pid.map(|pid| AccionProceso::Congelar(pid, cur.job.clone()))
                        }
                        AccionCeder::CortarYReintentar => {
                            cur.interrumpida = true;
                            cur.pid.map(|pid| AccionProceso::Cortar(pid, cur.job.clone()))
                        }
                        AccionCeder::Ninguna => {
                            if cur.pid.is_none() {
                                Some(AccionProceso::SoloDetalle(cur.job.clone(), ESPERANDO))
                            } else {
                                None
                            }
                        }
                    }
                } else {
                    None
                }
            } else if let Some(cur) = e.en_curso.as_mut().filter(|c| c.congelado) {
                cur.congelado = false;
                Some(AccionProceso::Seguir(cur.pid, cur.job.clone(), cur.etiqueta))
            } else {
                None
            };
            (en_cola, accion)
        };
        for (job, detalle) in en_cola {
            job.avanzar(None, Some(detalle), None);
        }
        match accion {
            Some(AccionProceso::Congelar(pid, job)) => {
                if !congelar_si_unix(pid) {
                    if let Some(cur) = bloquear(&self.0.estado).en_curso.as_mut().filter(|c| c.pid == Some(pid)) {
                        cur.congelado = false;
                    }
                }
                job.avanzar(None, Some(ESPERANDO), None);
            }
            Some(AccionProceso::Cortar(pid, job)) => {
                programas::cerrar_arbol_pid(pid);
                job.avanzar(None, Some(ESPERANDO), None);
            }
            Some(AccionProceso::Seguir(pid, job, etiqueta)) => {
                if let Some(pid) = pid {
                    seguir_si_unix(pid);
                }
                job.avanzar(None, Some(etiqueta), None);
            }
            Some(AccionProceso::SoloDetalle(job, detalle)) => {
                job.avanzar(None, Some(detalle), None);
            }
            None => {}
        }
        if !pausar {
            self.0.aviso.notify_one();
        }
    }

    pub fn cerrar(&self) {
        let pid = {
            let mut e = bloquear(&self.0.estado);
            e.cerrado = true;
            e.en_curso.as_ref().and_then(|c| c.pid)
        };
        if let Some(pid) = pid {
            programas::cerrar_arbol_pid(pid);
        }
        self.0.aviso.notify_one();
    }

    fn codificadores_disponibles(&self, app: &App) -> Vec<&'static str> {
        if let Some(lista) = bloquear(&self.0.codificadores).clone() {
            return lista;
        }
        let salida = app
            .programas
            .lanzar("ffmpeg", None, ["-hide_banner", "-encoders"])
            .ok()
            .and_then(|h| h.wait_with_output().ok())
            .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
            .unwrap_or_default();
        let lista = codificadores_para(plataforma_ffmpeg(), &salida);
        *bloquear(&self.0.codificadores) = Some(lista.clone());
        lista
    }
}

async fn bucle_cola(app: App, conv: Convertidor) {
    loop {
        let prioritarios = ids_prioritarios_de(&app.estado.leer("projection"), &app.estado.leer("order"));
        let paso = {
            let mut e = bloquear(&conv.0.estado);
            if e.cerrado {
                return;
            }
            if e.pausado || e.cola.is_empty() {
                None
            } else {
                let candidatos: Vec<CandidatoCola<'_>> = e
                    .cola
                    .iter()
                    .map(|x| CandidatoCola {
                        id: &x.tarea.id,
                        es_previa: x.tarea.callada,
                        reintento: x.reintento,
                    })
                    .collect();
                elegir_siguiente(&candidatos, &prioritarios).map(|i| {
                    let entrada = e.cola.remove(i);
                    let etiqueta = etiqueta_trabajo(entrada.tarea.plan, entrada.tarea.forma);
                    e.en_curso = Some(EnCurso {
                        id: entrada.tarea.id.clone(),
                        pid: None,
                        cancelada: false,
                        interrumpida: false,
                        congelado: false,
                        etiqueta,
                        job: entrada.job.clone(),
                    });
                    (entrada, etiqueta)
                })
            }
        };
        let Some((mut entrada, etiqueta)) = paso else {
            conv.0.aviso.notified().await;
            continue;
        };

        if conv.0.espera_ms > 0 {
            tokio::time::sleep(Duration::from_millis(conv.0.espera_ms)).await;
        }
        entrada.job.avanzar(None, Some(etiqueta), None);

        let saltar = {
            let e = bloquear(&conv.0.estado);
            let cancelada = e.en_curso.as_ref().is_some_and(|c| c.cancelada);
            if e.cerrado || cancelada {
                Some(ResultadoConversion { ok: false, cancelada: true, interrumpida: false })
            } else if e.pausado {
                Some(ResultadoConversion { ok: false, cancelada: false, interrumpida: true })
            } else {
                None
            }
        };

        let resultado = match saltar {
            Some(r) => r,
            None => {
                let app_ejec = app.clone();
                let conv_ejec = conv.clone();
                let job = entrada.job.clone();
                let trabajo = TrabajoFfmpeg {
                    plan: entrada.tarea.plan,
                    forma: entrada.tarea.forma,
                    entrada: entrada.tarea.entrada.clone(),
                    salida: entrada.tarea.salida.clone(),
                    duracion: entrada.tarea.duracion,
                    ancho: entrada.tarea.ancho,
                };
                tokio::task::spawn_blocking(move || ejecutar_intentos(&app_ejec, &conv_ejec, &job, &trabajo))
                .await
                .unwrap_or(ResultadoConversion { ok: false, cancelada: false, interrumpida: false })
            }
        };

        let cerrado = {
            let mut e = bloquear(&conv.0.estado);
            e.en_curso = None;
            e.cerrado
        };

        if resultado.interrumpida && !resultado.cancelada && !cerrado {
            entrada.job.avanzar(Some(0.0), Some(ESPERANDO), None);
            entrada.reintento = true;
            bloquear(&conv.0.estado).cola.insert(0, entrada);
            continue;
        }
        if resultado.ok {
            entrada.job.terminar(Some("Listo"));
        } else if resultado.cancelada {
            entrada.job.terminar(Some("Cancelado"));
        } else {
            entrada.job.fallar("No se pudo convertir este archivo.");
        }
        (entrada.tarea.al_terminar)(resultado);
    }
}

struct TrabajoFfmpeg {
    plan: Plan,
    forma: &'static str,
    entrada: PathBuf,
    salida: PathBuf,
    duracion: Option<f64>,
    ancho: u32,
}

fn ejecutar_intentos(app: &App, conv: &Convertidor, job: &Arc<Tarea>, trabajo: &TrabajoFfmpeg) -> ResultadoConversion {
    let mut nombre_parcial = trabajo.salida.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    let intentos = if trabajo.plan.video == Some(ModoPista::Codificar) {
        intentos_para(&conv.codificadores_disponibles(app))
    } else {
        vec![("libx264", false)]
    };

    for (codificador, hwaccel) in intentos {
        let detener = {
            let e = bloquear(&conv.0.estado);
            e.cerrado || e.en_curso.as_ref().is_some_and(|c| c.cancelada || c.interrumpida)
        };
        if detener {
            break;
        }
        let args = args_ffmpeg(
            trabajo.plan,
            &OpcionesFfmpeg {
                entrada: trabajo.entrada.as_os_str(),
                salida: parcial.as_os_str(),
                forma: trabajo.forma,
                codificador,
                ancho: trabajo.ancho,
                hwaccel,
            },
        );
        let Ok(mut hijo) = app.programas.lanzar_baja_prioridad("ffmpeg", None, &args) else {
            continue;
        };
        let pid = hijo.id();

        enum Arranque {
            Seguir,
            Cancelar,
            Congelar,
            Interrumpir,
        }
        let arranque = {
            let mut e = bloquear(&conv.0.estado);
            let cerrado = e.cerrado;
            let pausado = e.pausado;
            if let Some(cur) = e.en_curso.as_mut() {
                if cerrado || cur.cancelada {
                    Arranque::Cancelar
                } else if pausado {
                    match accion_al_ceder(conv.0.modo_pausa, true, false) {
                        AccionCeder::Congelar => {
                            cur.pid = Some(pid);
                            cur.congelado = true;
                            Arranque::Congelar
                        }
                        AccionCeder::CortarYReintentar => {
                            cur.interrumpida = true;
                            Arranque::Interrumpir
                        }
                        AccionCeder::Ninguna => {
                            cur.pid = Some(pid);
                            Arranque::Seguir
                        }
                    }
                } else {
                    cur.pid = Some(pid);
                    Arranque::Seguir
                }
            } else {
                Arranque::Cancelar
            }
        };
        match arranque {
            Arranque::Cancelar => {
                programas::cerrar_arbol(&mut hijo);
                break;
            }
            Arranque::Interrumpir => {
                programas::cerrar_arbol(&mut hijo);
                job.avanzar(None, Some(ESPERANDO), None);
                break;
            }
            Arranque::Congelar => {
                if !congelar_si_unix(pid) {
                    if let Some(cur) = bloquear(&conv.0.estado).en_curso.as_mut().filter(|c| c.pid == Some(pid)) {
                        cur.congelado = false;
                    }
                }
                job.avanzar(None, Some(ESPERANDO), None);
            }
            Arranque::Seguir => {}
        }

        let stdout = hijo.stdout.take();
        let stderr = hijo.stderr.take();
        // Se drena stderr en otro hilo para evitar que el tubo se llene y bloquee a ffmpeg.
        let hilo_err = std::thread::spawn(move || {
            if let Some(mut s) = stderr {
                let mut buf = [0u8; 2048];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                }
            }
        });

        if let Some(mut out) = stdout {
            let mut buf = [0u8; 4096];
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let trozo = String::from_utf8_lossy(&buf[..n]);
                if let Some(seg) = leer_progreso(&trozo) {
                    if let Some(dur) = trabajo.duracion.filter(|d| *d > 0.0) {
                        job.avanzar(Some(seg / dur), None, None);
                    }
                }
            }
        }
        let _ = hilo_err.join();

        // Se suelta el PID antes de esperar el cierre para que nunca se envíe una señal a un PID reutilizado.
        {
            let mut e = bloquear(&conv.0.estado);
            if let Some(cur) = e.en_curso.as_mut() {
                cur.pid = None;
                cur.congelado = false;
            }
        }
        let exito = hijo.wait().is_ok_and(|s| s.success());
        let (cancelada, interrumpida, cerrado) = {
            let e = bloquear(&conv.0.estado);
            let (c, i) = e.en_curso.as_ref().map_or((false, false), |cur| (cur.cancelada, cur.interrumpida));
            (c, i, e.cerrado)
        };
        if exito && !cancelada && !interrumpida && !cerrado && renombrar_con_reintentos(&parcial, &trabajo.salida) {
            return ResultadoConversion { ok: true, cancelada: false, interrumpida: false };
        }
    }

    let _ = fs::remove_file(&parcial);
    let (cancelada, interrumpida, cerrado) = {
        let e = bloquear(&conv.0.estado);
        let (c, i) = e.en_curso.as_ref().map_or((false, false), |cur| (cur.cancelada, cur.interrumpida));
        (c, i, e.cerrado)
    };
    ResultadoConversion { ok: false, cancelada: cancelada || cerrado, interrumpida }
}

/// En Windows el antivirus suele retener un instante el archivo recién terminado por ffmpeg.
pub(crate) fn renombrar_con_reintentos(parcial: &Path, destino: &Path) -> bool {
    for restantes in (0..=4).rev() {
        if fs::rename(parcial, destino).is_ok() {
            return true;
        }
        if restantes > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json as valor;

    #[test]
    fn orden_de_la_cola_prioriza_orden_en_uso_y_cede_vistas_previas() {
        let proy = valor!({ "item": { "source": { "kind": "video", "data": { "id": "en-aire" } } } });
        let orden = valor!({
            "items": [
                { "kind": "section", "title": "Alabanza" },
                { "kind": "video", "data": { "id": "primero" } },
                { "kind": "audio", "data": { "id": "segundo" } }
            ]
        });
        let prioritarios = ids_prioritarios_de(&proy, &orden);
        assert_eq!(prioritarios, vec!["en-aire", "primero", "segundo"]);

        let cola = vec![
            CandidatoCola { id: "suelto-1", es_previa: false, reintento: false },
            CandidatoCola { id: "previa-en-aire", es_previa: true, reintento: false },
            CandidatoCola { id: "segundo", es_previa: false, reintento: false },
            CandidatoCola { id: "primero", es_previa: false, reintento: false },
        ];
        // Lo del orden en uso sale antes que lo suelto, respetando su orden.
        assert_eq!(elegir_siguiente(&cola, &prioritarios), Some(3));

        // Un clip que se convierte siempre va antes que una vista previa, aunque la previa esté antes en la cola.
        let solo_suelto_y_previa = vec![
            CandidatoCola { id: "previa-1", es_previa: true, reintento: false },
            CandidatoCola { id: "suelto-1", es_previa: false, reintento: false },
        ];
        assert_eq!(elegir_siguiente(&solo_suelto_y_previa, &[]), Some(1));

        // En Windows, una conversión interrumpida vuelve primero entre sus pares.
        let con_reintento = vec![
            CandidatoCola { id: "a", es_previa: false, reintento: false },
            CandidatoCola { id: "b", es_previa: false, reintento: true },
        ];
        assert_eq!(elegir_siguiente(&con_reintento, &[]), Some(1));
    }

    #[test]
    fn regla_de_cuando_se_congela_o_se_corta() {
        assert_eq!(modo_pausa_para(false), ModoPausa::Congelar);
        assert_eq!(modo_pausa_para(true), ModoPausa::Reiniciar);

        assert_eq!(accion_al_ceder(ModoPausa::Congelar, true, false), AccionCeder::Congelar);
        assert_eq!(accion_al_ceder(ModoPausa::Congelar, true, true), AccionCeder::Ninguna);
        assert_eq!(accion_al_ceder(ModoPausa::Congelar, false, false), AccionCeder::Ninguna);
        assert_eq!(accion_al_ceder(ModoPausa::Reiniciar, true, false), AccionCeder::CortarYReintentar);
        assert_eq!(accion_al_ceder(ModoPausa::Reiniciar, false, false), AccionCeder::Ninguna);

        assert!(esta_sonando(&valor!({ "mode": "live" }), &valor!({ "state": { "clock": { "playing": true } } })));
        assert!(!esta_sonando(&valor!({ "mode": "clear" }), &valor!({ "state": { "clock": { "playing": true } } })));
        assert!(!esta_sonando(&valor!({ "mode": "live" }), &valor!({ "state": { "clock": { "playing": false } } })));
    }
}
