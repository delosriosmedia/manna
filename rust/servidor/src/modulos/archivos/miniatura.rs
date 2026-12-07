//! Miniaturas hechas en el equipo (E8, parte 3): `GET /api/archivos/miniatura?lugar=&ruta=&ancho=`. Una imagen JPEG
//! pequeña de una imagen o de un video (un cuadro hacia el segundo 1), con ffmpeg y solo de lo que el explorador deja ver.
use super::{archivos, en_la_nube, ocultas, partes, resolver_entrada, solo_ventana, tipo_de, Archivos, RUTA_MALA, SIN_ARCHIVO};
use crate::{
    azar_hex, bloquear,
    http::{Ctx, HttpError},
    modulos::{
        imagenes::info_imagen,
        medios::{abrir_validado, clips::reconocer, conversion::esta_sonando, conversion::renombrar_con_reintentos, vista_previa::clave_vista_previa},
    },
    programas,
    tiempo_real::parametro,
    App,
};
use axum::{
    extract::State,
    http::{header, Uri},
    response::{IntoResponse, Response},
};
use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::Child,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ANCHO: u32 = 320;
const TOPE_ANCHO: u32 = 640;
const TOPE_CACHE: u64 = 200 << 20;
/// Lo más que puede tardar una miniatura (ffmpeg incluido) y lo más que espera a que deje de sonar algo.
const LIMITE: Duration = Duration::from_secs(15);
pub(super) const A_LA_VEZ: usize = 2;
/// Una imagen de más de 100 millones de puntos (un PNG pequeño puede declarar medidas enormes) no se decodifica.
const MAX_PUNTOS: u64 = 100_000_000;
const SIN_FFMPEG: &str = "Hace falta ffmpeg en el equipo principal para preparar miniaturas.";
const NO_CONOCIDO: &str = "Ese archivo no es una imagen ni un video que Manna conozca.";
const SIN_MINIATURA: &str = "De ese tipo de archivo no se hace miniatura.";
const EN_LA_NUBE: &str = "Ese archivo solo está en la nube (OneDrive): no se abre para no descargarlo.";
const SONANDO: &str = "Manna está reproduciendo algo: las miniaturas esperan a que termine.";

/// Lo que se le da a ffmpeg. Una imagen entra por la entrada estándar, desde el archivo ya abierto y comprobado: no hay
/// ruta que cambiar ni que expandir. Un video necesita poder buscar en el archivo (un MP4 con el índice al final), así
/// que va por su ruta, comprobada otra vez justo antes de lanzar.
enum Entrada {
    Imagen(fs::File),
    Video,
}

/// Lo que se sabe de un archivo ya comprobado: dónde está de verdad, qué es, y dónde queda su miniatura.
struct Origen {
    real: PathBuf,
    entrada: Entrada,
    /// El demuxer que se le impone a ffmpeg según lo que el archivo es por dentro, no por su nombre.
    formato: &'static str,
    tamano: u64,
    ancho: u32,
    cache: PathBuf,
}

