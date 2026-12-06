//! Lógica pura de videos y audios de Medios (`server/modules/media/clips.js` y `library.js`).

use super::imagenes::{marca_ms, ruta_relativa_segura};
use crate::{usuarios::limpiar_nombre, verdadero};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::{json as valor, Value};
use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

pub const VIDEO_EXTENSIONES: [&str; 14] = [
    ".mp4", ".m4v", ".mov", ".webm", ".mkv", ".avi", ".mpg", ".mpeg", ".wmv", ".flv", ".3gp",
    ".ts", ".mts", ".m2ts",
];
pub const AUDIO_EXTENSIONES: [&str; 12] = [
    ".mp3", ".m4a", ".aac", ".wav", ".ogg", ".oga", ".opus", ".flac", ".wma", ".aif", ".aiff",
    ".amr",
];
pub const SUBTITULO_EXTENSIONES: [&str; 2] = [".vtt", ".srt"];
const REPRODUCE_TAL_CUAL: [&str; 12] = [
    ".mp4", ".m4v", ".mov", ".webm", ".mp3", ".m4a", ".aac", ".wav", ".ogg", ".oga", ".opus",
    ".flac",
];

pub const LIMITE_VIDEO: u64 = 8 * 1024 * 1024 * 1024;
pub const LIMITE_AUDIO: u64 = 1024 * 1024 * 1024;
pub const LIMITE_SUBTITULO: usize = 2 * 1024 * 1024;
pub const MAX_DURACION: f64 = 24.0 * 3600.0;
const ANCHO_MAX: u32 = 1920;

pub const NO_EXISTE_CLIP: &str = "Ese archivo ya no está en la biblioteca.";
pub const ERROR_EXT_NO_RECONOCIDA: &str = "Manna no reconoce ese tipo de archivo. Sube un video (MP4, MOV, AVI…) o un audio (MP3, M4A, WAV…).";
pub const ERROR_NECESITA_FFMPEG: &str = "Este formato hay que convertirlo, y para eso hace falta ffmpeg en el equipo principal.";
pub const ERROR_SUBTITULOS_SOLO_VIDEO: &str = "Los subtítulos son para los videos.";
pub const ERROR_SUBTITULOS_FORMATO: &str = "Ese archivo no tiene subtítulos que Manna entienda. Usa un archivo .srt o .vtt.";
pub const ERROR_ORIGINAL_LOCAL: &str = "Eso solo lo puede decir el equipo principal.";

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

pub fn codificar_url(texto: &str) -> String {
    utf8_percent_encode(texto, COMPONENTE_URL).to_string()
}

pub fn etiqueta_clip(kind: &str) -> &'static str {
    match kind {
        "audio" => "Audio",
        "youtube" => "YouTube",
        _ => "Video",
    }
}

pub fn carpeta_clip(kind: &str) -> &'static str {
    match kind {
        "audio" => "audios",
        "youtube" => "youtube",
        _ => "videos",
    }
}

pub fn es_visual(clip: &Value) -> bool {
    clip["kind"] != "audio"
}

pub fn forma_de(clip: &Value) -> &'static str {
    if es_visual(clip) { "video" } else { "audio" }
}

pub fn extension_de(nombre: &str) -> String {
    let Some(punto) = nombre.rfind('.') else {
        return String::new();
    };
    let resto = &nombre[punto + 1..];
    if resto.is_empty() || !resto.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return String::new();
    }
    nombre[punto..].to_ascii_lowercase()
}

pub fn tipo_clip(nombre: &str) -> Option<&'static str> {
    let ext = extension_de(nombre);
    if VIDEO_EXTENSIONES.contains(&ext.as_str()) {
        return Some("video");
    }
    if AUDIO_EXTENSIONES.contains(&ext.as_str()) {
        return Some("audio");
    }
    None
}

pub fn reproduce_tal_cual(ext: &str) -> bool {
    REPRODUCE_TAL_CUAL.contains(&ext.to_ascii_lowercase().as_str())
}

