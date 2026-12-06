//! Módulo Himnario (`server/modules/hymns/`): los videos de la iglesia (`Contenido/Himnario/videos`),
//! sus letras (`letras`), las diapositivas de «Letras sin música» (`diapositivas`), favoritos, pista
//! instrumental con ffmpeg y los tipos proyectables `song` y `lyrics`.

pub mod catalogo;
pub mod letras;

use crate::{
    ahora_ms,
    almacen::Almacen,
    bloquear,
    http::{json, Ctx, HttpError},
    modulos::{
        imagenes::info_imagen,
        proyeccion::{self, Fuente},
        tipos::{aplicar_vista, vista_inicial, Paso, Reloj, Tipo},
    },
    tiempo_real::parametro,
    verdadero, App,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method, Uri},
    response::Response,
    routing::get,
    Router,
};
use catalogo::{
    construir_catalogo, nombre_pista, rangos, ArchivoVideo, BuscadorHimnos, Catalogo, Himno,
    Informe, PISTAS, VIDEO_EXTENSIONES,
};
use letras::{leer_letras, LetrasLeidas};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::{json as valor, Value};
use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path as Ruta, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{broadcast, Mutex as AsyncMutex};

const LETRAS_EXTENSIONES: [&str; 3] = [".md", ".txt", ".markdown"];
const MAX_DURACION: f64 = 6.0 * 3600.0;
const PAUSA_SONDEO_MS: u64 = 2000;
const NO_ESTA: &str = "Ese himno no está en la carpeta del himnario.";
const SIN_FFMPEG_PISTA: &str = "Para la pista instrumental hace falta ffmpeg en el equipo principal.";
const SIN_FFMPEG_CONSEJO: &str = "Para la pista instrumental hace falta ffmpeg en el equipo principal. Proyecta el himno cantado, o instala ffmpeg desde Ajustes.";

// Igual que `encodeURIComponent` de JavaScript.
const COMPONENTE_URL: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

fn codificar(texto: &str) -> String {
    utf8_percent_encode(texto, COMPONENTE_URL).to_string()
}

#[derive(Clone, Debug)]
struct Diapositivas {
    carpeta: String,
    archivos: Vec<String>,
}

struct EstadoHimnario {
    catalogo: Catalogo,
    por_numero: HashMap<u32, usize>,
    buscador: BuscadorHimnos,
    diapositivas: HashMap<u32, Diapositivas>,
}

impl Default for EstadoHimnario {
    fn default() -> Self {
        Self {
            catalogo: Catalogo::default(),
            por_numero: HashMap::new(),
            buscador: BuscadorHimnos::nuevo(Vec::new()),
            diapositivas: HashMap::new(),
        }
    }
}

pub struct Himnario {
    guardado: Arc<Almacen>,
    datos: Mutex<EstadoHimnario>,
    medidas: Mutex<HashMap<u32, (u32, u32)>>,
    version: AtomicU64,
    sondeando: AtomicBool,
    cerrado: AtomicBool,
    cola_pista: AsyncMutex<()>,
}

pub fn registrar(app: &App) -> Router<App> {
    app.estado.registrar("hymns", valor!({ "ready": false, "version": 0, "count": 0, "issues": 0, "favorites": [] }));

    let guardado = app.almacen("himnario", valor!({ "files": {}, "favorites": [] }));
    let favoritos_iniciales = preparar_guardado(&guardado);
    app.estado.poner("hymns", valor!({ "favorites": favoritos_iniciales }));

    let h = Arc::new(Himnario {
        guardado,
        datos: Mutex::default(),
        medidas: Mutex::default(),
        version: AtomicU64::new(0),
        sondeando: AtomicBool::new(false),
        cerrado: AtomicBool::new(false),
        cola_pista: AsyncMutex::new(()),
    });

    asegurar_carpetas(&app.contenido.borrow().himnario);
    let app_videos = app.clone();
    app.montar("/himnos/", move || app_videos.contenido.borrow().himnario.join("videos"));
    let app_letras = app.clone();
    app.montar("/himnos-letras/", move || app_letras.contenido.borrow().himnario.join("diapositivas"));

    h.cargar(app);

    app.dar_servicio(h.clone());
    app.tipo("song", Arc::new(TipoCanto { app: app.clone(), himnario: h.clone() }));
    app.tipo("lyrics", Arc::new(TipoLetras { app: app.clone(), himnario: h.clone() }));

    let h_fav = h.clone();
    app.accion("hymns.favorite", Some("hymns.favorite"), move |app, _, datos| {
        let h = h_fav.clone();
        async move { marcar_favorito(&app, &h, &datos) }
    });

    let h_cierre = h.clone();
    app.al_cerrar(move |_| {
        h_cierre.cerrado.store(true, SeqCst);
    });

    // Suscrito antes de lanzar la vigilancia para no perder el escaneo inicial de ffmpeg.
    let cambios_estado = app.estado.suscribir();
    let tenia_ffmpeg = app.programas.tiene("ffmpeg");
    tokio::spawn(vigilar(app.clone(), h, cambios_estado, tenia_ffmpeg));

    Router::new()
        .route("/api/hymns", get(listar))
        .route("/api/hymns/search", get(buscar))
        .route("/api/hymns/{number}", get(detalle))
        .route("/api/hymns/{number}/pista.mp4", get(pista_mp4))
}