pub(super) async fn miniatura(State(app): State<App>, ctx: Ctx, uri: Uri) -> Result<Response, HttpError> {
    solo_ventana(&ctx)?;
    let consulta = uri.query();
    let pedido = |k: &str| parametro(consulta, k).unwrap_or_default();
    let ancho = pedido("ancho").parse::<u32>().unwrap_or(ANCHO).clamp(16, TOPE_ANCHO);
    let (lugar, ruta) = (pedido("lugar"), pedido("ruta"));
    let app_prepara = app.clone();
    let origen = tokio::task::spawn_blocking(move || preparar(&app_prepara, &lugar, &ruta, ancho)).await.map_err(HttpError::interno)??;
    if let Some(r) = de_la_cache(&origen.cache) {
        return Ok(r);
    }
    if !app.programas.tiene("ffmpeg") {
        return Err(HttpError::new(503, SIN_FFMPEG));
    }
    // Cede el paso a lo que suena: mientras algo suena no se prepara nada, y se espera como mucho `LIMITE`.
    let fin = Instant::now() + LIMITE;
    while esta_sonando(&app.estado.leer("projection"), &app.estado.leer("live")) {
        if Instant::now() >= fin {
            return Err(HttpError::new(503, SONANDO));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let servicio = archivos(&app)?;
    let turno = servicio.miniaturas.clone().acquire_owned().await.map_err(HttpError::interno)?;
    // Otra petición igual pudo hacerla mientras esperaba el turno.
    if let Some(r) = de_la_cache(&origen.cache) {
        return Ok(r);
    }
    let cache = origen.cache.clone();
    // El turno viaja con el trabajo: si el navegador cancela la petición, ffmpeg sigue vivo hasta acabar y el turno no se
    // suelta antes (si no, las canceladas dejarían pasar a otras y se acumularían procesos).
    tokio::task::spawn_blocking(move || {
        let _turno = turno;
        generar(&app, origen, LIMITE, &servicio)
    })
    .await
    .map_err(HttpError::interno)??;
    de_la_cache(&cache).ok_or_else(|| HttpError::interno("la miniatura no quedó en la caché"))
}

fn de_la_cache(cache: &Path) -> Option<Response> {
    let bytes = fs::read(cache).ok()?;
    Some(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, no-cache")], bytes).into_response())
}

/// Las mismas reglas que listar, y además: un archivo de verdad (no una tubería), que no esté solo en la nube, y que por su
/// contenido (no por su nombre) sea una imagen o un video. El archivo se abre una vez y se comprueba el abierto.
fn preparar(app: &App, lugar: &str, ruta: &str, ancho: u32) -> Result<Origen, HttpError> {
    let partes = partes(ruta)?;
    if partes.is_empty() {
        return Err(HttpError::new(400, RUTA_MALA));
    }
    let base = archivos(app)?.base(app, lugar)?;
    let real = resolver_entrada(&base, &partes, &ocultas(app)).ok_or_else(|| HttpError::new(404, SIN_ARCHIVO))?;
    let meta = fs::metadata(&real).map_err(|_| HttpError::new(404, SIN_ARCHIVO))?;
    comprobar_origen(meta.is_file(), en_la_nube(&meta))?;
    let video = match tipo_de(&real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) {
        "imagen" => false,
        "video" => true,
        _ => return Err(HttpError::new(415, SIN_MINIATURA)),
    };
    let archivo = abrir_validado(&real).map_err(|_| HttpError::new(404, SIN_ARCHIVO))?;
    // 1 MB como en una subida: las fotos de cámara llevan metadatos grandes antes de sus medidas.
    let mut cabecera = Vec::new();
    (&archivo).take(1 << 20).read_to_end(&mut cabecera).and_then(|_| (&archivo).rewind()).map_err(|_| HttpError::new(404, SIN_ARCHIVO))?;
    let (entrada, formato) = if video {
        let (ext, _) = reconocer(&cabecera).filter(|(_, tipo)| *tipo == "video").ok_or_else(|| HttpError::new(415, NO_CONOCIDO))?;
        (Entrada::Video, demuxer_de_video(ext))
    } else {
        let (formato, ancho_img, alto_img) = info_imagen(&cabecera).ok_or_else(|| HttpError::new(415, NO_CONOCIDO))?;
        if u64::from(ancho_img) * u64::from(alto_img) > MAX_PUNTOS {
            return Err(HttpError::new(413, "Esa imagen es demasiado grande para hacerle miniatura."));
        }
        (Entrada::Imagen(archivo), demuxer_de_imagen(formato))
    };
    let modificado = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    let cache = app.datos.join("tmp").join("miniaturas").join(format!("{}.jpg", clave(&real.to_string_lossy(), meta.len(), modificado, ancho)));
    Ok(Origen { real, entrada, formato, tamano: meta.len(), ancho, cache })
}

fn demuxer_de_imagen(formato: &str) -> &'static str {
    match formato {
        "png" => "png_pipe",
        "jpeg" => "jpeg_pipe",
        "webp" => "webp_pipe",
        _ => "gif",
    }
}

/// El demuxer de ffmpeg para cada contenedor que `reconocer` distingue por su cabecera.
fn demuxer_de_video(ext: &str) -> &'static str {
    match ext {
        ".mkv" | ".webm" => "matroska",
        ".avi" => "avi",
        ".flv" => "flv",
        ".wmv" => "asf",
        ".mpg" => "mpeg",
        ".ts" => "mpegts",
        _ => "mov",
    }
}

fn comprobar_origen(es_archivo: bool, en_nube: bool) -> Result<(), HttpError> {
    if !es_archivo {
        return Err(HttpError::new(404, SIN_ARCHIVO));
    }
    // Leerlo lo descargaría de OneDrive: nunca se abre.
    if en_nube {
        return Err(HttpError::new(409, EN_LA_NUBE));
    }
    Ok(())
}

/// La clave de la caché: el mismo original (ruta, tamaño y fecha) al mismo ancho da la misma miniatura.
fn clave(ruta: &str, tamano: u64, modificado: u64, ancho: u32) -> String {
    format!("{}-{ancho}", clave_vista_previa(ruta, tamano, modificado))
}

/// Hace la miniatura con ffmpeg a baja prioridad y la deja en la caché; `limite` es el total, con los reintentos. Los ffmpeg
/// vivos se apuntan en `vivos` para cerrarlos si Manna se apaga.
fn generar(app: &App, o: Origen, limite: Duration, servicio: &Archivos) -> Result<(), HttpError> {
    let dir = o.cache.parent().ok_or_else(|| HttpError::interno("sin carpeta de caché"))?;
    fs::create_dir_all(dir).map_err(HttpError::interno)?;
    // Windows da las rutas con `\\?\C:\…`; ffmpeg las lee mejor sin ese prefijo.
    let ruta = match o.real.to_str().and_then(|t| t.strip_prefix(r"\\?\")) {
        Some(sin) if sin.as_bytes().get(1) == Some(&b':') => PathBuf::from(sin),
        _ => o.real.clone(),
    };
    let fin = Instant::now() + limite;
    // Un video que dura menos de un segundo no da cuadro hacia el segundo 1: se repite con el primero.
    let intentos: &[Option<u32>] = if matches!(o.entrada, Entrada::Video) { &[Some(1), Some(0)] } else { &[None] };
    for segundo in intentos {
        let (entrada, stdin) = match &o.entrada {
            Entrada::Imagen(f) => (None, Some(f.try_clone().map_err(HttpError::interno)?)),
            // Justo antes de lanzar: sigue siendo el mismo archivo que se comprobó (no un enlace puesto en su lugar).
            Entrada::Video => match abrir_validado(&ruta).and_then(|f| f.metadata()) {
                Ok(m) if m.len() == o.tamano => (Some(ruta.as_path()), None),
                _ => return Err(HttpError::new(404, SIN_ARCHIVO)),
            },
        };
        let parcial = o.cache.with_extension(format!("{}.parcial", azar_hex(4)));
        let mut hijo = app.programas.lanzar_silencioso("ffmpeg", args_ffmpeg(entrada, o.formato, &parcial, o.ancho, *segundo), stdin)?;
        let pid = hijo.id();
        // Si Manna ya se cierra, este ffmpeg no se queda (ni se lanza el intento siguiente).
        if !bloquear(&servicio.vivos).registrar(pid) {
            programas::cerrar_arbol(&mut hijo);
            let _ = fs::remove_file(&parcial);
            return Err(HttpError::new(503, "Manna se está cerrando."));
        }
        let resultado = esperar(&mut hijo, fin.saturating_duration_since(Instant::now()));
        bloquear(&servicio.vivos).soltar(pid);
        match resultado {
            None => {
                let _ = fs::remove_file(&parcial);
                return Err(HttpError::new(504, "Preparar la miniatura tardó demasiado."));
            }
            Some(true) if fs::metadata(&parcial).is_ok_and(|m| m.len() > 0) => {
                if renombrar_con_reintentos(&parcial, &o.cache) {
                    podar(dir, TOPE_CACHE);
                    return Ok(());
                }
                let _ = fs::remove_file(&parcial);
                return Err(HttpError::interno("no se pudo guardar la miniatura"));
            }
            Some(_) => drop(fs::remove_file(&parcial)),
        }
    }
    Err(HttpError::new(422, "No se pudo preparar la miniatura de ese archivo."))
}

/// Si la caché pasa de `tope` bytes, borra las miniaturas más viejas hasta bajar de él.
fn podar(dir: &Path, tope: u64) {
    let Ok(lista) = fs::read_dir(dir) else { return };
    let mut fichas: Vec<(SystemTime, u64, PathBuf)> = lista
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "jpg"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = fichas.iter().map(|f| f.1).sum();
    fichas.sort();
    for (_, largo, ruta) in fichas {
        if total <= tope {
            break;
        }
        if fs::remove_file(ruta).is_ok() {
            total -= largo;
        }
    }
}

/// Los argumentos de ffmpeg para un cuadro. El demuxer se impone (`-f`): si ffmpeg lo adivinara por el nombre, uno como
/// «foto%02d.png» se leería como una secuencia y abriría otros archivos. Solo lee archivos (`-protocol_whitelist file`),
/// sin sonido, subtítulos ni datos, nunca agranda, y `entrada` es `None` cuando el archivo llega por la entrada estándar.
fn args_ffmpeg(entrada: Option<&Path>, formato: &str, salida: &Path, ancho: u32, segundo: Option<u32>) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["-hide_banner", "-nostdin", "-y", "-loglevel", "quiet", "-protocol_whitelist", "file,pipe", "-threads", "2", "-f"].map(Into::into).into();
    a.push(formato.into());
    if let Some(s) = segundo {
        a.extend(["-ss".into(), s.to_string().into()]);
    }
    a.extend(["-i".into(), entrada.map_or_else(|| "pipe:0".into(), Into::into), "-frames:v".into(), "1".into(), "-an".into(), "-sn".into(), "-dn".into()]);
    a.extend(["-vf".into(), format!("scale='min({ancho},iw)':-2").into(), "-q:v".into(), "4".into(), "-f".into(), "mjpeg".into(), salida.into()]);
    a
}

/// Espera a `hijo` hasta `limite`: `Some(éxito)` si terminó; si no, lo cierra con sus hijos y da `None`.
fn esperar(hijo: &mut Child, limite: Duration) -> Option<bool> {
    let fin = Instant::now() + limite;
    loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => return Some(estado.success()),
            Ok(None) if Instant::now() < fin => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                programas::cerrar_arbol(hijo);
                return None;
            }
        }
    }
}

