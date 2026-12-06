//! Conversión con DeckCraft (`server/modules/slides/deckcraft.js` y la cola `createExporter` de `powerpoint.js`):
//! una presentación a la vez, con prioridad baja, saltando las ocultas y cerrando el árbol de procesos si se cancela o cierra Manna.

use crate::{
    bloquear, entero_js,
    modulos::imagenes::info_imagen,
    programas,
    tareas::Tarea,
    verdadero, App,
};
use serde_json::Value;
use std::{
    collections::{HashMap, VecDeque},
    ffi::OsString,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

pub const LADO_DIAPOSITIVA: f64 = 2560.0;
pub const LADO_MINIATURA: f64 = 320.0;
const LIMITE_PASO: Duration = Duration::from_secs(10 * 60);
const ESPERA_SONDEO: Duration = Duration::from_millis(50);
const TOPE_STDOUT: usize = 4 * 1024 * 1024;
const TOPE_STDERR: usize = 3000;
const TOPE_CABECERA_IMAGEN: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiapositivaInfo {
    pub indice: usize,
    pub oculta: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InfoDeckCraft {
    pub ancho: f64,
    pub alto: f64,
    pub diapositivas: Vec<DiapositivaInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaginaConvertida {
    pub archivo: PathBuf,
    pub miniatura: Option<PathBuf>,
}

/// Lee la salida JSON de `deckcraft-cli info`: tamaño y diapositivas ocultas.
pub fn leer_info(texto: &str) -> Result<InfoDeckCraft, String> {
    let fallo = || "DeckCraft no pudo leer la presentación.".to_string();
    let val: Value = serde_json::from_str(texto).map_err(|_| fallo())?;
    let tam = val["slideSize"].as_array().filter(|a| a.len() >= 2).ok_or_else(fallo)?;
    let ancho = tam[0].as_f64().filter(|n| n.is_finite() && *n > 0.0).ok_or_else(fallo)?;
    let alto = tam[1].as_f64().filter(|n| n.is_finite() && *n > 0.0).ok_or_else(fallo)?;
    let slides = val["slides"].as_array().ok_or_else(fallo)?;
    let diapositivas = slides
        .iter()
        .enumerate()
        .map(|(i, s)| DiapositivaInfo {
            indice: entero_js(&s["index"]).filter(|&n| n >= 0).map_or(i, |n| n as usize),
            oculta: verdadero(&s["hidden"]),
        })
        .collect();
    Ok(InfoDeckCraft { ancho, alto, diapositivas })
}

/// Píxeles por punto para que el lado mayor mida `lado`.
pub fn escala_para(info: &InfoDeckCraft, lado: f64) -> f64 {
    lado / info.ancho.max(info.alto)
}

/// Número de diapositiva (1, 2…) de un nombre dejado por `render --all` (`slide-01.png`).
pub fn numero_slide_png(nombre: &str) -> Option<usize> {
    if nombre.len() <= 10 {
        return None;
    }
    let inicio = nombre.get(..6)?;
    let fin = nombre.get(nombre.len() - 4..)?;
    if !inicio.eq_ignore_ascii_case("slide-") || !fin.eq_ignore_ascii_case(".png") {
        return None;
    }
    let digitos = &nombre[6..nombre.len() - 4];
    if digitos.is_empty() || !digitos.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digitos.parse::<usize>().ok()
}

/// Las imágenes que dejó `render --all` en `dir`, indexadas por número de diapositiva (1…).
pub fn imagenes_renderizadas(dir: &Path) -> HashMap<usize, PathBuf> {
    let mut por_numero = HashMap::new();
    let Ok(entradas) = fs::read_dir(dir) else {
        return por_numero;
    };
    for entrada in entradas.flatten() {
        let nombre = entrada.file_name();
        let Some(texto) = nombre.to_str() else { continue };
        if let Some(num) = numero_slide_png(texto) {
            por_numero.insert(num, entrada.path());
        }
    }
    por_numero
}

/// Las diapositivas visibles en orden, saltando las ocultas. Falta una imagen: error.
pub fn paginas_visibles(
    info: &InfoDeckCraft,
    completas: &HashMap<usize, PathBuf>,
    miniaturas: &HashMap<usize, PathBuf>,
) -> Result<Vec<PaginaConvertida>, String> {
    info.diapositivas
        .iter()
        .filter(|s| !s.oculta)
        .map(|s| {
            let num = s.indice + 1;
            let archivo = completas
                .get(&num)
                .cloned()
                .ok_or_else(|| "DeckCraft no dibujó todas las diapositivas.".to_string())?;
            Ok(PaginaConvertida { archivo, miniatura: miniaturas.get(&num).cloned() })
        })
        .collect()
}

/// Mensaje que ve quien usa Manna cuando DeckCraft falla.
pub fn explicar_error_deckcraft(err: &str) -> String {
    if err.contains("ocultas") {
        err.to_string()
    } else {
        "DeckCraft no pudo convertir esta presentación. Guárdala como PDF (en PowerPoint, Archivo → Exportar) y sube el PDF.".into()
    }
}

/// Lee el formato y las medidas de un archivo de imagen leyendo solo su cabecera.
pub fn leer_info_imagen(ruta: &Path) -> Option<(&'static str, u32, u32)> {
    let archivo = File::open(ruta).ok()?;
    let mut buf = Vec::new();
    archivo.take(TOPE_CABECERA_IMAGEN).read_to_end(&mut buf).ok()?;
    info_imagen(&buf)
}

/// Quita los avisos de tareas terminadas o fallidas de esa presentación.
pub fn olvidar_tareas(app: &App, id: &str) {
    for vieja in app.tareas.lista() {
        if vieja["owner"] == "slides" && vieja["ref"] == id && vieja["state"] != "running" {
            if let Some(id_tarea) = vieja["id"].as_str() {
                app.tareas.descartar(id_tarea);
            }
        }
    }
}

pub struct ResultadoExportacion {
    pub ok: bool,
    pub paginas: Vec<PaginaConvertida>,
    pub cancelada: bool,
    pub error: Option<String>,
}

pub type AlTerminar = Box<dyn FnOnce(ResultadoExportacion) + Send>;

pub struct TareaExportar {
    pub id: String,
    pub nombre: String,
    pub entrada: PathBuf,
    pub dir: PathBuf,
    pub al_terminar: AlTerminar,
}

struct EntradaCola {
    tarea: TareaExportar,
    job: Arc<Tarea>,
}

struct EnCurso {
    id: String,
    pid: Option<u32>,
    cancelada: bool,
}

#[derive(Default)]
struct EstadoCola {
    cola: VecDeque<EntradaCola>,
    en_curso: Option<EnCurso>,
    cerrado: bool,
}

#[derive(Clone)]
pub struct Exportador(Arc<Interior>);

struct Interior {
    estado: Mutex<EstadoCola>,
    aviso: Notify,
}

impl Exportador {
    pub fn nuevo(app: &App) -> Exportador {
        let exp = Exportador(Arc::new(Interior {
            estado: Mutex::default(),
            aviso: Notify::new(),
        }));
        tokio::spawn(bucle_cola(app.clone(), exp.clone()));
        exp
    }

    pub fn encolar(&self, app: &App, tarea: TareaExportar) {
        let job = Arc::new(app.tareas.iniciar(
            &format!("Convirtiendo «{}»", tarea.nombre),
            "En cola",
            Some("slides"),
            Some(&tarea.id),
            false,
        ));
        bloquear(&self.0.estado).cola.push_back(EntradaCola { tarea, job });
        self.0.aviso.notify_one();
    }

    /// Cancela una presentación en cola o en curso cerrando DeckCraft y sus hijos.
    pub fn cancelar(&self, id: &str) {
        let (quitadas, pid_matar) = {
            let mut e = bloquear(&self.0.estado);
            let mut quitadas = Vec::new();
            let mut restantes = VecDeque::with_capacity(e.cola.len());
            while let Some(entrada) = e.cola.pop_front() {
                if entrada.tarea.id == id {
                    quitadas.push(entrada);
                } else {
                    restantes.push_back(entrada);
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
        for entrada in quitadas {
            entrada.job.terminar(Some("Cancelado"));
            (entrada.tarea.al_terminar)(ResultadoExportacion {
                ok: false,
                paginas: Vec::new(),
                cancelada: true,
                error: None,
            });
        }
        if let Some(pid) = pid_matar {
            programas::cerrar_arbol_pid(pid);
        }
    }

    /// Al apagar Manna: vacía la cola y mata el DeckCraft en curso con sus hijos.
    pub fn cerrar(&self) {
        let (pendientes, pid_matar) = {
            let mut e = bloquear(&self.0.estado);
            e.cerrado = true;
            let pendientes: Vec<EntradaCola> = e.cola.drain(..).collect();
            let pid = if let Some(cur) = e.en_curso.as_mut() {
                cur.cancelada = true;
                cur.pid
            } else {
                None
            };
            (pendientes, pid)
        };
        for entrada in pendientes {
            entrada.job.terminar(Some("Cancelado"));
        }
        if let Some(pid) = pid_matar {
            programas::cerrar_arbol_pid(pid);
        }
        self.0.aviso.notify_one();
    }

    fn limpiar_pid(&self) {
        let mut e = bloquear(&self.0.estado);
        if let Some(cur) = e.en_curso.as_mut() {
            cur.pid = None;
        }
    }

    fn esta_abortada(&self) -> bool {
        let e = bloquear(&self.0.estado);
        e.cerrado || e.en_curso.as_ref().is_some_and(|c| c.cancelada)
    }
}

async fn bucle_cola(app: App, exp: Exportador) {
    loop {
        let siguiente = {
            let mut e = bloquear(&exp.0.estado);
            if e.cerrado {
                return;
            }
            e.cola.pop_front().inspect(|entrada| {
                e.en_curso = Some(EnCurso {
                    id: entrada.tarea.id.clone(),
                    pid: None,
                    cancelada: false,
                });
            })
        };
        let Some(entrada) = siguiente else {
            exp.0.aviso.notified().await;
            continue;
        };

        entrada.job.avanzar(None, Some("Convirtiendo con DeckCraft"), None);
        let resultado = if exp.esta_abortada() {
            SalidaConversion::Cancelada
        } else {
            let app_ejec = app.clone();
            let exp_ejec = exp.clone();
            let job_ejec = entrada.job.clone();
            let entrada_ruta = entrada.tarea.entrada.clone();
            let dir_salida = entrada.tarea.dir.clone();
            tokio::task::spawn_blocking(move || {
                convertir_con_deckcraft(&app_ejec, &exp_ejec, &job_ejec, &entrada_ruta, &dir_salida)
            })
            .await
            .unwrap_or_else(|e| SalidaConversion::Fallo(e.to_string()))
        };

        let (cancelada, cerrado) = {
            let mut e = bloquear(&exp.0.estado);
            let c = e.en_curso.take().is_some_and(|cur| cur.cancelada);
            (c, e.cerrado)
        };

        let (ok, paginas, err_raw) = match resultado {
            SalidaConversion::Lista(paginas) if !cancelada && !cerrado => {
                let validas: Vec<PaginaConvertida> = paginas
                    .into_iter()
                    .filter(|p| leer_info_imagen(&p.archivo).is_some())
                    .collect();
                if validas.is_empty() {
                    (false, Vec::new(), "DeckCraft no dejó imágenes válidas.".to_string())
                } else {
                    (true, validas, String::new())
                }
            }
            SalidaConversion::Lista(_) | SalidaConversion::Cancelada => (false, Vec::new(), String::new()),
            SalidaConversion::Fallo(err) => (false, Vec::new(), err),
        };

        let explicado = if ok {
            entrada.job.terminar(Some("Listo"));
            None
        } else if cancelada || cerrado {
            entrada.job.terminar(Some("Cancelado"));
            None
        } else {
            let msg = explicar_error_deckcraft(&err_raw);
            eprintln!("DeckCraft no pudo convertir «{}»: {}", entrada.tarea.nombre, err_raw.trim());
            entrada.job.fallar(&msg);
            Some(msg)
        };

        let al_terminar = entrada.tarea.al_terminar;
        let salida = ResultadoExportacion {
            ok,
            paginas,
            cancelada: cancelada || cerrado,
            error: explicado,
        };
        let _ = tokio::task::spawn_blocking(move || al_terminar(salida)).await;
    }
}

enum SalidaConversion {
    Lista(Vec<PaginaConvertida>),
    Cancelada,
    Fallo(String),
}

enum SalidaPaso {
    Exito(String),
    Cancelado,
    Fallo(String),
}

/// Lo que se hace con cada línea que escribe DeckCraft (su avance).
type AlLinea = Option<Arc<dyn Fn(&str) + Send + Sync>>;

fn ejecutar_paso(
    app: &App,
    exp: &Exportador,
    args: &[OsString],
    al_linea: AlLinea,
) -> SalidaPaso {
    if exp.esta_abortada() {
        return SalidaPaso::Cancelado;
    }
    let mut hijo = match app.programas.lanzar_baja_prioridad("deckcraft", Some("deckcraft-cli"), args) {
        Ok(h) => h,
        Err(err) => return SalidaPaso::Fallo(err.1),
    };
    let pid = hijo.id();

    let abortado = {
        let mut e = bloquear(&exp.0.estado);
        let cerrado = e.cerrado;
        match e.en_curso.as_mut() {
            Some(cur) if !cerrado && !cur.cancelada => {
                cur.pid = Some(pid);
                false
            }
            _ => true,
        }
    };
    if abortado {
        programas::cerrar_arbol(&mut hijo);
        return SalidaPaso::Cancelado;
    }

    let stdout = hijo.stdout.take();
    let stderr = hijo.stderr.take();

    // Se leen ambas salidas en hilos aparte para evitar bloqueos cuando se llena el búfer de la tubería.
    let hilo_out = std::thread::spawn(move || leer_stdout(stdout, al_linea));
    let hilo_err = std::thread::spawn(move || leer_stderr(stderr));

    let limite = Instant::now() + LIMITE_PASO;
    let estado = loop {
        if exp.esta_abortada() {
            exp.limpiar_pid();
            programas::cerrar_arbol(&mut hijo);
            let _ = hilo_out.join();
            let _ = hilo_err.join();
            return SalidaPaso::Cancelado;
        }
        match hijo.try_wait() {
            Ok(Some(st)) => {
                exp.limpiar_pid();
                break st;
            }
            Ok(None) => {
                if Instant::now() >= limite {
                    exp.limpiar_pid();
                    programas::cerrar_arbol(&mut hijo);
                    let _ = hilo_out.join();
                    let _ = hilo_err.join();
                    return SalidaPaso::Fallo("DeckCraft tardó demasiado.".into());
                }
                std::thread::sleep(ESPERA_SONDEO);
            }
            Err(err) => {
                exp.limpiar_pid();
                programas::cerrar_arbol(&mut hijo);
                let _ = hilo_out.join();
                let _ = hilo_err.join();
                return SalidaPaso::Fallo(err.to_string());
            }
        }
    };

    let salida = hilo_out.join().unwrap_or_default();
    let error = hilo_err.join().unwrap_or_default();
    if exp.esta_abortada() {
        return SalidaPaso::Cancelado;
    }
    if estado.success() {
        SalidaPaso::Exito(salida)
    } else if !error.trim().is_empty() {
        SalidaPaso::Fallo(error)
    } else {
        SalidaPaso::Fallo(salida)
    }
}

fn leer_stdout<R: Read>(
    tuberia: Option<R>,
    al_linea: AlLinea,
) -> String {
    let Some(mut tuberia) = tuberia else {
        return String::new();
    };
    let mut acumulado = Vec::new();
    let mut pendiente = String::new();
    let mut buf = [0u8; 4096];
    while let Ok(n) = tuberia.read(&mut buf) {
        if n == 0 {
            break;
        }
        if acumulado.len() < TOPE_STDOUT {
            let espacio = TOPE_STDOUT - acumulado.len();
            acumulado.extend_from_slice(&buf[..n.min(espacio)]);
        }
        if let Some(cb) = &al_linea {
            pendiente.push_str(&String::from_utf8_lossy(&buf[..n]));
            while let Some(pos) = pendiente.find('\n') {
                let linea = pendiente[..pos].to_string();
                pendiente.drain(..=pos);
                cb(&linea);
            }
        }
    }
    if let (Some(cb), false) = (&al_linea, pendiente.is_empty()) {
        cb(&pendiente);
    }
    String::from_utf8_lossy(&acumulado).into_owned()
}

fn leer_stderr<R: Read>(tuberia: Option<R>) -> String {
    let Some(mut tuberia) = tuberia else {
        return String::new();
    };
    let mut ultimos = Vec::new();
    let mut buf = [0u8; 2048];
    while let Ok(n) = tuberia.read(&mut buf) {
        if n == 0 {
            break;
        }
        ultimos.extend_from_slice(&buf[..n]);
        if ultimos.len() > TOPE_STDERR {
            let sobra = ultimos.len() - TOPE_STDERR;
            ultimos.drain(..sobra);
        }
    }
    String::from_utf8_lossy(&ultimos).into_owned()
}

fn convertir_con_deckcraft(
    app: &App,
    exp: &Exportador,
    job: &Arc<Tarea>,
    entrada: &Path,
    dir: &Path,
) -> SalidaConversion {
    if let Err(err) = fs::create_dir_all(dir) {
        return SalidaConversion::Fallo(err.to_string());
    }
    let args_info = [OsString::from("info"), entrada.as_os_str().to_os_string()];
    let salida_info = match ejecutar_paso(app, exp, &args_info, None) {
        SalidaPaso::Exito(out) => out,
        SalidaPaso::Cancelado => return SalidaConversion::Cancelada,
        SalidaPaso::Fallo(err) => return SalidaConversion::Fallo(err),
    };
    let info = match leer_info(&salida_info) {
        Ok(i) => i,
        Err(err) => return SalidaConversion::Fallo(err),
    };
    let total = info.diapositivas.len() * 2;
    let hechas = Arc::new(AtomicUsize::new(0));
    let job_avance = job.clone();
    let al_linea: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |linea| {
        if !linea.trim().is_empty() && total > 0 {
            let n = hechas.fetch_add(1, SeqCst) + 1;
            let avance = (n.min(total - 1) as f64 / total as f64).min(0.99);
            job_avance.avanzar(Some(avance), None, None);
        }
    });

    let completas = dir.join("diapositivas");
    let miniaturas = dir.join("miniaturas");
    for (salida, lado) in [(&completas, LADO_DIAPOSITIVA), (&miniaturas, LADO_MINIATURA)] {
        if let Err(err) = fs::create_dir_all(salida) {
            return SalidaConversion::Fallo(err.to_string());
        }
        let escala = format!("{:.4}", escala_para(&info, lado));
        let args = [
            OsString::from("render"),
            entrada.as_os_str().to_os_string(),
            OsString::from("--all"),
            OsString::from("--scale"),
            OsString::from(escala),
            salida.as_os_str().to_os_string(),
        ];
        match ejecutar_paso(app, exp, &args, Some(al_linea.clone())) {
            SalidaPaso::Exito(_) => {}
            SalidaPaso::Cancelado => return SalidaConversion::Cancelada,
            SalidaPaso::Fallo(err) => return SalidaConversion::Fallo(err),
        }
    }

    match paginas_visibles(
        &info,
        &imagenes_renderizadas(&completas),
        &imagenes_renderizadas(&miniaturas),
    ) {
        Ok(paginas) if paginas.is_empty() => {
            SalidaConversion::Fallo("La presentación no tiene diapositivas que se vean (todas están ocultas).".into())
        }
        Ok(paginas) => SalidaConversion::Lista(paginas),
        Err(err) => SalidaConversion::Fallo(err),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_info_de_deckcraft_y_calcula_escala() {
        let info = leer_info(
            r#"{"slideSize":[960,540],"slides":[{"index":0,"hidden":false},{"index":1,"hidden":true},{"index":2}]}"#,
        )
        .unwrap();
        assert_eq!(info.ancho, 960.0);
        assert_eq!(info.alto, 540.0);
        assert_eq!(
            info.diapositivas,
            vec![
                DiapositivaInfo { indice: 0, oculta: false },
                DiapositivaInfo { indice: 1, oculta: true },
                DiapositivaInfo { indice: 2, oculta: false },
            ]
        );
        assert_eq!(format!("{:.4}", escala_para(&info, LADO_DIAPOSITIVA)), "2.6667");
        let cuatro_tercios = InfoDeckCraft { ancho: 720.0, alto: 540.0, diapositivas: Vec::new() };
        assert_eq!(format!("{:.4}", escala_para(&cuatro_tercios, LADO_MINIATURA)), "0.4444");

        assert!(leer_info("no es JSON").is_err());
        assert!(leer_info(r#"{"slides":[]}"#).is_err());
        assert!(leer_info(r#"{"slideSize":[0,540],"slides":[]}"#).is_err());
    }

    #[test]
    fn filtra_imagenes_de_render_all_y_salta_ocultas() {
        assert_eq!(numero_slide_png("slide-01.png"), Some(1));
        assert_eq!(numero_slide_png("SLIDE-12.PNG"), Some(12));
        assert_eq!(numero_slide_png("slide-003.png"), Some(3));
        assert_eq!(numero_slide_png("slide-.png"), None);
        assert_eq!(numero_slide_png("slide-1.jpg"), None);
        assert_eq!(numero_slide_png("notas.txt"), None);

        let info = InfoDeckCraft {
            ancho: 960.0,
            alto: 540.0,
            diapositivas: vec![
                DiapositivaInfo { indice: 0, oculta: false },
                DiapositivaInfo { indice: 1, oculta: true },
                DiapositivaInfo { indice: 2, oculta: false },
            ],
        };
        let completas = HashMap::from([
            (1, PathBuf::from("a1.png")),
            (2, PathBuf::from("a2.png")),
            (3, PathBuf::from("a3.png")),
        ]);
        let miniaturas = HashMap::from([
            (1, PathBuf::from("m1.png")),
            (3, PathBuf::from("m3.png")),
        ]);
        assert_eq!(
            paginas_visibles(&info, &completas, &miniaturas).unwrap(),
            vec![
                PaginaConvertida { archivo: PathBuf::from("a1.png"), miniatura: Some(PathBuf::from("m1.png")) },
                PaginaConvertida { archivo: PathBuf::from("a3.png"), miniatura: Some(PathBuf::from("m3.png")) },
            ]
        );
        let incompletas = HashMap::from([(1, PathBuf::from("a1.png"))]);
        assert!(paginas_visibles(&info, &incompletas, &miniaturas).is_err());

        let todas_ocultas = InfoDeckCraft {
            ancho: 960.0,
            alto: 540.0,
            diapositivas: vec![DiapositivaInfo { indice: 0, oculta: true }],
        };
        assert!(paginas_visibles(&todas_ocultas, &completas, &miniaturas).unwrap().is_empty());
        assert!(explicar_error_deckcraft("todas están ocultas").contains("ocultas"));
        assert!(explicar_error_deckcraft("fallo interno").contains("Guárdala como PDF"));
    }
}