fn preparar_guardado(guardado: &Almacen) -> Vec<u32> {
    let mut guardar = false;
    let favoritos = guardado.con(|d| {
        if !d["files"].is_object() {
            d["files"] = valor!({});
        }
        if !d["favorites"].is_array() {
            d["favorites"] = valor!([]);
        }
        let mut favs: Vec<u32> = d["favorites"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
            .collect();
        favs.sort_unstable();
        favs.dedup();
        if !favs.is_empty() && !verdadero(&d["favoritesUpdated"]) {
            d["favoritesUpdated"] = valor!(ahora_ms());
            guardar = true;
        }
        favs
    });
    if guardar {
        let _ = guardado.cambiar(|_| Ok::<_, HttpError>(()));
    }
    favoritos
}

fn asegurar_carpetas(base: &Ruta) {
    let _ = fs::create_dir_all(base.join("videos"));
    let _ = fs::create_dir_all(base.join("letras"));
}

fn marcar_favorito(app: &App, h: &Himnario, datos: &Value) -> Result<Value, HttpError> {
    let numero = numero_de(&datos["number"]).ok_or_else(|| HttpError::new(404, NO_ESTA))?;
    if !h.existe(numero) {
        return Err(HttpError::new(404, NO_ESTA));
    }
    let activar = verdadero(&datos["on"]);
    let favoritos = h.guardado.cambiar(|d| {
        let mut lista: Vec<u32> = d["favorites"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
            .filter(|&x| x != numero)
            .collect();
        if activar {
            lista.push(numero);
            lista.sort_unstable();
        }
        d["favorites"] = valor!(lista);
        d["favoritesUpdated"] = valor!(ahora_ms());
        Ok::<_, HttpError>(lista)
    })?;
    app.estado.poner("hymns", valor!({ "favorites": favoritos }));
    Ok(Value::Null)
}

impl Himnario {
    fn cargar(&self, app: &App) {
        let base = app.contenido.borrow().himnario.clone();
        asegurar_carpetas(&base);
        let videos = listar_archivos(&base.join("videos"), &VIDEO_EXTENSIONES);
        let letras = leer_letras_carpeta(&base.join("letras"));
        let diapositivas = leer_diapositivas(&base.join("diapositivas"));
        let catalogo = construir_catalogo(&videos, Some(&letras));
        let por_numero: HashMap<u32, usize> = catalogo
            .himnos
            .iter()
            .enumerate()
            .map(|(i, h)| (h.numero, i))
            .collect();
        let presentes: HashSet<String> = catalogo.himnos.iter().map(|h| h.archivo.clone()).collect();
        let buscador = BuscadorHimnos::nuevo(catalogo.himnos.clone());

        bloquear(&self.medidas).clear();
        *bloquear(&self.datos) = EstadoHimnario { catalogo, por_numero, buscador, diapositivas };

        // Lo anotado de archivos que ya no están se olvida.
        self.guardado.con(|d| {
            if let Some(mapa) = d["files"].as_object_mut() {
                mapa.retain(|k, _| presentes.contains(k));
            }
        });

        self.publicar(app);
        proyeccion::refrescar(app);
    }

    fn publicar(&self, app: &App) {
        let version = self.version.fetch_add(1, SeqCst) + 1;
        let (cantidad, avisos) = {
            let datos = bloquear(&self.datos);
            (datos.catalogo.himnos.len(), notas_informe(&datos.catalogo.informe).len())
        };
        app.estado.poner("hymns", valor!({ "ready": true, "version": version, "count": cantidad, "issues": avisos }));
    }

    fn existe(&self, numero: u32) -> bool {
        bloquear(&self.datos).por_numero.contains_key(&numero)
    }

    fn buscar_himno(&self, numero: u32) -> Option<Himno> {
        let datos = bloquear(&self.datos);
        let &i = datos.por_numero.get(&numero)?;
        datos.catalogo.himnos.get(i).cloned()
    }

    fn diapositivas_de(&self, numero: u32) -> Option<Diapositivas> {
        bloquear(&self.datos).diapositivas.get(&numero).cloned()
    }

    fn conocido(&self, himno: &Himno) -> Option<(Option<f64>, Option<u64>)> {
        self.guardado.con(|d| {
            let info = d["files"].get(&himno.archivo)?;
            let tam = info["size"].as_u64()?;
            let mod_ok = info["modified"]
                .as_u64()
                .map(|m| m == himno.modificado)
                .or_else(|| info["modified"].as_f64().map(|m| m.round() as u64 == himno.modificado))
                .unwrap_or(false);
            if tam != himno.tamano || !mod_ok {
                return None;
            }
            Some((info["duration"].as_f64(), info["tracks"].as_u64()))
        })
    }

    fn duracion_de(&self, himno: &Himno) -> Option<f64> {
        self.conocido(himno).and_then(|(dur, _)| dur)
    }

    // `None`: aún no se ha mirado el archivo con ffprobe.
    fn tiene_pista(&self, himno: &Himno) -> Option<bool> {
        self.conocido(himno).and_then(|(_, pistas)| pistas.map(|t| t >= 2))
    }

    fn por_que_sin_pista(&self, app: &App, himno: &Himno) -> Option<String> {
        motivo_sin_pista(app.programas.tiene("ffmpeg"), self.tiene_pista(himno), himno.numero)
    }

    fn vista(&self, app: &App, himno: &Himno, diap: Option<&Diapositivas>) -> Value {
        let sin_pista = self.por_que_sin_pista(app, himno);
        let (cantidad_diap, base_diap, archivos_diap) = match diap {
            Some(s) => (
                s.archivos.len(),
                valor!(format!("/himnos-letras/{}/", codificar(&s.carpeta))),
                valor!(s.archivos),
            ),
            None => (0, Value::Null, valor!([])),
        };
        valor!({
            "number": himno.numero,
            "title": himno.titulo,
            "category": himno.categoria,
            "duration": self.duracion_de(himno),
            "lyrics": himno.partes.is_some(),
            "instrumental": self.tiene_pista(himno),
            "slides": cantidad_diap,
            "slidesBase": base_diap,
            "slideFiles": archivos_diap,
            "url": url_de(himno),
            "instrumentalUrl": if sin_pista.is_some() { Value::Null } else { valor!(url_pista(himno)) },
        })
    }

    fn medidas_de(&self, app: &App, numero: u32, s: &Diapositivas) -> (u32, u32) {
        if let Some(&m) = bloquear(&self.medidas).get(&numero) {
            return m;
        }
        let ruta = app
            .contenido
            .borrow()
            .himnario
            .join("diapositivas")
            .join(&s.carpeta)
            .join(&s.archivos[0]);
        let medidas = leer_medidas_imagen(&ruta).unwrap_or((4, 3));
        bloquear(&self.medidas).insert(numero, medidas);
        medidas
    }

    /// Archivo de video del himno para generar su copia de vista previa en celulares.
    pub fn archivo_vista_previa(&self, app: &App, datos: &Value) -> Option<PathBuf> {
        let himno = self.buscar_himno(numero_de(&datos["number"])?)?;
        Some(app.contenido.borrow().himnario.join("videos").join(&himno.archivo))
    }
}

fn url_de(himno: &Himno) -> String {
    format!("/himnos/{}", codificar(&himno.archivo))
}

fn url_pista(himno: &Himno) -> String {
    format!("/api/hymns/{}/pista.mp4?v={}", himno.numero, himno.modificado)
}

fn url_diapositiva(s: &Diapositivas, i: usize) -> String {
    format!("/himnos-letras/{}/{}", codificar(&s.carpeta), codificar(&s.archivos[i]))
}

pub fn motivo_sin_pista(tiene_ffmpeg: bool, tiene_pista: Option<bool>, numero: u32) -> Option<String> {
    if !tiene_ffmpeg {
        return Some(SIN_FFMPEG_CONSEJO.into());
    }
    if tiene_pista == Some(false) {
        return Some(format!("El himno {numero} no trae pista instrumental."));
    }
    None
}

fn leer_medidas_imagen(ruta: &Ruta) -> Option<(u32, u32)> {
    let mut archivo = fs::File::open(ruta).ok()?;
    let mut cabecera = Vec::new();
    archivo.by_ref().take(1 << 20).read_to_end(&mut cabecera).ok()?;
    let (_, ancho, alto) = info_imagen(&cabecera)?;
    Some((ancho, alto))
}

// ---- Lectura de carpetas y vigilancia ----

fn modificado_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

fn tiene_extension(nombre: &str, extensiones: &[&str]) -> bool {
    let minusculas = nombre.to_lowercase();
    extensiones.iter().any(|ext| minusculas.ends_with(ext))
}

fn listar_archivos(dir: &Ruta, extensiones: &[&str]) -> Vec<ArchivoVideo> {
    let mut nombres: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name().to_string_lossy().into_owned();
            (!nombre.starts_with('.') && tiene_extension(&nombre, extensiones)).then_some(nombre)
        })
        .collect();
    nombres.sort();
    nombres
        .into_iter()
        .filter_map(|nombre| {
            let meta = fs::metadata(dir.join(&nombre)).ok()?;
            meta.is_file().then(|| ArchivoVideo {
                nombre,
                tamano: meta.len(),
                modificado: modificado_ms(&meta),
            })
        })
        .collect()
}