/// Un video o un audio reconocido por sus primeros bytes, como `(extensión, kind)`: lo que se importa de este equipo no
/// trae una extensión de fiar. ffmpeg (o, sin él, la extensión) decide después si se reproduce.
pub fn reconocer(b: &[u8]) -> Option<(&'static str, &'static str)> {
    let en = |i: usize, m: &[u8]| b.get(i..i + m.len()) == Some(m);
    Some(match () {
        _ if en(4, b"ftyp") => match b.get(8..12) {
            Some(b"M4A ") | Some(b"M4B ") => (".m4a", "audio"),
            Some(b"qt  ") => (".mov", "video"),
            Some(m) if m.starts_with(b"3g") => (".3gp", "video"),
            _ => (".mp4", "video"),
        },
        _ if en(0, &[0x1a, 0x45, 0xdf, 0xa3]) => {
            if b[..b.len().min(64)].windows(4).any(|w| w == b"webm") { (".webm", "video") } else { (".mkv", "video") }
        }
        _ if en(0, b"RIFF") && en(8, b"WAVE") => (".wav", "audio"),
        _ if en(0, b"RIFF") && en(8, b"AVI ") => (".avi", "video"),
        _ if en(0, b"FORM") && (en(8, b"AIFF") || en(8, b"AIFC")) => (".aiff", "audio"),
        _ if en(0, b"OggS") => (".ogg", "audio"),
        _ if en(0, b"fLaC") => (".flac", "audio"),
        _ if en(0, b"ID3") => (".mp3", "audio"),
        _ if en(0, b"FLV") => (".flv", "video"),
        _ if en(0, &[0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11]) => (".wmv", "video"),
        _ if en(0, &[0, 0, 1, 0xba]) => (".mpg", "video"),
        _ if b.first() == Some(&0x47) && b.get(188) == Some(&0x47) => (".ts", "video"),
        // ADTS (AAC) y luego MPEG audio: los dos empiezan con 11 bits a uno; en AAC la capa es 00.
        _ if b.len() > 1 && b[0] == 0xff && b[1] & 0xf6 == 0xf0 => (".aac", "audio"),
        _ if b.len() > 1 && b[0] == 0xff && b[1] & 0xe0 == 0xe0 => (".mp3", "audio"),
        _ => return None,
    })
}

/// Valida la extensión recibida en la petición (`/api/media/clips?ext=...`) para que nunca escape su carpeta.
pub fn validar_extension_subida(ext: &str) -> Option<(String, &'static str)> {
    let baja = ext.to_ascii_lowercase();
    let cuerpo = baja.strip_prefix('.')?;
    if !(2..=5).contains(&cuerpo.len()) || !cuerpo.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return None;
    }
    let kind = tipo_clip(&format!("x{baja}"))?;
    Some((baja, kind))
}

pub fn quitar_extension(nombre: &str) -> &str {
    match nombre.rfind('.') {
        Some(pos) if pos + 1 < nombre.len() => &nombre[..pos],
        _ => nombre,
    }
}

pub fn nombre_desde_archivo(nombre: &str) -> String {
    let base = quitar_extension(nombre).replace('_', " ");
    let limpio = limpiar_nombre(&valor!(base), 80);
    if limpio.is_empty() { "Sin nombre".into() } else { limpio }
}

/// SHA-1 en minúsculas para conservar los mismos identificadores que Manna web.
pub fn sha1_hex(datos: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, datos).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Identificador estable de un archivo de `Contenido/Medios`, igual que Manna web (`c` + 11 hex de SHA-1).
pub fn id_archivo_carpeta(nombre: &str) -> String {
    let huella = sha1_hex(nombre.as_bytes());
    format!("c{}", &huella[..11])
}

/// Resuelve un nombre suelto dentro de `Contenido/Medios` sin permitir subcarpetas ni salidas.
pub fn ruta_archivo_carpeta(base: &Path, nombre: &str) -> Option<PathBuf> {
    if nombre.contains('/') || nombre.contains('\\') {
        return None;
    }
    ruta_relativa_segura(base, nombre)
}

/// Archivos generados por Manna dentro de `data/media/` a partir de un video o audio (nunca el archivo original).
pub fn archivos_derivados_clip(clip: &Value) -> Vec<String> {
    let mut lista = Vec::new();
    for clave in ["converted", "poster", "subtitles"] {
        if let Some(rel) = clip[clave].as_str().filter(|s| !s.is_empty()) {
            lista.push(rel.to_string());
        }
    }
    for pista in clip["tracks"].as_array().into_iter().flatten() {
        if let Some(rel) = pista["file"].as_str().filter(|s| !s.is_empty()) {
            lista.push(rel.to_string());
        }
    }
    lista
}