/// Los ffmpeg que están corriendo y si Manna ya se cierra, en un solo candado: así no hay un hueco entre «cerrar los vivos»
/// y «lanzar uno más» (un intento que se cierra no debe dar paso a otro).
#[derive(Default)]
pub(super) struct Vivos {
    cerrado: bool,
    pids: HashSet<u32>,
}

impl Vivos {
    /// Apunta un proceso recién lanzado; `false` si Manna ya se cierra (quien lo lanzó debe cerrarlo).
    fn registrar(&mut self, pid: u32) -> bool {
        if self.cerrado {
            return false;
        }
        self.pids.insert(pid);
        true
    }

    fn soltar(&mut self, pid: u32) {
        self.pids.remove(&pid);
    }

    /// Marca el cierre y da los procesos a cerrar.
    fn cerrar(&mut self) -> Vec<u32> {
        self.cerrado = true;
        self.pids.drain().collect()
    }
}

/// Cierra los ffmpeg que siguen vivos (al apagar Manna): no quedan procesos sueltos, ni nacen otros después.
pub(super) fn cerrar(vivos: &Mutex<Vivos>) {
    let pids = bloquear(vivos).cerrar();
    for pid in pids {
        programas::cerrar_arbol_pid(pid);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::azar_hex;
    use std::{fs, path::PathBuf, time::SystemTime};

    fn temporal() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("manna-miniatura-{}", azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn la_clave_cambia_con_la_ruta_el_tamano_la_fecha_y_el_ancho() {
        let a = clave("/x/a.png", 10, 5, 320);
        assert_eq!(a, clave("/x/a.png", 10, 5, 320));
        for otra in [clave("/x/b.png", 10, 5, 320), clave("/x/a.png", 11, 5, 320), clave("/x/a.png", 10, 6, 320), clave("/x/a.png", 10, 5, 640)] {
            assert_ne!(a, otra);
        }
        assert!(a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'), "sirve de nombre de archivo: {a}");
    }

    #[test]
    fn la_cache_borra_las_mas_viejas_al_pasar_el_tope() {
        let dir = temporal();
        let hace = |s: u64| SystemTime::now() - Duration::from_secs(s);
        for (nombre, edad) in [("vieja.jpg", 300), ("media.jpg", 200), ("nueva.jpg", 100)] {
            let f = fs::File::create(dir.join(nombre)).unwrap();
            f.set_len(100).unwrap();
            f.set_modified(hace(edad)).unwrap();
        }
        fs::write(dir.join("notas.txt"), vec![0u8; 500]).unwrap(); // lo que no es una miniatura no cuenta ni se toca
        podar(&dir, 300);
        assert!(dir.join("vieja.jpg").exists() && dir.join("media.jpg").exists() && dir.join("nueva.jpg").exists(), "en el tope no se borra nada");
        podar(&dir, 250);
        assert!(!dir.join("vieja.jpg").exists() && dir.join("media.jpg").exists() && dir.join("nueva.jpg").exists());
        podar(&dir, 100);
        assert!(!dir.join("media.jpg").exists() && dir.join("nueva.jpg").exists());
        assert!(dir.join("notas.txt").exists());
        podar(&dir.join("no-existe"), 0); // sin carpeta no hace nada
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ffmpeg_solo_lee_archivos_y_nunca_agranda() {
        let texto = |v: Vec<OsString>| v.into_iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let video = texto(args_ffmpeg(Some(Path::new("/v/culto.mp4")), "mov", Path::new("/t/a.jpg"), 320, Some(1)));
        let pos = |a: &[String], x: &str| a.iter().position(|t| t == x).unwrap();
        // Las opciones de lectura van antes de la entrada, y la entrada no empieza por «-».
        assert!(pos(&video, "-protocol_whitelist") < pos(&video, "-i") && video[pos(&video, "-protocol_whitelist") + 1] == "file,pipe");
        assert_eq!((video[pos(&video, "-ss") + 1].as_str(), video[pos(&video, "-i") + 1].as_str()), ("1", "/v/culto.mp4"));
        assert!(pos(&video, "-ss") < pos(&video, "-i"));
        assert_eq!(video.last().unwrap(), "/t/a.jpg");
        assert!(video.iter().any(|a| a == "scale='min(320,iw)':-2"), "{video:?}");
        assert!(video.contains(&"-nostdin".to_string()) && video.contains(&"-frames:v".to_string()));
        // El demuxer se fuerza (ffmpeg no adivina por el nombre: «foto%02d.png» abriría otros archivos) y no hay sonido,
        // subtítulos ni datos.
        assert!(pos(&video, "-f") < pos(&video, "-i") && video[pos(&video, "-f") + 1] == "mov", "{video:?}");
        assert!(["-an", "-sn", "-dn", "-threads"].iter().all(|x| video.contains(&x.to_string())));
        // Una imagen se lee por la entrada estándar, del archivo ya abierto y comprobado: no hay ruta que expandir.
        let imagen = texto(args_ffmpeg(None, "png_pipe", Path::new("/t/a.jpg"), 640, None));
        assert!(pos(&imagen, "-f") < pos(&imagen, "-i") && imagen[pos(&imagen, "-f") + 1] == "png_pipe");
        assert_eq!(imagen[pos(&imagen, "-i") + 1], "pipe:0");
        assert!(!imagen.contains(&"-ss".to_string()), "una imagen no se busca en el tiempo");
        assert!(imagen.iter().any(|a| a == "scale='min(640,iw)':-2"));
    }

    #[test]
    fn tras_cerrar_no_se_apunta_ningun_proceso_nuevo() {
        let mut v = Vivos::default();
        assert!(v.registrar(10) && v.registrar(11));
        v.soltar(10);
        assert_eq!(v.cerrar(), [11]);
        assert!(!v.registrar(12), "ya se cierra: el intento siguiente no debe lanzarse");
        assert!(v.cerrar().is_empty());
    }

    #[test]
    fn solo_se_abre_un_archivo_que_no_esta_solo_en_la_nube() {
        assert!(comprobar_origen(true, false).is_ok());
        assert_eq!(comprobar_origen(false, false).unwrap_err().0.as_u16(), 404);
        let nube = comprobar_origen(true, true).unwrap_err();
        assert_eq!(nube.0.as_u16(), 409);
        assert!(nube.1.contains("OneDrive"), "{}", nube.1);
    }

    #[cfg(unix)]
    #[test]
    fn un_programa_que_tarda_mas_del_limite_se_corta() {
        use std::process::{Command, Stdio};
        let lanzar = |s: &str| Command::new("sleep").arg(s).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        assert_eq!(esperar(&mut lanzar("0"), Duration::from_secs(5)), Some(true));
        let t = std::time::Instant::now();
        let mut largo = lanzar("30");
        assert_eq!(esperar(&mut largo, Duration::from_millis(300)), None);
        assert!(t.elapsed() < Duration::from_secs(5));
        assert!(largo.try_wait().unwrap().is_some(), "el proceso no quedó vivo");
        let mut malo = Command::new("false").spawn().unwrap();
        assert_eq!(esperar(&mut malo, Duration::from_secs(5)), Some(false));
    }
}