fn leer_letras_carpeta(dir: &Ruta) -> LetrasLeidas {
    let mut combinado = LetrasLeidas::default();
    for archivo in listar_archivos(dir, &LETRAS_EXTENSIONES) {
        if archivo.nombre.to_lowercase().starts_with("leeme.") {
            continue;
        }
        let Ok(texto) = fs::read_to_string(dir.join(&archivo.nombre)) else { continue };
        let leido = leer_letras(&texto);
        if combinado.libro.is_none() {
            combinado.libro = leido.libro;
        }
        combinado.himnos.extend(leido.himnos);
        combinado.avisos.extend(leido.avisos);
        for cat in leido.categorias {
            if let Some(misma) = combinado.categorias.iter_mut().find(|c| c.nombre == cat.nombre) {
                misma.numeros.extend(cat.numeros);
            } else {
                combinado.categorias.push(cat);
            }
        }
    }
    combinado
}

fn numero_carpeta_diapositiva(nombre: &str) -> Option<u32> {
    let digitos = nombre.bytes().take_while(u8::is_ascii_digit).count();
    if digitos == 0 {
        return None;
    }
    let resto = &nombre[digitos..];
    if !resto.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let numero = nombre[..digitos].parse::<u32>().ok()?;
    (numero > 0).then_some(numero)
}