/// Archivos dentro de `data/media/` que se borran al quitar un clip (los de `Contenido/Medios` no borran su original).
pub fn archivos_a_borrar_clip(clip: &Value) -> Vec<String> {
    let mut lista = archivos_derivados_clip(clip);
    if clip["source"] != "folder" {
        if let Some(rel) = clip["file"].as_str().filter(|s| !s.is_empty()) {
            lista.push(rel.to_string());
        }
    }
    lista
}

pub fn url_fuente(clip: &Value) -> String {
    let archivo = clip["file"].as_str().unwrap_or("");
    if clip["source"] == "folder" {
        format!("/medios/{}", codificar_url(archivo))
    } else {
        format!("/media/{archivo}")
    }
}

pub fn url_de_clip(clip: &Value) -> Option<String> {
    if clip["status"] != "ready" {
        return None;
    }
    match clip["converted"].as_str().filter(|s| !s.is_empty()) {
        Some(c) => Some(format!("/media/{c}")),
        None => Some(url_fuente(clip)),
    }
}

pub fn url_local_clip(clip: &Value) -> Option<String> {
    if !verdadero(&clip["direct"]) && clip["original"] == true {
        Some(url_fuente(clip))
    } else {
        None
    }
}

pub fn es_usable(clip: &Value) -> bool {
    clip["status"] == "ready" || url_local_clip(clip).is_some()
}

pub fn sellado(archivo: Option<&str>, en: &Value) -> Option<String> {
    let rel = archivo.filter(|s| !s.is_empty())?;
    Some(format!("/media/{rel}?v={}", marca_ms(en)))
}

pub fn subtitulos_de(clip: &Value) -> Vec<Value> {
    let mut lista = Vec::new();
    if let Some(url) = sellado(clip["subtitles"].as_str(), &clip["subtitlesAt"]) {
        lista.push(valor!({ "lang": "sub", "label": "Subtítulos", "url": url }));
    }
    for pista in clip["tracks"].as_array().into_iter().flatten() {
        if let Some(url) = sellado(pista["file"].as_str(), &clip["added"]) {
            lista.push(valor!({ "lang": pista["lang"], "label": pista["label"], "url": url }));
        }
    }
    lista
}

pub fn duracion_de(clip: &Value) -> Option<f64> {
    clip["duration"].as_f64().filter(|d| d.is_finite())
}

pub fn vista_clip(clip: &Value) -> Value {
    let subs = subtitulos_de(clip);
    let original = if verdadero(&clip["direct"]) || clip["original"] == "no" {
        Value::Null
    } else {
        let playable = if clip["original"].is_boolean() {
            clip["original"].clone()
        } else {
            Value::Null
        };
        let by = if verdadero(&clip["originalBy"]) {
            clip["originalBy"].clone()
        } else {
            Value::Null
        };
        valor!({ "url": url_fuente(clip), "playable": playable, "by": by })
    };
    let error = if verdadero(&clip["error"]) {
        clip["error"].clone()
    } else {
        Value::Null
    };
    let mut out = valor!({
        "id": clip["id"],
        "kind": clip["kind"],
        "name": clip["name"],
        "source": clip["source"],
        "url": url_de_clip(clip),
        "poster": sellado(clip["poster"].as_str(), &clip["posterAt"]),
        "duration": duracion_de(clip),
        "width": marca_ms(&clip["width"]),
        "height": marca_ms(&clip["height"]),
        "bytes": marca_ms(&clip["bytes"]),
        "added": clip["added"],
        "status": clip["status"],
        "error": error,
        "subtitles": !subs.is_empty(),
        "converted": verdadero(&clip["converted"]),
    });
    if verdadero(&clip["atChurch"]) {
        out["atChurch"] = valor!(true);
    }
    out["usable"] = valor!(es_usable(clip));
    out["original"] = original;
    out
}

/// Elige qué subtítulos se muestran en vivo: `false` o el `lang` de una pista disponible.
pub fn elegir_subtitulos(querido: Option<&Value>, item: &Value, ahora: &Value) -> Value {
    let Some(q) = querido else {
        return if verdadero(ahora) { ahora.clone() } else { valor!(false) };
    };
    let lista = item["subtitles"].as_array();
    if *q == Value::Bool(true) {
        return lista
            .and_then(|l| l.first())
            .and_then(|t| t["lang"].as_str())
            .map_or(valor!(false), |lang| valor!(lang));
    }
    if let Some(lang) = q.as_str() {
        if lista.is_some_and(|l| l.iter().any(|t| t["lang"].as_str() == Some(lang))) {
            return valor!(lang);
        }
    }
    valor!(false)
}

