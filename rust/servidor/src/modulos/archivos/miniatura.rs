//! Miniaturas hechas en el equipo (E8, parte 3): `GET /api/archivos/miniatura?lugar=&ruta=&ancho=`. Una imagen JPEG
//! pequeña de una imagen o de un video (un cuadro hacia el segundo 1), con ffmpeg y solo de lo que el explorador deja ver.
use super::{archivos, en_la_nube, ocultas, partes, resolver_entrada, solo_ventana, tipo_de, RUTA_MALA, SIN_ARCHIVO};
use crate::{
    azar_hex,
    http::{Ctx, HttpError},
    modulos::{
        imagenes::info_imagen,
        medios::{clips::reconocer, conversion::esta_sonando, vista_previa::clave_vista_previa},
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
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Child,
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

/// Lo que se sabe de un archivo ya comprobado: dónde está de verdad, si es un video y dónde queda su miniatura.
struct Origen {
    real: PathBuf,
    video: bool,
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
    if let Some(r) = de_la_cache(&origen) {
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
    let _turno = servicio.miniaturas.acquire().await.map_err(HttpError::interno)?;
    // Otra petición igual pudo hacerla mientras esperaba el turno.
    if let Some(r) = de_la_cache(&origen) {
        return Ok(r);
    }
    let app_genera = app.clone();
    let hecha = tokio::task::spawn_blocking(move || generar(&app_genera, &origen, LIMITE).map(|()| origen)).await.map_err(HttpError::interno)??;
    de_la_cache(&hecha).ok_or_else(|| HttpError::interno("la miniatura no quedó en la caché"))
}

fn de_la_cache(o: &Origen) -> Option<Response> {
    let bytes = fs::read(&o.cache).ok()?;
    Some(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, no-cache")], bytes).into_response())
}

/// Las mismas reglas que listar, y además: un archivo de verdad (no una tubería), que no esté solo en la nube, y que por su
/// contenido (no por su nombre) sea una imagen o un video. Lo que ffmpeg abre es siempre una ruta absoluta ya resuelta.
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
    // 1 MB como en una subida: las fotos de cámara llevan metadatos grandes antes de sus medidas.
    let mut cabecera = Vec::new();
    fs::File::open(&real).and_then(|f| f.take(1 << 20).read_to_end(&mut cabecera)).map_err(|_| HttpError::new(404, SIN_ARCHIVO))?;
    if video {
        if !matches!(reconocer(&cabecera), Some((_, "video"))) {
            return Err(HttpError::new(415, NO_CONOCIDO));
        }
    } else {
        let (_, ancho_img, alto_img) = info_imagen(&cabecera).ok_or_else(|| HttpError::new(415, NO_CONOCIDO))?;
        if u64::from(ancho_img) * u64::from(alto_img) > MAX_PUNTOS {
            return Err(HttpError::new(413, "Esa imagen es demasiado grande para hacerle miniatura."));
        }
    }
    let modificado = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    let cache = app.datos.join("tmp").join("miniaturas").join(format!("{}.jpg", clave(&real.to_string_lossy(), meta.len(), modificado, ancho)));
    Ok(Origen { real, video, ancho, cache })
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

/// Hace la miniatura con ffmpeg a baja prioridad y la deja en la caché; `limite` es el total, con los reintentos.
fn generar(app: &App, o: &Origen, limite: Duration) -> Result<(), HttpError> {
    let dir = o.cache.parent().ok_or_else(|| HttpError::interno("sin carpeta de caché"))?;
    fs::create_dir_all(dir).map_err(HttpError::interno)?;
    // Windows da las rutas con `\\?\C:\…`; ffmpeg las lee mejor sin ese prefijo.
    let entrada = match o.real.to_str().and_then(|t| t.strip_prefix(r"\\?\")) {
        Some(sin) if sin.as_bytes().get(1) == Some(&b':') => PathBuf::from(sin),
        _ => o.real.clone(),
    };
    let fin = Instant::now() + limite;
    // Un video que dura menos de un segundo no da cuadro hacia el segundo 1: se repite con el primero.
    let intentos: &[Option<u32>] = if o.video { &[Some(1), Some(0)] } else { &[None] };
    for segundo in intentos {
        let parcial = o.cache.with_extension(format!("{}.parcial", azar_hex(4)));
        let mut hijo = app.programas.lanzar_baja_prioridad("ffmpeg", None, args_ffmpeg(&entrada, &parcial, o.ancho, *segundo))?;
        match esperar(&mut hijo, fin.saturating_duration_since(Instant::now())) {
            None => {
                let _ = fs::remove_file(&parcial);
                return Err(HttpError::new(504, "Preparar la miniatura tardó demasiado."));
            }
            Some(true) if fs::metadata(&parcial).is_ok_and(|m| m.len() > 0) => {
                fs::rename(&parcial, &o.cache).map_err(HttpError::interno)?;
                podar(dir, TOPE_CACHE);
                return Ok(());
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

/// Los argumentos de ffmpeg para un cuadro: solo lee archivos (`-protocol_whitelist file`: una lista de reproducción
/// disfrazada no lo manda a otros archivos ni a la red), nunca se agranda, y `segundo` es el del video (`None` en una imagen).
fn args_ffmpeg(entrada: &Path, salida: &Path, ancho: u32, segundo: Option<u32>) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["-hide_banner", "-nostdin", "-y", "-loglevel", "quiet", "-protocol_whitelist", "file"].map(Into::into).into();
    if let Some(s) = segundo {
        a.extend(["-ss".into(), s.to_string().into()]);
    }
    a.extend(["-i".into(), entrada.into(), "-frames:v".into(), "1".into(), "-vf".into(), format!("scale='min({ancho},iw)':-2").into()]);
    a.extend(["-q:v".into(), "4".into(), "-f".into(), "mjpeg".into(), salida.into()]);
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
        let video = texto(args_ffmpeg(Path::new("/v/culto.mp4"), Path::new("/t/a.jpg"), 320, Some(1)));
        let pos = |a: &[String], x: &str| a.iter().position(|t| t == x).unwrap();
        // Las opciones de lectura van antes de la entrada, y la entrada no empieza por «-».
        assert!(pos(&video, "-protocol_whitelist") < pos(&video, "-i") && video[pos(&video, "-protocol_whitelist") + 1] == "file");
        assert_eq!((video[pos(&video, "-ss") + 1].as_str(), video[pos(&video, "-i") + 1].as_str()), ("1", "/v/culto.mp4"));
        assert!(pos(&video, "-ss") < pos(&video, "-i"));
        assert_eq!(video.last().unwrap(), "/t/a.jpg");
        assert!(video.iter().any(|a| a == "scale='min(320,iw)':-2"), "{video:?}");
        assert!(video.contains(&"-nostdin".to_string()) && video.contains(&"-frames:v".to_string()));
        let imagen = texto(args_ffmpeg(Path::new("/v/a.png"), Path::new("/t/a.jpg"), 640, None));
        assert!(!imagen.contains(&"-ss".to_string()), "una imagen no se busca en el tiempo");
        assert!(imagen.iter().any(|a| a == "scale='min(640,iw)':-2"));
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