fn numero_imagen_diapositiva(nombre: &str) -> Option<u32> {
    let (base, ext) = nombre.rsplit_once('.')?;
    if base.is_empty() || !base.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png") {
        return None;
    }
    base.parse::<u32>().ok()
}

fn leer_diapositivas(dir: &Ruta) -> HashMap<u32, Diapositivas> {
    let mut halladas = HashMap::new();
    let mut carpetas: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            meta.is_dir().then(|| e.file_name().to_string_lossy().into_owned())
        })
        .collect();
    carpetas.sort();

    for carpeta in carpetas {
        let Some(numero) = numero_carpeta_diapositiva(&carpeta) else { continue };
        if halladas.contains_key(&numero) {
            continue;
        }
        let mut archivos: Vec<(u32, String)> = fs::read_dir(dir.join(&carpeta))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let nombre = e.file_name().to_string_lossy().into_owned();
                let orden = numero_imagen_diapositiva(&nombre)?;
                Some((orden, nombre))
            })
            .collect();
        archivos.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let nombres: Vec<String> = archivos.into_iter().map(|(_, n)| n).collect();
        if !nombres.is_empty() {
            halladas.insert(numero, Diapositivas { carpeta, archivos: nombres });
        }
    }
    halladas
}

type FirmaArchivo = (String, u64, Option<SystemTime>);
type FirmaHimnario = (Vec<FirmaArchivo>, Vec<FirmaArchivo>, Vec<(String, Vec<FirmaArchivo>)>);

fn firma_carpeta(dir: &Ruta) -> Vec<FirmaArchivo> {
    let mut lista: Vec<FirmaArchivo> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok()))
        })
        .collect();
    lista.sort();
    lista
}

fn firma_himnario(base: &Ruta) -> FirmaHimnario {
    let videos = firma_carpeta(&base.join("videos"));
    let letras = firma_carpeta(&base.join("letras"));
    let mut diaps: Vec<(String, Vec<FirmaArchivo>)> = fs::read_dir(base.join("diapositivas"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            if !m.is_dir() {
                return None;
            }
            let nombre = e.file_name().to_string_lossy().into_owned();
            Some((nombre, firma_carpeta(&e.path())))
        })
        .collect();
    diaps.sort_by(|a, b| a.0.cmp(&b.0));
    (videos, letras, diaps)
}

async fn vigilar(
    app: App,
    h: Arc<Himnario>,
    mut cambios_estado: broadcast::Receiver<Arc<crate::estado::Cambio>>,
    mut tenia_ffmpeg: bool,
) {
    let mut contenido = app.contenido.subscribe();
    let mut antes = firma_himnario(&app.contenido.borrow().himnario);
    if app.programas.tiene("ffmpeg") {
        tenia_ffmpeg = true;
        sondear_pronto(&app, &h);
    }
    let mut tic = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            cambio = contenido.changed() => {
                if cambio.is_err() {
                    return;
                }
                let dir = contenido.borrow_and_update().himnario.clone();
                // Las pistas de paso son de los videos de la carpeta anterior.
                let _ = fs::remove_dir_all(app.datos.join("tmp").join("himnos"));
                h.cargar(&app);
                sondear_pronto(&app, &h);
                antes = firma_himnario(&dir);
            }
            aviso = cambios_estado.recv() => {
                let revisar = match aviso {
                    Ok(c) => c.ns == "tools",
                    Err(broadcast::error::RecvError::Lagged(_)) => true,
                    Err(broadcast::error::RecvError::Closed) => return,
                };
                if revisar {
                    let tiene = app.programas.tiene("ffmpeg");
                    if tiene != tenia_ffmpeg {
                        tenia_ffmpeg = tiene;
                        h.publicar(&app);
                        sondear_pronto(&app, &h);
                    }
                }
            }
            _ = tic.tick() => {
                if h.cerrado.load(SeqCst) {
                    return;
                }
                let dir = app.contenido.borrow().himnario.clone();
                let ahora = firma_himnario(&dir);
                if ahora != antes {
                    antes = ahora;
                    h.cargar(&app);
                    sondear_pronto(&app, &h);
                }
            }
        }
    }
}

// ---- Mirar los videos con ffprobe, poco a poco y sin estorbar ----

fn sonando_ahora(app: &App) -> bool {
    app.estado.leer("projection")["mode"] == "live"
        && app.estado.leer("live")["state"]["clock"]["playing"] == true
}