/// `"3:42"`, `"1:02:05"`, para el subtítulo de un video o audio en el orden del culto.
pub fn reloj_texto(segundos: Option<f64>) -> String {
    let Some(sec) = segundos.filter(|s| s.is_finite() && *s > 0.0) else {
        return String::new();
    };
    let s = sec.round() as u64;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let r = s % 60;
    if h > 0 { format!("{h}:{m:02}:{r:02}") } else { format!("{m}:{r:02}") }
}

/// Convierte subtítulos `.srt` a `.vtt`; un `.vtt` se devuelve tal cual.
pub fn a_vtt(texto: &str) -> String {
    let sin_bom = texto.strip_prefix('\u{FEFF}').unwrap_or(texto);
    let normalizado = sin_bom.replace("\r\n", "\n").replace('\r', "\n");
    let limpio = normalizado.trim();
    if limpio.starts_with("WEBVTT") {
        return format!("{limpio}\n");
    }
    let mut bloques: Vec<String> = Vec::new();
    let mut actual: Vec<&str> = Vec::new();
    for linea in limpio.split('\n') {
        if linea.is_empty() {
            if !actual.is_empty() {
                bloques.push(actual.join("\n"));
                actual.clear();
            }
        } else {
            actual.push(linea);
        }
    }
    if !actual.is_empty() {
        bloques.push(actual.join("\n"));
    }
    let mut pistas = Vec::new();
    for bloque in bloques {
        let mut lineas: Vec<&str> = bloque.split('\n').collect();
        // La primera línea de cada bloque de un .srt es su número: sobra.
        if lineas.len() > 1
            && !lineas[0].trim().is_empty()
            && lineas[0].trim().bytes().all(|b| b.is_ascii_digit())
        {
            lineas.remove(0);
        }
        if lineas.first().is_none_or(|l| !l.contains("-->")) {
            continue;
        }
        let primera = reemplazar_comas_tiempo(lineas[0]);
        if lineas.len() == 1 {
            pistas.push(primera);
        } else {
            pistas.push(format!("{primera}\n{}", lineas[1..].join("\n")));
        }
    }
    format!("WEBVTT\n\n{}\n", pistas.join("\n\n"))
}

fn reemplazar_comas_tiempo(linea: &str) -> String {
    let mut bytes = linea.as_bytes().to_vec();
    let mut i = 0;
    while i + 12 <= bytes.len() {
        let ok = bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2] == b':'
            && bytes[i + 3].is_ascii_digit()
            && bytes[i + 4].is_ascii_digit()
            && bytes[i + 5] == b':'
            && bytes[i + 6].is_ascii_digit()
            && bytes[i + 7].is_ascii_digit()
            && bytes[i + 8] == b','
            && bytes[i + 9].is_ascii_digit()
            && bytes[i + 10].is_ascii_digit()
            && bytes[i + 11].is_ascii_digit();
        if ok {
            bytes[i + 8] = b'.';
            i += 12;
        } else {
            i += 1;
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| linea.to_string())
}

/// Lee por dónde va ffmpeg (en segundos) a partir de su salida de `-progress pipe:1`.
pub fn leer_progreso(trozo: &str) -> Option<f64> {
    let mut resto = trozo;
    let mut ultimo = None;
    while let Some(pos) = resto.find("out_time_") {
        let tras = &resto[pos + "out_time_".len()..];
        if let Some(digitos) = tras.strip_prefix("us=").or_else(|| tras.strip_prefix("ms=")) {
            let fin = digitos.bytes().take_while(u8::is_ascii_digit).count();
            if fin > 0 {
                if let Ok(v) = digitos[..fin].parse::<f64>() {
                    if v.is_finite() {
                        ultimo = Some(v / 1_000_000.0);
                    }
                }
            }
        }
        resto = tras;
    }
    ultimo
}