fn sondear_pronto(app: &App, h: &Arc<Himnario>) {
    if !app.programas.tiene("ffmpeg") || h.sondeando.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    let h = h.clone();
    tokio::spawn(async move {
        let mut cambiados = 0usize;
        let mut fallidos: HashSet<String> = HashSet::new();
        loop {
            if h.cerrado.load(SeqCst) {
                break;
            }
            let siguiente = {
                let datos = bloquear(&h.datos);
                datos
                    .catalogo
                    .himnos
                    .iter()
                    .find(|himno| h.conocido(himno).is_none() && !fallidos.contains(&himno.archivo))
                    .cloned()
            };
            let Some(himno) = siguiente else { break };
            // Lo que suena en pantalla es lo primero.
            while sonando_ahora(&app) && !h.cerrado.load(SeqCst) {
                tokio::time::sleep(Duration::from_millis(PAUSA_SONDEO_MS)).await;
            }
            if h.cerrado.load(SeqCst) {
                break;
            }
            let ruta = app.contenido.borrow().himnario.join("videos").join(&himno.archivo);
            let app_sondeo = app.clone();
            let info = tokio::task::spawn_blocking(move || sondear_archivo(&app_sondeo, &ruta))
                .await
                .ok()
                .flatten();
            let Some((duracion, pistas)) = info else {
                fallidos.insert(himno.archivo);
                continue;
            };
            h.guardado.con(|d| {
                d["files"][&himno.archivo] = valor!({
                    "size": himno.tamano,
                    "modified": himno.modificado,
                    "duration": duracion,
                    "tracks": pistas,
                });
            });
            cambiados += 1;
            if cambiados.is_multiple_of(100) {
                let _ = h.guardado.cambiar(|_| Ok::<_, HttpError>(()));
            }
        }
        h.sondeando.store(false, SeqCst);
        if cambiados > 0 && !h.cerrado.load(SeqCst) {
            let _ = h.guardado.cambiar(|_| Ok::<_, HttpError>(()));
            h.publicar(&app);
        }
    });
}

fn sondear_archivo(app: &App, ruta: &Ruta) -> Option<(Option<f64>, usize)> {
    let args: [&OsStr; 7] = [
        OsStr::new("-v"),
        OsStr::new("error"),
        OsStr::new("-print_format"),
        OsStr::new("json"),
        OsStr::new("-show_entries"),
        OsStr::new("format=duration:stream=codec_type"),
        ruta.as_os_str(),
    ];
    let hijo = app.programas.lanzar("ffmpeg", Some("ffprobe"), args).ok()?;
    let salida = hijo.wait_with_output().ok()?;
    if !salida.status.success() {
        return None;
    }
    let data: Value = serde_json::from_slice(&salida.stdout).ok()?;
    let duracion = numero_f64(&data["format"]["duration"])
        .filter(|&d| d > 0.0 && d < MAX_DURACION)
        .map(|d| (d * 1000.0).round() / 1000.0);
    let pistas = data["streams"]
        .as_array()
        .map_or(0, |s| s.iter().filter(|st| st["codec_type"] == "audio").count());
    Some((duracion, pistas))
}

// ---- La pista instrumental ----

async fn asegurar_pista(app: &App, h: &Himnario, himno: &Himno) -> Result<PathBuf, HttpError> {
    let carpeta = app.datos.join("tmp").join("himnos");
    let salida = carpeta.join(format!("{}-{}.mp4", himno.numero, himno.modificado));
    if salida.is_file() {
        return Ok(salida);
    }
    // Una copia a la vez: muchas peticiones juntas no lanzan cientos de ffmpeg.
    let _turno = h.cola_pista.lock().await;
    if salida.is_file() {
        return Ok(salida);
    }
    let origen = app.contenido.borrow().himnario.join("videos").join(&himno.archivo);
    let app_copia = app.clone();
    let salida_copia = salida.clone();
    tokio::task::spawn_blocking(move || generar_pista(&app_copia, &carpeta, &origen, &salida_copia))
        .await
        .map_err(HttpError::interno)??;
    Ok(salida)
}

fn generar_pista(app: &App, carpeta: &Ruta, origen: &Ruta, salida: &Ruta) -> Result<(), HttpError> {
    fs::create_dir_all(carpeta).map_err(|_| HttpError::new(500, "No se pudo preparar la pista instrumental."))?;
    let mut nombre_parcial = salida.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);

    let args: Vec<OsString> = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        origen.as_os_str().to_os_string(),
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "0:a:1".into(),
        "-c".into(),
        "copy".into(),
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
        parcial.as_os_str().to_os_string(),
    ];
    let mut hijo = app
        .programas
        .lanzar("ffmpeg", None, &args)
        .map_err(|e| if e.0.as_u16() == 409 { e } else { HttpError::new(500, "No se pudo preparar la pista instrumental.") })?;
    let estado = hijo
        .wait()
        .map_err(|_| HttpError::new(500, "No se pudo preparar la pista instrumental."))?;
    if !estado.success() || !parcial.is_file() {
        let _ = fs::remove_file(&parcial);
        return Err(HttpError::new(409, "Este himno no trae pista instrumental."));
    }
    // En Windows el antivirus suele abrir un instante el archivo recién escrito y renombrarlo falla.
    for restantes in (0..=4).rev() {
        if fs::rename(&parcial, salida).is_ok() {
            return Ok(());
        }
        if restantes > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    Err(HttpError::new(500, "No se pudo preparar la pista instrumental. Vuelve a intentarlo."))
}

// ---- Notas del informe ----

fn cuenta_himnos(n: usize) -> String {
    if n == 1 { "un himno".into() } else { format!("{n} himnos") }
}