/// Comprueba una palabra completa (como `\bpalabra\b` en JavaScript).
pub fn contiene_palabra(texto: &str, palabra: &str) -> bool {
    texto
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|t| t == palabra)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoSondeo {
    pub codec: String,
    pub ancho: u32,
    pub alto: u32,
    pub pix_fmt: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSondeo {
    pub codec: String,
    pub canales: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InfoSondeo {
    pub contenedor: String,
    pub duracion: Option<f64>,
    pub video: Option<VideoSondeo>,
    pub audio: Option<AudioSondeo>,
}

fn numero_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|f| f.is_finite())
}

fn entero_u32(v: &Value) -> u32 {
    numero_f64(v)
        .filter(|&f| f >= 0.0 && f <= f64::from(u32::MAX))
        .map_or(0, |f| f as u32)
}

/// Interpreta la salida JSON de ffprobe (`-show_format -show_streams`). `None` si no hay imagen ni sonido.
pub fn leer_sondeo(texto: &str) -> Option<InfoSondeo> {
    let data: Value = serde_json::from_str(texto).ok()?;
    let pistas = data["streams"].as_array()?;
    // Las carátulas de un mp3 vienen como video de un solo cuadro: no cuentan.
    let v = pistas
        .iter()
        .find(|s| s["codec_type"] == "video" && !verdadero(&s["disposition"]["attached_pic"]));
    let a = pistas.iter().find(|s| s["codec_type"] == "audio");
    if v.is_none() && a.is_none() {
        return None;
    }
    let duracion = numero_f64(&data["format"]["duration"])
        .or_else(|| v.and_then(|s| numero_f64(&s["duration"])))
        .or_else(|| a.and_then(|s| numero_f64(&s["duration"])))
        .filter(|&d| d > 0.0)
        .map(|d| (d * 1000.0).round() / 1000.0);
    Some(InfoSondeo {
        contenedor: data["format"]["format_name"].as_str().unwrap_or("").to_ascii_lowercase(),
        duracion,
        video: v.map(|s| VideoSondeo {
            codec: s["codec_name"].as_str().unwrap_or("").to_ascii_lowercase(),
            ancho: entero_u32(&s["width"]),
            alto: entero_u32(&s["height"]),
            pix_fmt: s["pix_fmt"].as_str().unwrap_or("").to_ascii_lowercase(),
        }),
        audio: a.map(|s| AudioSondeo {
            codec: s["codec_name"].as_str().unwrap_or("").to_ascii_lowercase(),
            canales: entero_u32(&s["channels"]),
        }),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionPlan {
    Directo,
    Remux,
    Transcodificar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoPista {
    Copiar,
    Codificar,
    VistaPrevia,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub accion: AccionPlan,
    pub video: Option<ModoPista>,
    pub audio: Option<ModoPista>,
}

fn audio_en_mp4(codec: &str) -> bool {
    matches!(codec, "aac" | "mp3")
}

/// Si el equipo principal puede intentar reproducir el original (solo si el sonido es entendible).
pub fn puede_original(info: &InfoSondeo, forma: &str) -> bool {
    forma == "video"
        && info.video.is_some()
        && info.audio.as_ref().is_none_or(|a| audio_en_mp4(&a.codec))
}

/// Decide si el archivo sirve directo, solo cambia de contenedor o requiere recodificarlo.
pub fn plan_para(info: &InfoSondeo, forma: &str) -> Plan {
    if forma == "audio" {
        let codec = info.audio.as_ref().map_or("", |a| a.codec.as_str());
        let familia = if codec.starts_with("pcm_") { "pcm" } else { codec };
        let bien = info.video.is_none()
            && match familia {
                "mp3" => contiene_palabra(&info.contenedor, "mp3"),
                "aac" => ["mp4", "mov", "m4a", "aac"].iter().any(|w| contiene_palabra(&info.contenedor, w)),
                "vorbis" => contiene_palabra(&info.contenedor, "ogg"),
                "opus" => ["ogg", "webm"].iter().any(|w| contiene_palabra(&info.contenedor, w)),
                "flac" => contiene_palabra(&info.contenedor, "flac"),
                "pcm" => contiene_palabra(&info.contenedor, "wav"),
                _ => false,
            };
        return if bien {
            Plan { accion: AccionPlan::Directo, video: None, audio: Some(ModoPista::Copiar) }
        } else {
            Plan { accion: AccionPlan::Transcodificar, video: None, audio: Some(ModoPista::Codificar) }
        };
    }
    let video_bien = info.video.as_ref().is_some_and(|v| {
        v.codec == "h264"
            && matches!(v.pix_fmt.as_str(), "yuv420p" | "yuvj420p")
            && v.ancho <= 4096
    });
    let audio_bien = info.audio.as_ref().is_none_or(|a| audio_en_mp4(&a.codec));
    let mp4_familia = ["mp4", "mov", "m4v", "m4a"].iter().any(|w| contiene_palabra(&info.contenedor, w));
    if video_bien && audio_bien && mp4_familia {
        return Plan {
            accion: AccionPlan::Directo,
            video: Some(ModoPista::Copiar),
            audio: info.audio.as_ref().map(|_| ModoPista::Copiar),
        };
    }
    if video_bien {
        return Plan {
            accion: AccionPlan::Remux,
            video: Some(ModoPista::Copiar),
            audio: info.audio.as_ref().map(|_| if audio_bien { ModoPista::Copiar } else { ModoPista::Codificar }),
        };
    }
    Plan {
        accion: AccionPlan::Transcodificar,
        video: Some(ModoPista::Codificar),
        audio: info.audio.as_ref().map(|_| ModoPista::Codificar),
    }
}

/// Orden en que se prueban los codificadores de video según el sistema; `libx264` va siempre al final.
pub fn codificadores_para(plataforma: &str, listado: &str) -> Vec<&'static str> {
    let buscados: &[&str] = match plataforma {
        "macos" | "darwin" => &["h264_videotoolbox"],
        "windows" | "win32" => &["h264_nvenc", "h264_qsv", "h264_amf"],
        _ => &[],
    };
    let mut salida: Vec<&'static str> = buscados
        .iter()
        .copied()
        .filter(|nombre| contiene_palabra(listado, nombre))
        .collect();
    salida.push("libx264");
    salida
}

/// Prueba cada codificador primero leyendo con aceleración por gráfica y después por programa.
pub fn intentos_para(codificadores: &[&'static str]) -> Vec<(&'static str, bool)> {
    let mut intentos = Vec::with_capacity(codificadores.len() * 2);
    for &codificador in codificadores {
        intentos.push((codificador, true));
        intentos.push((codificador, false));
    }
    intentos
}

pub struct OpcionesFfmpeg<'a> {
    pub entrada: &'a OsStr,
    pub salida: &'a OsStr,
    pub forma: &'a str,
    pub codificador: &'a str,
    pub ancho: u32,
    pub hwaccel: bool,
}

fn banderas_codificador(codificador: &str) -> &'static [&'static str] {
    match codificador {
        "h264_videotoolbox" => &["-c:v", "h264_videotoolbox", "-b:v", "6M", "-maxrate", "9M", "-bufsize", "12M"],
        "h264_nvenc" => &["-c:v", "h264_nvenc", "-preset", "p4", "-b:v", "6M", "-maxrate", "9M", "-bufsize", "12M"],
        "h264_qsv" => &["-c:v", "h264_qsv", "-b:v", "6M", "-maxrate", "9M", "-bufsize", "12M"],
        "h264_amf" => &["-c:v", "h264_amf", "-b:v", "6M", "-maxrate", "9M", "-bufsize", "12M"],
        _ => &["-c:v", "libx264", "-preset", "veryfast", "-crf", "21"],
    }
}

/// Argumentos para ffmpeg como lista segura (nunca texto interpretado por una consola).
pub fn args_ffmpeg(plan: Plan, op: &OpcionesFfmpeg<'_>) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-progress", "pipe:1", "-nostats",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    if op.hwaccel && op.forma != "audio" && plan.video == Some(ModoPista::Codificar) {
        args.push("-hwaccel".into());
        args.push("auto".into());
    }
    args.push("-i".into());
    args.push(op.entrada.to_os_string());
    if op.forma == "audio" {
        args.extend(["-vn", "-c:a", "aac", "-b:a", "192k", "-f", "mp4"].into_iter().map(OsString::from));
        args.push(op.salida.to_os_string());
        return args;
    }
    if plan.video == Some(ModoPista::VistaPrevia) {
        args.extend(
            [
                "-map", "0:v:0", "-an", "-sn", "-dn", "-c:v", "libx264", "-preset", "veryfast",
                "-crf", "30", "-maxrate", "800k", "-bufsize", "1600k", "-pix_fmt", "yuv420p",
                "-vf", "scale=-2:'min(360,ih)'", "-r", "24", "-movflags", "+faststart", "-f", "mp4",
            ]
            .into_iter()
            .map(OsString::from),
        );
        args.push(op.salida.to_os_string());
        return args;
    }
    args.extend(["-map", "0:v:0", "-map", "0:a:0?", "-sn", "-dn"].into_iter().map(OsString::from));
    if plan.video == Some(ModoPista::Copiar) {
        args.extend(["-c:v", "copy"].into_iter().map(OsString::from));
    } else {
        args.extend(banderas_codificador(op.codificador).iter().map(OsString::from));
        args.extend(["-pix_fmt", "yuv420p"].into_iter().map(OsString::from));
        let filtro = if op.ancho > ANCHO_MAX {
            format!("scale={ANCHO_MAX}:-2")
        } else {
            "scale=trunc(iw/2)*2:trunc(ih/2)*2".into()
        };
        args.push("-vf".into());
        args.push(filtro.into());
    }
    match plan.audio {
        Some(ModoPista::Copiar) => args.extend(["-c:a", "copy"].into_iter().map(OsString::from)),
        Some(ModoPista::Codificar) => args.extend(["-c:a", "aac", "-b:a", "192k", "-ac", "2"].into_iter().map(OsString::from)),
        _ => {}
    }
    args.extend(["-movflags", "+faststart", "-f", "mp4"].into_iter().map(OsString::from));
    args.push(op.salida.to_os_string());
    args
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_avance_de_ffmpeg() {
        assert_eq!(leer_progreso("frame=10\nout_time_us=1500000\n"), Some(1.5));
        assert_eq!(leer_progreso("out_time_ms=2000000\nout_time_us=4250000\n"), Some(4.25));
        assert_eq!(leer_progreso("out_time_us=N/A\nprogress=continue\n"), None);
        assert_eq!(leer_progreso("out_time_us=-577014\n"), None);
        assert_eq!(leer_progreso("sin marcas"), None);
    }

    #[test]
    fn que_archivos_borra_quitar_un_video() {
        let subido = valor!({
            "id": "a1b2c3d4e5f6",
            "source": "upload",
            "file": "videos/a1b2c3d4e5f6.mkv",
            "converted": "convertidos/a1b2c3d4e5f6.mp4",
            "poster": "miniaturas/a1b2c3d4e5f6.jpg",
            "subtitles": "subtitulos/a1b2c3d4e5f6.vtt",
            "tracks": [
                { "lang": "es", "label": "Español", "file": "subtitulos/a1b2c3d4e5f6.es.vtt" }
            ]
        });
        assert_eq!(
            archivos_a_borrar_clip(&subido),
            vec![
                "convertidos/a1b2c3d4e5f6.mp4",
                "miniaturas/a1b2c3d4e5f6.jpg",
                "subtitulos/a1b2c3d4e5f6.vtt",
                "subtitulos/a1b2c3d4e5f6.es.vtt",
                "videos/a1b2c3d4e5f6.mkv",
            ]
        );
        // Un video de Contenido/Medios nunca incluye su archivo original al borrar derivados.
        let carpeta = valor!({
            "id": "c0123456789a",
            "source": "folder",
            "file": "anuncio.mkv",
            "converted": "convertidos/c0123456789a.mp4",
            "poster": "miniaturas/c0123456789a.jpg",
            "subtitles": null
        });
        assert_eq!(
            archivos_a_borrar_clip(&carpeta),
            vec!["convertidos/c0123456789a.mp4", "miniaturas/c0123456789a.jpg"]
        );
    }

    #[test]
    fn nombre_y_extension_nunca_salen_de_su_carpeta() {
        assert_eq!(validar_extension_subida(".MP4"), Some((".mp4".into(), "video")));
        assert_eq!(validar_extension_subida(".mp3"), Some((".mp3".into(), "audio")));
        assert_eq!(validar_extension_subida(".txt"), None);
        assert_eq!(validar_extension_subida("../.mp4"), None);
        assert_eq!(validar_extension_subida(".mp4/../../x"), None);
        assert_eq!(validar_extension_subida(".mp4\\x"), None);
        assert_eq!(validar_extension_subida(".mp4\0"), None);
        assert_eq!(validar_extension_subida("mp4"), None);
        assert_eq!(validar_extension_subida(".abcdef"), None);

        let base = Path::new("/tmp/manna-contenido-medios");
        assert_eq!(ruta_archivo_carpeta(base, "anuncio.mp4"), Some(base.join("anuncio.mp4")));
        assert_eq!(ruta_archivo_carpeta(base, "../secreto.mp4"), None);
        assert_eq!(ruta_archivo_carpeta(base, "sub/video.mp4"), None);
        assert_eq!(ruta_archivo_carpeta(base, "sub\\video.mp4"), None);
        assert_eq!(ruta_archivo_carpeta(base, ".."), None);
        assert_eq!(ruta_archivo_carpeta(base, "a\0b.mp4"), None);
    }

    #[test]
    fn sha1_coincide_con_rfc3174() {
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(id_archivo_carpeta("abc"), "ca9993e36470");
    }

    #[test]
    fn convierte_srt_a_vtt_y_sondea_plan() {
        let srt = "\u{FEFF}1\r\n00:00:01,000 --> 00:00:03,500\r\nHola iglesia\r\n\r\n2\r\n00:00:04,000 --> 00:00:06,250\r\nBienvenidos\r\n";
        assert_eq!(
            a_vtt(srt),
            "WEBVTT\n\n00:00:01.000 --> 00:00:03.500\nHola iglesia\n\n00:00:04.000 --> 00:00:06.250\nBienvenidos\n"
        );
        assert_eq!(a_vtt("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOk"), "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOk\n");
        assert!(!a_vtt("texto sin tiempos").contains("-->"));

        let sondeo = leer_sondeo(r#"{"format":{"format_name":"matroska,webm","duration":"65.4"},"streams":[{"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"pix_fmt":"yuv420p"},{"codec_type":"audio","codec_name":"aac","channels":2}]}"#).unwrap();
        assert_eq!(sondeo.duracion, Some(65.4));
        assert_eq!(sondeo.audio.as_ref().map(|a| a.canales), Some(2));
        assert!(puede_original(&sondeo, "video"));
        assert_eq!(
            plan_para(&sondeo, "video"),
            Plan { accion: AccionPlan::Remux, video: Some(ModoPista::Copiar), audio: Some(ModoPista::Copiar) }
        );
        assert_eq!(reloj_texto(Some(65.4)), "1:05");
        assert_eq!(reloj_texto(Some(3665.0)), "1:01:05");
        assert_eq!(codificadores_para("macos", " V....D h264_videotoolbox  VideoToolbox"), vec!["h264_videotoolbox", "libx264"]);
    }

    #[test]
    fn reconoce_videos_y_audios_por_sus_primeros_bytes() {
        let caja = |marca: &[u8]| [&[0, 0, 0, 0x20][..], b"ftyp", marca, &[0; 16]].concat();
        assert_eq!(reconocer(&caja(b"isom")), Some((".mp4", "video")));
        assert_eq!(reconocer(&caja(b"qt  ")), Some((".mov", "video")));
        assert_eq!(reconocer(&caja(b"M4A ")), Some((".m4a", "audio")));
        assert_eq!(reconocer(&[&[0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x82, 0x84][..], b"webm"].concat()), Some((".webm", "video")));
        assert_eq!(reconocer(&[0x1a, 0x45, 0xdf, 0xa3, 0, 0, 0, 0]), Some((".mkv", "video")));
        assert_eq!(reconocer(b"RIFF\0\0\0\0WAVEfmt "), Some((".wav", "audio")));
        assert_eq!(reconocer(b"ID3\x04\0\0\0\0"), Some((".mp3", "audio")));
        assert_eq!(reconocer(&[0xff, 0xfb, 0x90, 0x64]), Some((".mp3", "audio")));
        assert_eq!(reconocer(&[0xff, 0xf1, 0x50, 0x80]), Some((".aac", "audio")));
        assert_eq!(reconocer(b"OggS\0\x02"), Some((".ogg", "audio")));
        // Lo que no es medio: un ejecutable, un PDF, un ZIP, texto, nada.
        for otro in [&b"MZ\x90\0\x03\0\0\0"[..], b"\x7fELF\x02\x01", b"%PDF-1.7", b"PK\x03\x04\x14\0", b"<!doctype html>", b""] {
            assert_eq!(reconocer(otro), None, "{otro:?}");
        }
    }
}