pub fn notas_informe(r: &Informe) -> Vec<String> {
    let sin_explicar: Vec<u32> = r
        .sin_letra
        .iter()
        .copied()
        .filter(|n| !r.no_cuadran.contains(n))
        .collect();
    let mut notas = Vec::new();
    if !r.faltan.is_empty() {
        notas.push(format!("Faltan los videos de {}: {}.", cuenta_himnos(r.faltan.len()), rangos(&r.faltan)));
    }
    if !r.no_cuadran.is_empty() {
        notas.push(format!(
            "La letra de {} lleva otro título que su video, así que no se usa: {}. Revisa esos números en el archivo de letras: se buscan solo por número y por título.",
            cuenta_himnos(r.no_cuadran.len()),
            rangos(&r.no_cuadran),
        ));
    }
    if !sin_explicar.is_empty() && r.con_letra > 0 {
        notas.push(format!(
            "No hay letra para {}: {}. Se buscan solo por número y por título.",
            cuenta_himnos(sin_explicar.len()),
            rangos(&sin_explicar),
        ));
    }
    if !r.sin_video.is_empty() {
        let verbo = if r.sin_video.len() == 1 { "puede" } else { "pueden" };
        notas.push(format!(
            "Hay letra de {} sin video, así que no se {verbo} proyectar: {}.",
            cuenta_himnos(r.sin_video.len()),
            rangos(&r.sin_video),
        ));
    }
    if !r.repetidos.is_empty() {
        notas.push(format!(
            "Hay más de un video para {} (se usa el primero): {}.",
            cuenta_himnos(r.repetidos.len()),
            rangos(&r.repetidos),
        ));
    }
    if !r.sin_numero.is_empty() {
        let n = r.sin_numero.len();
        let cabecera = if n == 1 { "Un archivo no empieza".into() } else { format!("{n} archivos no empiezan") };
        let verbo = if n == 1 { "usa" } else { "usan" };
        let muestra = r.sin_numero.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        let mas = if n > 4 { "…" } else { "" };
        notas.push(format!("{cabecera} por el número del himno y no se {verbo}: {muestra}{mas}."));
    }
    if r.total > 0 && r.con_letra == 0 {
        notas.push("No hay letras: copia el archivo de letras a la carpeta Contenido/Himnario/letras para buscar también por la letra.".into());
    }
    notas
}

// ---- Rutas HTTP ----

fn servicio(app: &App) -> Result<Arc<Himnario>, HttpError> {
    app.servicio::<Himnario>().ok_or_else(|| HttpError::interno("sin himnario"))
}

async fn listar(State(app): State<App>, ctx: Ctx) -> Result<Response, HttpError> {
    ctx.exigir(Some("hymns.read"))?;
    let h = servicio(&app)?;
    let version = h.version.load(SeqCst);
    let (himnos, categorias, informe) = {
        let datos = bloquear(&h.datos);
        let lista: Vec<Value> = datos
            .catalogo
            .himnos
            .iter()
            .map(|himno| h.vista(&app, himno, datos.diapositivas.get(&himno.numero)))
            .collect();
        let notas = notas_informe(&datos.catalogo.informe);
        let mut rep = serde_json::to_value(&datos.catalogo.informe).unwrap_or_default();
        rep["notes"] = valor!(notas);
        (lista, datos.catalogo.categorias.clone(), rep)
    };
    Ok(json(valor!({ "version": version, "hymns": himnos, "categories": categorias, "report": informe })))
}

async fn buscar(State(app): State<App>, ctx: Ctx, uri: Uri) -> Result<Response, HttpError> {
    ctx.exigir(Some("hymns.read"))?;
    let h = servicio(&app)?;
    let q = parametro(uri.query(), "q").unwrap_or_default();
    let limite = parametro(uri.query(), "limite")
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|l| l.is_finite() && *l != 0.0)
        .unwrap_or(30.0)
        .clamp(1.0, 100.0) as usize;
    let resultado = bloquear(&h.datos).buscador.buscar(&q, limite);
    Ok(json(resultado))
}

async fn detalle(State(app): State<App>, ctx: Ctx, Path(numero): Path<String>) -> Result<Response, HttpError> {
    ctx.exigir(Some("hymns.read"))?;
    let h = servicio(&app)?;
    let n = numero.trim().parse::<u32>().ok().ok_or_else(|| HttpError::new(404, NO_ESTA))?;
    let (himno, diap) = {
        let datos = bloquear(&h.datos);
        let &i = datos.por_numero.get(&n).ok_or_else(|| HttpError::new(404, NO_ESTA))?;
        (datos.catalogo.himnos[i].clone(), datos.diapositivas.get(&n).cloned())
    };
    let mut respuesta = h.vista(&app, &himno, diap.as_ref());
    respuesta["parts"] = valor!(himno.partes.unwrap_or_default());
    Ok(json(respuesta))
}

async fn pista_mp4(
    State(app): State<App>,
    Path(numero): Path<String>,
    metodo: Method,
    cabeceras: HeaderMap,
) -> Result<Response, HttpError> {
    let h = servicio(&app)?;
    // El número se valida como entero antes de buscar el archivo en el catálogo.
    let n = numero.trim().parse::<u32>().ok().ok_or_else(|| HttpError::new(404, NO_ESTA))?;
    let himno = h.buscar_himno(n).ok_or_else(|| HttpError::new(404, NO_ESTA))?;
    if !app.programas.tiene("ffmpeg") {
        return Err(HttpError::new(409, SIN_FFMPEG_PISTA));
    }
    let archivo = asegurar_pista(&app, &h, &himno).await?;
    manna_borde::archivos::servir_archivo(&metodo, &cabeceras, &archivo)
        .await
        .ok_or_else(|| HttpError::new(500, "No se pudo preparar la pista instrumental."))
}

// ---- Helpers numéricos ----

fn numero_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

fn numero_de(v: &Value) -> Option<u32> {
    numero_f64(v)
        .filter(|f| f.fract() == 0.0 && *f >= 1.0 && *f <= f64::from(u32::MAX))
        .map(|f| f as u32)
}

fn pista_valida(v: &Value) -> &'static str {
    if v.as_str() == Some("instrumental") { "instrumental" } else { "vocal" }
}

// ---- Tipo `song` ----

struct TipoCanto {
    app: App,
    himnario: Arc<Himnario>,
}

impl Tipo for TipoCanto {
    fn etiqueta(&self) -> &'static str {
        "Himno"
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let himno = self.himnario.buscar_himno(numero_de(&datos["number"])?)?;
        let pista = pista_valida(&datos["track"]);
        Some(valor!({
            "title": himno.titulo,
            "subtitle": format!("N.º {} · {}", himno.numero, nombre_pista(pista)),
            "steps": 1,
            "data": { "number": himno.numero, "track": pista },
        }))
    }

    fn resolver(&self, datos: &Value, _paso: Option<i64>) -> Option<Value> {
        let himno = self.himnario.buscar_himno(numero_de(&datos["number"])?)?;
        let pista = pista_valida(&datos["track"]);
        let duracion = self.himnario.duracion_de(&himno);
        let sin_pista = self.himnario.por_que_sin_pista(&self.app, &himno);
        let ruta_video = self.app.contenido.borrow().himnario.join("videos").join(&himno.archivo);
        let previa = self
            .app
            .servicio::<crate::modulos::medios::vista_previa::VistasPrevias>()
            .and_then(|vp| vp.url_para(&ruta_video));
        if pista == "instrumental" {
            if let Some(motivo) = sin_pista {
                return Some(valor!({
                    "number": himno.numero,
                    "title": himno.titulo,
                    "duration": duracion,
                    "preview": previa,
                    "unavailable": motivo,
                }));
            }
        }
        let instrumental = if sin_pista.is_some() { Value::Null } else { valor!(url_pista(&himno)) };
        Some(valor!({
            "number": himno.numero,
            "title": himno.titulo,
            "duration": duracion,
            "preview": previa,
            "track": pista,
            "url": url_de(&himno),
            "instrumental": instrumental,
        }))
    }

    fn en_vivo(&self, contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        let antes = previo.map(|(e, _)| e);
        let pista = if verdadero(&contenido["instrumental"]) && antes.is_some_and(|e| e["track"] == "instrumental") {
            valor!("instrumental")
        } else {
            contenido["track"].clone()
        };
        if let Some((e, at)) = previo {
            if e.get("clock").is_some_and(Value::is_object) {
                let mut reloj = e["clock"].clone();
                if !contenido["duration"].is_null() {
                    reloj["duration"] = contenido["duration"].clone();
                }
                return Some(valor!({ "clock": Reloj::congelar(&reloj, at).valor(), "track": pista }));
            }
        }
        let mut reloj = Reloj::nuevo(contenido["duration"].as_f64(), ahora_ms());
        reloj.playing = true;
        Some(valor!({ "clock": reloj.valor(), "track": pista }))
    }

    fn mandar(&self, estado: &Value, parche: &Value, contenido: &Value, ahora: u64) -> Result<Value, HttpError> {
        let mut reloj = Reloj::de(&estado["clock"]).unwrap_or_else(|| Reloj::nuevo(None, ahora));
        // Sin ffmpeg no se sabe cuánto dura hasta que una pantalla lo reproduce y lo informa.
        if reloj.duration.is_none() {
            if let Some(d) = parche["duration"].as_f64().filter(|d| d.is_finite() && *d > 0.0 && *d < MAX_DURACION) {
                reloj.duration = Some((d * 1000.0).round() / 1000.0);
            }
        }
        let mut pista = estado["track"].clone();
        if let Some(p) = parche.get("track") {
            if !p.as_str().is_some_and(|s| PISTAS.contains(&s)) {
                return Err(HttpError::new(400, "Ese sonido no existe: elige cantado o pista."));
            }
            if p == "instrumental" && !verdadero(&contenido["instrumental"]) {
                let motivo = numero_de(&contenido["number"])
                    .and_then(|n| {
                        self.himnario
                            .buscar_himno(n)
                            .and_then(|h| self.himnario.por_que_sin_pista(&self.app, &h))
                            .or_else(|| motivo_sin_pista(self.app.programas.tiene("ffmpeg"), None, n))
                    })
                    .unwrap_or_else(|| "Este himno no tiene pista instrumental.".into());
                return Err(HttpError::new(409, motivo));
            }
            pista = p.clone();
        }
        let nuevo = reloj.aplicar(parche, ahora)?;
        Ok(valor!({ "clock": nuevo.valor(), "track": pista }))
    }

    fn ocultar(&self, estado: &Value, _contenido: &Value, ahora: u64) -> Option<Value> {
        let reloj = Reloj::de(&estado["clock"])?.aplicar(&valor!({ "playing": false }), ahora).ok()?;
        let mut nuevo = estado.clone();
        nuevo["clock"] = reloj.valor();
        Some(nuevo)
    }

    fn termina(&self, estado: &Value) -> Option<f64> {
        let reloj = Reloj::de(&estado["clock"])?;
        let duracion = reloj.duration?;
        reloj.playing.then_some(reloj.at as f64 + (duracion - reloj.position) * 1000.0)
    }
}

// ---- Tipo `lyrics` (Letras sin música) ----

/// Siguiente paso (base 0) de `lyrics`: tras la última vuelve a la portada; en la portada «Anterior» se queda.
pub fn paso_letras(indice: i64, paginas: i64, delta: i64) -> Option<i64> {
    if paginas <= 0 {
        return None;
    }
    let objetivo = if delta > 0 { indice % paginas } else { indice - 2 };
    (objetivo >= 0).then_some(objetivo)
}

struct TipoLetras {
    app: App,
    himnario: Arc<Himnario>,
}

impl Tipo for TipoLetras {
    fn etiqueta(&self) -> &'static str {
        "Letra del himno"
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let himno = self.himnario.buscar_himno(numero_de(&datos["number"])?)?;
        let s = self.himnario.diapositivas_de(himno.numero)?;
        Some(valor!({
            "title": himno.titulo,
            "subtitle": format!("N.º {} · Letra sin música", himno.numero),
            "steps": s.archivos.len(),
            "data": { "number": himno.numero },
        }))
    }

    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value> {
        let himno = self.himnario.buscar_himno(numero_de(&datos["number"])?)?;
        let s = self.himnario.diapositivas_de(himno.numero)?;
        let total = s.archivos.len();
        if total == 0 {
            return None;
        }
        let i = paso.map_or(0, |p| p.clamp(0, total as i64 - 1) as usize);
        let siguiente = (i + 1) % total;
        let (ancho, alto) = self.himnario.medidas_de(&self.app, himno.numero, &s);
        let miniaturas: Vec<String> = (0..total).map(|k| url_diapositiva(&s, k)).collect();
        let actual = miniaturas[i].clone();
        let referencia = if i == 0 { "Portada".into() } else { format!("Diapositiva {}", i + 1) };
        let prox = if total > 1 {
            valor!({ "index": siguiente + 1, "thumb": miniaturas[siguiente] })
        } else {
            Value::Null
        };
        Some(valor!({
            "number": himno.numero,
            "title": himno.titulo,
            "reference": referencia,
            "index": i + 1,
            "pages": total,
            "url": actual,
            "thumb": actual,
            "thumbs": miniaturas,
            "width": ancho,
            "height": alto,
            "fit": "contain",
            "next": prox,
        }))
    }

    fn en_vivo(&self, _contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        Some(vista_inicial(&valor!("contain"), previo.map(|(e, _)| e)))
    }

    fn mandar(&self, estado: &Value, parche: &Value, _contenido: &Value, _ahora: u64) -> Result<Value, HttpError> {
        let mut p = if parche.is_object() { parche.clone() } else { valor!({}) };
        p["fit"] = valor!("contain");
        Ok(aplicar_vista(estado, &p))
    }

    fn dar_paso<'a>(&'a self, item: &'a Value, delta: i64) -> Paso<'a> {
        Box::pin(async move {
            let indice = item["index"].as_i64().unwrap_or(1);
            let paginas = item["pages"].as_i64().unwrap_or(0);
            if let Some(objetivo) = paso_letras(indice, paginas, delta) {
                let fuente = Fuente {
                    kind: "lyrics".into(),
                    data: item["source"]["data"].clone(),
                    step: Some(objetivo),
                    order_id: item["source"]["orderId"].as_str().map(String::from),
                    por: None,
                };
                let _ = proyeccion::mostrar_paso(&self.app, fuente);
            }
            true
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn paso_de_letras_sin_musica() {
        // Portada (1) avanza a diapositiva 2 (step 1); última (3) vuelve a portada (step 0).
        assert_eq!(paso_letras(1, 3, 1), Some(1));
        assert_eq!(paso_letras(2, 3, 1), Some(2));
        assert_eq!(paso_letras(3, 3, 1), Some(0));
        // En portada, «Anterior» se queda; desde otras diapositivas retrocede.
        assert_eq!(paso_letras(1, 3, -1), None);
        assert_eq!(paso_letras(2, 3, -1), Some(0));
        assert_eq!(paso_letras(3, 3, -1), Some(1));
    }

    #[test]
    fn himno_sin_pista_y_sin_ffmpeg() {
        assert_eq!(motivo_sin_pista(false, None, 5).as_deref(), Some(SIN_FFMPEG_CONSEJO));
        assert_eq!(motivo_sin_pista(true, Some(false), 5).as_deref(), Some("El himno 5 no trae pista instrumental."));
        assert_eq!(motivo_sin_pista(true, Some(true), 5), None);
        assert_eq!(motivo_sin_pista(true, None, 5), None);
    }

    #[test]
    fn notas_del_informe_cubren_casos_del_himnario() {
        let informe = Informe {
            total: 9,
            con_letra: 7,
            faltan: vec![7],
            repetidos: vec![8],
            sin_numero: vec!["suelto.mp4".into()],
            no_cuadran: vec![4],
            sin_letra: vec![4, 6],
            sin_video: vec![7],
        };
        let notas = notas_informe(&informe);
        assert_eq!(notas.len(), 6);
        assert!(notas[0].contains("un himno: 7"));
        assert!(notas[1].contains("otro título que su video"));
        assert!(notas[2].contains("No hay letra para un himno: 6"));
        assert!(notas[3].contains("sin video"));
        assert!(notas[4].contains("más de un video"));
        assert!(notas[5].contains("Un archivo no empieza"));
    }
}
