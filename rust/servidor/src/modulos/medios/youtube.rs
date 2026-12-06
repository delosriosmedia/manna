//! Videos de YouTube (`server/modules/media/youtube.js`): reconocer enlaces, armar argumentos seguros
//! para yt-dlp (solo el identificador validado), leer título/avance en UTF-8, limpiar subtítulos
//! automáticos y cola de descargas de una en una con reintentos y cierre limpio del árbol de procesos.

use crate::{bloquear, programas, recortar, tareas::Tarea, App};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{watch, Notify};

pub const MUCHOS_YOUTUBE: usize = 50;
pub const LIMITE_ENLACES_BYTES: usize = 256 * 1024;
pub const IDIOMAS_SUBTITULOS: [(&str, &str); 2] = [("es", "Español"), ("en", "Inglés")];

pub const ERROR_ENLACE_INVALIDO: &str =
    "Eso no es un enlace de un video de YouTube. Cópialo desde «Compartir», en YouTube.";
pub const ERROR_MUCHOS_INVALIDO: &str = "Elige de 1 a 50 videos de YouTube.";
pub const ERROR_INTERRUMPIDA: &str =
    "La descarga se interrumpió. Pulsa «Reintentar» para bajarlo de nuevo.";

const HOSTS: [&str; 7] = [
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtu.be",
    "youtube-nocookie.com",
    "www.youtube-nocookie.com",
];
// Imagen H.264 y sonido AAC hasta 1080p; si no hay, lo mejor hasta 1080p para que Manna lo convierta.
const FORMATO: &str = "bv*[height<=1080][vcodec^=avc1]+ba[acodec^=mp4a]/b[height<=1080][vcodec^=avc1]/bv*[height<=1080]+ba/b[height<=1080]/b";
const MARCA: &str = "MANNA";
const ESPERAS_REINTENTO: [u64; 2] = [5, 20];
const LENTO_BYTES_SEG: f64 = 500_000.0;
const TOPE_LINEA_BYTES: usize = 64 * 1024;
const TOPE_STDERR_CHARS: usize = 3000;

/// Valida que el identificador del video tenga exactamente 11 caracteres de `[A-Za-z0-9_-]`.
pub fn id_video_valido(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Dirección fija armada por Manna a partir de un identificador ya validado.
pub fn url_video(id: &str) -> Option<String> {
    id_video_valido(id).then(|| format!("https://www.youtube.com/watch?v={id}"))
}

fn separar_esquema(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    if bytes.first().is_none_or(|b| !b.is_ascii_alphabetic()) {
        return None;
    }
    let mut i = 1;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'+' | b'.' | b'-'))
    {
        i += 1;
    }
    (bytes.get(i) == Some(&b':')).then(|| (&s[..i], &s[i + 1..]))
}

fn decodificar_param(s: &str) -> String {
    let con_espacios = s.replace('+', " ");
    percent_encoding::percent_decode_str(&con_espacios)
        .decode_utf8_lossy()
        .into_owned()
}

fn parametro_consulta(consulta: &str, clave: &str) -> Option<String> {
    for par in consulta.split('&') {
        let (k, v) = par.split_once('=').unwrap_or((par, ""));
        if decodificar_param(k) == clave {
            return Some(decodificar_param(v));
        }
    }
    None
}

/// Identificador del video de un enlace de YouTube, o `None` si no lo es.
pub fn youtube_id(enlace: &str) -> Option<String> {
    let texto = enlace.trim();
    if texto.is_empty()
        || texto.encode_utf16().count() > 300
        || texto.chars().any(char::is_whitespace)
    {
        return None;
    }
    let sin_esquema = if let Some((esquema, resto)) = separar_esquema(texto) {
        if !esquema.eq_ignore_ascii_case("http") && !esquema.eq_ignore_ascii_case("https") {
            return None;
        }
        resto.strip_prefix("//")?
    } else {
        texto
    };
    let fin_aut = sin_esquema.find(['/', '?', '#']).unwrap_or(sin_esquema.len());
    let autoridad = &sin_esquema[..fin_aut];
    let resto = &sin_esquema[fin_aut..];
    if autoridad.is_empty() || autoridad.contains('@') {
        return None;
    }
    let host = match autoridad.split_once(':') {
        Some((h, puerto)) => {
            if !puerto.is_empty()
                && (!puerto.bytes().all(|b| b.is_ascii_digit()) || puerto.parse::<u16>().is_err())
            {
                return None;
            }
            h
        }
        None => autoridad,
    };
    let host = host.to_ascii_lowercase();
    if !HOSTS.contains(&host.as_str()) {
        return None;
    }
    let sin_frag = resto.split_once('#').map_or(resto, |(a, _)| a);
    let (ruta_cruda, consulta) = match sin_frag.split_once('?') {
        Some((r, q)) => (r, Some(q)),
        None => (sin_frag, None),
    };
    let ruta = if ruta_cruda.is_empty() { "/" } else { ruta_cruda };
    let candidato = if host == "youtu.be" {
        ruta.strip_prefix('/')
            .map(|s| s.split_once('/').map_or(s, |(a, _)| a).to_string())
    } else if ruta == "/watch" {
        consulta.and_then(|q| parametro_consulta(q, "v"))
    } else {
        ["/shorts/", "/live/", "/embed/", "/v/"]
            .iter()
            .find_map(|pref| ruta.strip_prefix(pref))
            .map(|s| s.split_once('/').map_or(s, |(a, _)| a).to_string())
    };
    candidato.filter(|id| id_video_valido(id))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnlaceEncontrado {
    pub video_id: String,
    pub enlace: String,
    pub etiqueta: String,
    pub veces: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnlaceSaltado {
    pub enlace: String,
    pub motivo: &'static str,
}

fn es_formato_unicode(c: char) -> bool {
    matches!(
        c as u32,
        0x00AD
            | 0x0600..=0x0605
            | 0x061C
            | 0x06DD
            | 0x070F
            | 0x0890..=0x0891
            | 0x08E2
            | 0x180E
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0xFEFF
            | 0x110BD
            | 0x110CD
            | 0x13430..=0x1343F
            | 0x1BCA0..=0x1BCA3
            | 0x1D173..=0x1D17A
            | 0xE0001
            | 0xE0020..=0xE007F
    )
}

fn es_tope_enlace(c: char) -> bool {
    c.is_whitespace()
        || matches!(c, '<' | '>' | '"' | '\'' | '(' | ')' | '[' | ']' | '*' | ',' | ';')
        || es_formato_unicode(c)
}

fn prefijo_icase<'a>(s: &'a str, prefijo: &str) -> Option<&'a str> {
    (s.len() >= prefijo.len()
        && s.is_char_boundary(prefijo.len())
        && s[..prefijo.len()].eq_ignore_ascii_case(prefijo))
    .then(|| &s[prefijo.len()..])
}

fn coincide_dominio_youtube(s: &str) -> Option<usize> {
    const DOMINIOS: [&str; 3] = ["youtube.com/", "youtube-nocookie.com/", "youtu.be/"];
    for dom in DOMINIOS {
        if prefijo_icase(s, dom).is_some() {
            return Some(dom.len());
        }
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-') {
        i += 1;
    }
    if i > 0 && bytes.get(i) == Some(&b'.') {
        let tras = &s[i + 1..];
        for dom in DOMINIOS {
            if prefijo_icase(tras, dom).is_some() {
                return Some(i + 1 + dom.len());
            }
        }
    }
    None
}

fn coincide_enlace_en(linea: &str, inicio: usize) -> Option<usize> {
    if inicio > 0 {
        let anterior = linea[..inicio].chars().next_back()?;
        if anterior.is_ascii_alphanumeric() || matches!(anterior, '_' | '.' | '@' | '/' | '-') {
            return None;
        }
    }
    let mut pos = inicio;
    if prefijo_icase(&linea[pos..], "https://").is_some() {
        pos += 8;
    } else if prefijo_icase(&linea[pos..], "http://").is_some() {
        pos += 7;
    }
    pos += coincide_dominio_youtube(&linea[pos..])?;
    for (rel, c) in linea[pos..].char_indices() {
        if es_tope_enlace(c) {
            return Some(pos + rel);
        }
    }
    Some(linea.len())
}

fn buscar_rangos_enlaces(linea: &str) -> Vec<(usize, usize)> {
    let mut rangos = Vec::new();
    let mut cursor = 0;
    while cursor < linea.len() {
        if let Some(fin) = coincide_enlace_en(linea, cursor) {
            rangos.push((cursor, fin));
            cursor = fin;
        } else if let Some(c) = linea[cursor..].chars().next() {
            cursor += c.len_utf8();
        } else {
            break;
        }
    }
    rangos
}

fn limpiar_etiqueta(linea: &str, rangos: &[(usize, usize)]) -> String {
    let mut sin_enlaces = String::with_capacity(linea.len());
    let mut cursor = 0;
    for &(inicio, fin) in rangos {
        let mut slot_inicio = inicio;
        while slot_inicio > cursor {
            let Some(c) = linea[cursor..slot_inicio].chars().next_back() else {
                break;
            };
            if c.is_whitespace() {
                slot_inicio -= c.len_utf8();
            } else {
                break;
            }
        }
        if slot_inicio > cursor && linea[cursor..slot_inicio].ends_with(':') {
            slot_inicio -= 1;
        }
        let mut slot_fin = fin;
        if linea[slot_fin..].starts_with([',', ';']) {
            slot_fin += 1;
        }
        sin_enlaces.push_str(&linea[cursor..slot_inicio]);
        sin_enlaces.push(' ');
        cursor = slot_fin;
    }
    sin_enlaces.push_str(&linea[cursor..]);

    let sin_adornos: String = sin_enlaces
        .chars()
        .filter(|&c| !es_formato_unicode(c) && c != '*' && c != '_')
        .collect();

    let chars: Vec<char> = sin_adornos.chars().collect();
    let mut limpio = String::with_capacity(sin_adornos.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, ':' | ',' | ';') {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j == chars.len() || matches!(chars[j], ':' | ',' | ';' | '(') {
                while limpio.chars().next_back().is_some_and(char::is_whitespace) {
                    limpio.pop();
                }
                i += 1;
                continue;
            }
        }
        limpio.push(c);
        i += 1;
    }

    let recortada = limpio
        .trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, '-' | '\u{2013}' | '\u{2014}' | '\u{2022}' | '\u{00B7}' | '>')
        })
        .trim_end_matches(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '\u{2013}' | '\u{2014}' | '-')
        });
    let colapsada = recortada.split_whitespace().collect::<Vec<_>>().join(" ");
    recortar(&colapsada, 100)
}

/// Extrae todos los enlaces de YouTube de un texto pegado, cada video una vez con su etiqueta.
pub fn youtube_enlaces(texto: &str) -> (Vec<EnlaceEncontrado>, Vec<EnlaceSaltado>) {
    let mut encontrados: Vec<EnlaceEncontrado> = Vec::new();
    let mut saltados: Vec<EnlaceSaltado> = Vec::new();
    for linea in texto.lines() {
        let rangos = buscar_rangos_enlaces(linea);
        if rangos.is_empty() {
            continue;
        }
        let etiqueta = limpiar_etiqueta(linea, &rangos);
        for (inicio, fin) in rangos {
            let enlace = linea[inicio..fin].trim_end_matches(['.', ':', '!', '?']);
            if let Some(video_id) = youtube_id(enlace) {
                if let Some(previo) = encontrados.iter_mut().find(|e| e.video_id == video_id) {
                    previo.veces += 1;
                } else {
                    encontrados.push(EnlaceEncontrado {
                        video_id,
                        enlace: enlace.to_string(),
                        etiqueta: etiqueta.clone(),
                        veces: 1,
                    });
                }
            } else {
                let es_lista = enlace.contains("?list=") || enlace.contains("&list=");
                saltados.push(EnlaceSaltado {
                    enlace: enlace.to_string(),
                    motivo: if es_lista {
                        "es una lista de reproducción (pega el enlace de cada video)"
                    } else {
                        "no es el enlace de un video"
                    },
                });
            }
        }
    }
    (encontrados, saltados)
}

/// Valor de `--js-runtimes` para yt-dlp a partir del Node.js del catálogo de `programas`.
pub fn runtime_js(ruta_node: Option<&Path>) -> Option<OsString> {
    let ruta = ruta_node?;
    let mut valor = OsString::from("node:");
    valor.push(ruta.as_os_str());
    Some(valor)
}

/// Argumentos seguros de yt-dlp para descargar el video; `None` si el identificador no es válido.
pub fn args_descarga(
    id: &str,
    dir: &Path,
    ffmpeg_dir: Option<&Path>,
    js: Option<&OsStr>,
) -> Option<Vec<OsString>> {
    let url = url_video(id)?;
    let mut args: Vec<OsString> = [
        "--ignore-config",
        "--no-playlist",
        "--newline",
        "--no-simulate",
        "--socket-timeout",
        "20",
        "--retries",
        "3",
        // En Windows sin UTF-8 yt-dlp usa la codificación de la consola y rompe las tildes del título.
        "--encoding",
        "utf-8",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    if let Some(js) = js {
        args.push("--js-runtimes".into());
        args.push(js.to_os_string());
    }
    // Por debajo de 100 KB/s yt-dlp pide otro enlace a YouTube y evita descargas frenadas.
    args.extend(
        ["--throttled-rate", "100K", "--match-filters", "!is_live"]
            .into_iter()
            .map(OsString::from),
    );
    if let Some(ffmpeg_dir) = ffmpeg_dir {
        args.push("--ffmpeg-location".into());
        args.push(ffmpeg_dir.as_os_str().to_os_string());
    }
    args.extend(
        [
            "-f",
            FORMATO,
            "--merge-output-format",
            "mp4",
            "--write-thumbnail",
            "--convert-thumbnails",
            "jpg",
            "--print",
            "before_dl:MANNA\ttitle\t%(title)s",
            "--print",
            "before_dl:MANNA\tduration\t%(duration)s",
            "--progress",
            "--progress-template",
            "download:MANNA\tprogress\t%(progress.downloaded_bytes)s\t%(progress.total_bytes)s\t%(progress.total_bytes_estimate)s\t%(progress.speed)s",
        ]
        .into_iter()
        .map(OsString::from),
    );
    args.push("-o".into());
    args.push(dir.join("video.%(ext)s").into_os_string());
    args.push("--".into());
    args.push(url.into());
    Some(args)
}

/// Argumentos seguros de yt-dlp para bajar los subtítulos aparte; `None` si el identificador no es válido.
pub fn args_subtitulos(id: &str, dir: &Path, js: Option<&OsStr>) -> Option<Vec<OsString>> {
    let url = url_video(id)?;
    let idiomas = IDIOMAS_SUBTITULOS
        .iter()
        .flat_map(|(lang, _)| [(*lang).to_string(), format!("{lang}-orig")])
        .collect::<Vec<_>>()
        .join(",");
    let mut args: Vec<OsString> = [
        "--ignore-config",
        "--no-playlist",
        "--no-warnings",
        "--skip-download",
        "--socket-timeout",
        "20",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    if let Some(js) = js {
        args.push("--js-runtimes".into());
        args.push(js.to_os_string());
    }
    args.extend(
        ["--write-subs", "--write-auto-subs", "--sub-langs"]
            .into_iter()
            .map(OsString::from),
    );
    args.push(idiomas.into());
    args.extend(["--sub-format", "vtt"].into_iter().map(OsString::from));
    args.push("-o".into());
    args.push(dir.join("video.%(ext)s").into_os_string());
    args.push("--".into());
    args.push(url.into());
    Some(args)
}

/// Acumula bytes crudos hasta cada salto de línea para no partir letras UTF-8 entre dos lecturas.
#[derive(Default, Debug)]
pub struct LectorLineas {
    pendiente: Vec<u8>,
}

impl LectorLineas {
    pub fn alimentar(&mut self, trozo: &[u8]) -> Vec<String> {
        let mut lineas = Vec::new();
        for &b in trozo {
            if b == b'\n' {
                if self.pendiente.last() == Some(&b'\r') {
                    self.pendiente.pop();
                }
                lineas.push(String::from_utf8_lossy(&self.pendiente).into_owned());
                self.pendiente.clear();
            } else if self.pendiente.len() < TOPE_LINEA_BYTES {
                self.pendiente.push(b);
            }
        }
        lineas
    }

    pub fn terminar(&mut self) -> Option<String> {
        if self.pendiente.is_empty() {
            return None;
        }
        if self.pendiente.last() == Some(&b'\r') {
            self.pendiente.pop();
        }
        let linea = String::from_utf8_lossy(&self.pendiente).into_owned();
        self.pendiente.clear();
        Some(linea)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AvisoYtdlp {
    Titulo(String),
    Duracion(f64),
    Progreso {
        descargado: f64,
        total: f64,
        velocidad: Option<f64>,
    },
}

fn numero_finito(texto: Option<&&str>) -> Option<f64> {
    texto?.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

fn numero_positivo(texto: Option<&&str>) -> Option<f64> {
    numero_finito(texto).filter(|&n| n > 0.0)
}

/// Interpreta una línea emitida por yt-dlp con el prefijo `MANNA`.
pub fn leer_linea(linea: &str) -> Option<AvisoYtdlp> {
    let partes: Vec<&str> = linea.trim().split('\t').collect();
    if partes.first().copied() != Some(MARCA) {
        return None;
    }
    let que = *partes.get(1)?;
    let resto = &partes[2..];
    match que {
        "title" => Some(AvisoYtdlp::Titulo(recortar(resto.join(" ").trim(), 200))),
        "duration" => numero_positivo(resto.first()).map(AvisoYtdlp::Duracion),
        "progress" => {
            let descargado = numero_finito(resto.first())?;
            let total = numero_positivo(resto.get(1)).or_else(|| numero_positivo(resto.get(2)))?;
            let velocidad = numero_positivo(resto.get(3));
            Some(AvisoYtdlp::Progreso { descargado, total, velocidad })
        }
        _ => None,
    }
}

/// Avance global de una descarga: imagen (90 %) y luego sonido (9 %), sin retroceder.
#[derive(Default, Debug)]
pub struct ProgresoDescarga {
    parte: u32,
    ultimo: f64,
}

impl ProgresoDescarga {
    pub fn actualizar(&mut self, descargado: f64, total: f64) -> f64 {
        let fraccion = (descargado / total).clamp(0.0, 1.0);
        if fraccion < self.ultimo - 0.5 {
            self.parte += 1;
        }
        self.ultimo = fraccion;
        if self.parte == 0 {
            fraccion * 0.9
        } else {
            (0.9 + fraccion * 0.09).min(0.99)
        }
    }
}

pub fn velocidad_texto(bytes: f64) -> String {
    if bytes >= 1e6 {
        format!("{} MB/s", format!("{:.1}", bytes / 1e6).replace('.', ","))
    } else {
        format!("{} KB/s", (bytes.max(0.0) / 1e3).round() as u64)
    }
}

fn contiene_par_en_linea(baja: &str, primero: &str, segundo: &str) -> bool {
    baja.lines().any(|l| {
        l.find(primero)
            .is_some_and(|pos| l[pos + primero.len()..].contains(segundo))
    })
}

fn contiene_con_un_char(baja: &str, antes: &str, despues: &str) -> bool {
    baja.lines().any(|l| {
        let mut resto = l;
        while let Some(pos) = resto.find(antes) {
            let tras = &resto[pos + antes.len()..];
            if let Some(c) = tras.chars().next() {
                if tras[c.len_utf8()..].starts_with(despues) {
                    return true;
                }
            }
            resto = tras;
        }
        false
    })
}

fn es_error_ffmpeg(baja: &str) -> bool {
    contiene_par_en_linea(baja, "ffmpeg", "not found")
        || contiene_par_en_linea(baja, "ffmpeg", "not installed")
        || contiene_par_en_linea(baja, "postprocessing", "ffmpeg")
}

fn es_no_disponible(baja: &str) -> bool {
    [
        "private video",
        "video unavailable",
        "has been removed",
        "no longer available",
        "this video is not available",
    ]
    .iter()
    .any(|p| baja.contains(p))
}

fn es_edad(baja: &str) -> bool {
    baja.contains("confirm your age") || contiene_con_un_char(baja, "age", "restricted")
}

fn es_directo(baja: &str) -> bool {
    baja.contains("does not pass filter") || baja.contains("is_live")
}

fn es_bot(baja: &str) -> bool {
    baja.contains("sign in to confirm") || contiene_con_un_char(baja, "confirm you", "re not a bot")
}

fn es_sin_internet(baja: &str) -> bool {
    [
        "getaddrinfo",
        "network is unreachable",
        "timed out",
        "unable to download webpage",
        "temporary failure in name resolution",
        "nodename nor servname",
    ]
    .iter()
    .any(|p| baja.contains(p))
}

/// Fallos propios del video o de ffmpeg ausente: no se arreglan reintentando.
pub fn es_definitivo(stderr: &str) -> bool {
    let baja = stderr.to_ascii_lowercase();
    es_error_ffmpeg(&baja) || es_no_disponible(&baja) || es_edad(&baja) || es_directo(&baja)
}

/// Explica en español por qué falló yt-dlp, igual que Manna web.
pub fn explicar(stderr: &str, tiene_js: bool) -> &'static str {
    let baja = stderr.to_ascii_lowercase();
    if es_error_ffmpeg(&baja) {
        return "Falta ffmpeg en el equipo principal para unir la imagen y el sonido. Se instala desde Ajustes, en \"Programas del equipo principal\".";
    }
    if es_no_disponible(&baja) {
        return "Ese video no está disponible: es privado o se quitó de YouTube.";
    }
    if es_bot(&baja) {
        return "YouTube no dejó descargarlo ahora (pide iniciar sesión). Inténtalo más tarde.";
    }
    if es_edad(&baja) {
        return "Ese video tiene restricción de edad y no se puede descargar.";
    }
    if es_directo(&baja) {
        return "Es una emisión en directo: se podrá descargar cuando termine.";
    }
    if es_sin_internet(&baja) {
        return "No hay conexión a internet en el equipo principal. Hace falta para descargar; después ya no.";
    }
    if !tiene_js {
        return "No se pudo descargar ese video. YouTube necesita Node.js 22 o más nuevo: instálalo desde Ajustes, en «Programas del equipo principal» (Node.js para YouTube).";
    }
    "No se pudo descargar ese video. Si pasa con todos, actualiza yt-dlp desde Ajustes: YouTube cambia a menudo."
}

fn segundos_marca(marca: &str) -> Option<f64> {
    let partes: Vec<&str> = marca.split(':').collect();
    if !(2..=3).contains(&partes.len()) {
        return None;
    }
    for p in &partes[..partes.len() - 1] {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let (seg, frac) = partes.last()?.split_once('.')?;
    if seg.is_empty()
        || frac.is_empty()
        || !seg.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut total = 0.0f64;
    for p in partes {
        total = total * 60.0 + p.parse::<f64>().ok()?;
    }
    total.is_finite().then_some(total)
}

fn leer_tiempos_vtt(linea: &str) -> Option<(String, String, f64, f64)> {
    let (izq, der) = linea.split_once("-->")?;
    let izq = izq.trim_end();
    let inicio_pos = izq
        .char_indices()
        .rev()
        .find(|&(_, c)| !(c.is_ascii_digit() || c == ':' || c == '.'))
        .map_or(0, |(p, c)| p + c.len_utf8());
    let inicio = &izq[inicio_pos..];
    let der = der.trim_start();
    let fin_pos = der
        .find(|c: char| !(c.is_ascii_digit() || c == ':' || c == '.'))
        .unwrap_or(der.len());
    let fin = &der[..fin_pos];
    let s1 = segundos_marca(inicio)?;
    let s2 = segundos_marca(fin)?;
    Some((inicio.to_string(), fin.to_string(), s1, s2))
}

fn limpiar_linea_vtt(linea: &str) -> String {
    let mut sin_tags = String::with_capacity(linea.len());
    let mut resto = linea;
    while let Some(abre) = resto.find('<') {
        sin_tags.push_str(&resto[..abre]);
        let tras = &resto[abre + 1..];
        if let Some(cierra) = tras.find('>') {
            resto = &tras[cierra + 1..];
        } else {
            sin_tags.push('<');
            resto = tras;
            break;
        }
    }
    sin_tags.push_str(resto);
    let sin_nbsp = sin_tags.replace("&nbsp;", " ");
    sin_nbsp.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deja los subtítulos automáticos de YouTube (que llegan rodando) con cada línea una sola vez.
pub fn limpiar_vtt(texto: &str) -> String {
    struct Bloque {
        inicio: String,
        fin: String,
        seg_inicio: f64,
        seg_fin: f64,
        texto: String,
    }
    let sin_bom = texto.strip_prefix('\u{FEFF}').unwrap_or(texto);
    let normalizado = sin_bom.replace("\r\n", "\n").replace('\r', "\n");
    let mut bloques_raw: Vec<Vec<&str>> = Vec::new();
    let mut actual: Vec<&str> = Vec::new();
    for linea in normalizado.split('\n') {
        if linea.is_empty() {
            if !actual.is_empty() {
                bloques_raw.push(std::mem::take(&mut actual));
            }
        } else {
            actual.push(linea);
        }
    }
    if !actual.is_empty() {
        bloques_raw.push(actual);
    }

    let mut pistas: Vec<Bloque> = Vec::new();
    let mut mostradas: Vec<String> = Vec::new();
    for lineas in bloques_raw {
        let Some(en) = lineas.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let Some((inicio, fin, seg_inicio, seg_fin)) = leer_tiempos_vtt(lineas[en]) else {
            continue;
        };
        let todas: Vec<String> = lineas[en + 1..]
            .iter()
            .copied()
            .map(limpiar_linea_vtt)
            .filter(|l| !l.is_empty())
            .collect();
        let nuevas: Vec<String> = todas
            .iter()
            .filter(|l| !mostradas.contains(*l))
            .cloned()
            .collect();
        mostradas = todas;
        if nuevas.is_empty() || seg_fin - seg_inicio < 0.05 {
            continue;
        }
        let unido = nuevas.join("\n");
        if let Some(prev) = pistas.last_mut().filter(|p| p.texto == unido) {
            prev.fin = fin;
            prev.seg_fin = seg_fin;
        } else {
            pistas.push(Bloque { inicio, fin, seg_inicio, seg_fin, texto: unido });
        }
    }
    for i in 0..pistas.len().saturating_sub(1) {
        if pistas[i + 1].seg_inicio < pistas[i].seg_fin {
            pistas[i].fin = pistas[i + 1].inicio.clone();
            pistas[i].seg_fin = pistas[i + 1].seg_inicio;
        }
    }
    let cuerpo = pistas
        .iter()
        .map(|p| format!("{} --> {}\n{}", p.inicio, p.fin, p.texto))
        .collect::<Vec<_>>()
        .join("\n\n");
    format!("WEBVTT\n\n{cuerpo}\n")
}

/// Subtítulos que dejó yt-dlp en `dir`: uno por idioma (`-orig` si no hay otro).
pub fn buscar_subtitulos(dir: &Path) -> Vec<(&'static str, &'static str, PathBuf)> {
    let mut salida = Vec::new();
    for (lang, label) in IDIOMAS_SUBTITULOS {
        let directo = dir.join(format!("video.{lang}.vtt"));
        let original = dir.join(format!("video.{lang}-orig.vtt"));
        if directo.is_file() {
            salida.push((lang, label, directo));
        } else if original.is_file() {
            salida.push((lang, label, original));
        }
    }
    salida
}

/// Quita los avisos que dejaron las descargas terminadas de ese video.
pub fn olvidar(app: &App, id: &str) {
    for vieja in app.tareas.lista() {
        if vieja["owner"] == "media" && vieja["ref"] == id && vieja["state"] != "running" {
            if let Some(id_vieja) = vieja["id"].as_str() {
                app.tareas.descartar(id_vieja);
            }
        }
    }
}

// ---- Cola de descargas (de una en una) ----

pub struct InfoDescarga {
    pub titulo: Option<String>,
    pub duracion: Option<f64>,
}

pub struct ResultadoDescarga {
    pub ok: bool,
    pub cancelada: bool,
    pub error: Option<String>,
}

pub type AlInformar = Arc<dyn Fn(InfoDescarga) -> Option<String> + Send + Sync>;

pub struct TareaDescarga {
    pub id: String,
    pub video_id: String,
    pub nombre: String,
    pub dir: PathBuf,
    pub al_informar: AlInformar,
    pub al_terminar: Box<dyn FnOnce(ResultadoDescarga) + Send>,
}

struct EntradaCola {
    tarea: TareaDescarga,
    job: Arc<Tarea>,
}

struct EnCurso {
    id: String,
    pid: Option<u32>,
    cancelada: bool,
}

#[derive(Default)]
struct EstadoCola {
    cola: Vec<EntradaCola>,
    en_curso: Option<EnCurso>,
    cerrado: bool,
}

#[derive(Clone)]
pub struct Descargador(Arc<Interior>);

struct Interior {
    estado: Mutex<EstadoCola>,
    aviso: Notify,
    cambios_cancelar: watch::Sender<u64>,
}

impl Descargador {
    pub fn nuevo(app: &App) -> Descargador {
        let (cambios_cancelar, _) = watch::channel(0u64);
        let desc = Descargador(Arc::new(Interior {
            estado: Mutex::default(),
            aviso: Notify::new(),
            cambios_cancelar,
        }));
        tokio::spawn(bucle_cola(app.clone(), desc.clone()));
        desc
    }

    pub fn descargar(&self, app: &App, tarea: TareaDescarga) {
        olvidar(app, &tarea.id);
        let job = Arc::new(app.tareas.iniciar(
            &format!("Descargando «{}»", tarea.nombre),
            "En cola",
            Some("media"),
            Some(&tarea.id),
            true,
        ));
        bloquear(&self.0.estado).cola.push(EntradaCola { tarea, job });
        self.0.aviso.notify_one();
    }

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
        self.0.cambios_cancelar.send_modify(|n| *n = n.wrapping_add(1));
    }

    pub fn ocupado(&self, id: &str) -> bool {
        let e = bloquear(&self.0.estado);
        e.en_curso.as_ref().is_some_and(|c| c.id == id)
            || e.cola.iter().any(|x| x.tarea.id == id)
    }

    pub fn cerrar(&self) {
        let pid = {
            let mut e = bloquear(&self.0.estado);
            e.cerrado = true;
            e.cola.clear();
            e.en_curso.as_ref().and_then(|c| c.pid)
        };
        if let Some(pid) = pid {
            programas::cerrar_arbol_pid(pid);
        }
        self.0.cambios_cancelar.send_modify(|n| *n = n.wrapping_add(1));
        self.0.aviso.notify_one();
    }

    fn cancelada_o_cerrada(&self) -> bool {
        let e = bloquear(&self.0.estado);
        e.cerrado || e.en_curso.as_ref().is_some_and(|c| c.cancelada)
    }

    async fn dormir_o_cancelar(&self, segundos: u64) {
        let mut rx = self.0.cambios_cancelar.subscribe();
        let _ = tokio::time::timeout(
            Duration::from_secs(segundos),
            rx.wait_for(|_| self.cancelada_o_cerrada()),
        )
        .await;
    }
}

struct SalidaYtdlp {
    codigo: Option<i32>,
    err: String,
}

fn ultimas_lineas(texto: &str, max: usize) -> String {
    let lineas: Vec<&str> = texto.trim().lines().collect();
    let desde = lineas.len().saturating_sub(max);
    lineas[desde..].join(" | ")
}

fn recortar_cola_chars(texto: &str, max: usize) -> String {
    let total = texto.chars().count();
    if total <= max {
        return texto.to_string();
    }
    texto.chars().skip(total - max).collect()
}

fn ejecutar_ytdlp(
    app: &App,
    desc: &Descargador,
    args: &[OsString],
    mut on_linea: impl FnMut(&str),
) -> SalidaYtdlp {
    if desc.cancelada_o_cerrada() {
        return SalidaYtdlp { codigo: None, err: String::new() };
    }
    let mut hijo = match app.programas.lanzar("yt-dlp", None, args) {
        Ok(h) => h,
        Err(err) => return SalidaYtdlp { codigo: None, err: err.1 },
    };
    let pid = hijo.id();
    let abortar = {
        let mut e = bloquear(&desc.0.estado);
        let cerrado = e.cerrado;
        if let Some(cur) = e.en_curso.as_mut() {
            if cerrado || cur.cancelada {
                true
            } else {
                cur.pid = Some(pid);
                false
            }
        } else {
            true
        }
    };
    if abortar {
        programas::cerrar_arbol(&mut hijo);
        return SalidaYtdlp { codigo: None, err: String::new() };
    }

    let stdout = hijo.stdout.take();
    let stderr = hijo.stderr.take();
    let hilo_err = std::thread::spawn(move || {
        let mut err = String::new();
        if let Some(mut s) = stderr {
            let mut buf = [0u8; 2048];
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
                err.push_str(&String::from_utf8_lossy(&buf[..n]));
                if err.chars().count() > TOPE_STDERR_CHARS * 2 {
                    err = recortar_cola_chars(&err, TOPE_STDERR_CHARS);
                }
            }
        }
        recortar_cola_chars(&err, TOPE_STDERR_CHARS)
    });

    if let Some(mut out) = stdout {
        let mut lector = LectorLineas::default();
        let mut buf = [0u8; 4096];
        while let Ok(n) = out.read(&mut buf) {
            if n == 0 {
                break;
            }
            for linea in lector.alimentar(&buf[..n]) {
                on_linea(&linea);
            }
        }
        if let Some(ultima) = lector.terminar() {
            on_linea(&ultima);
        }
    }
    let err = hilo_err.join().unwrap_or_default();

    // Se suelta el PID antes de esperar el cierre para no señalar nunca un PID reutilizado.
    {
        let mut e = bloquear(&desc.0.estado);
        if let Some(cur) = e.en_curso.as_mut() {
            cur.pid = None;
        }
    }
    let codigo = hijo.wait().ok().and_then(|s| s.code());
    SalidaYtdlp { codigo, err }
}

async fn bucle_cola(app: App, desc: Descargador) {
    loop {
        let paso = {
            let mut e = bloquear(&desc.0.estado);
            if e.cerrado {
                return;
            }
            if e.cola.is_empty() {
                None
            } else {
                let entrada = e.cola.remove(0);
                e.en_curso = Some(EnCurso {
                    id: entrada.tarea.id.clone(),
                    pid: None,
                    cancelada: false,
                });
                Some(entrada)
            }
        };
        let Some(entrada) = paso else {
            desc.0.aviso.notified().await;
            continue;
        };

        let tarea = entrada.tarea;
        let job = entrada.job;
        // En Manna rust el intérprete de JavaScript viene siempre del catálogo de programas.
        let js = runtime_js(app.programas.ruta("node", None).as_deref());
        let video = tarea.dir.join("video.mp4");
        let empezo = Instant::now();
        let mut ok = false;
        let mut ultimo = SalidaYtdlp { codigo: None, err: String::new() };

        for intento in 0..=ESPERAS_REINTENTO.len() {
            if desc.cancelada_o_cerrada() {
                break;
            }
            let detalle = if intento > 0 { "Reintentando" } else { "Descargando de YouTube" };
            job.avanzar(Some(0.0), Some(detalle), None);
            let _ = fs::remove_dir_all(&tarea.dir);
            if let Err(err) = fs::create_dir_all(&tarea.dir) {
                ultimo = SalidaYtdlp { codigo: None, err: err.to_string() };
                break;
            }
            let ffmpeg_dir = app
                .programas
                .ruta("ffmpeg", None)
                .and_then(|p| p.parent().map(Path::to_path_buf));
            let Some(args) = args_descarga(
                &tarea.video_id,
                &tarea.dir,
                ffmpeg_dir.as_deref(),
                js.as_deref(),
            ) else {
                ultimo = SalidaYtdlp { codigo: None, err: "Identificador de video no válido.".into() };
                break;
            };

            let app_ejec = app.clone();
            let desc_ejec = desc.clone();
            let job_ejec = job.clone();
            let informar = tarea.al_informar.clone();
            ultimo = tokio::task::spawn_blocking(move || {
                let mut progreso = ProgresoDescarga::default();
                ejecutar_ytdlp(&app_ejec, &desc_ejec, &args, |linea| {
                    let Some(aviso) = leer_linea(linea) else {
                        return;
                    };
                    match aviso {
                        AvisoYtdlp::Titulo(titulo) => {
                            if let Some(nombre) = informar(InfoDescarga {
                                titulo: Some(titulo),
                                duracion: None,
                            }) {
                                job_ejec.avanzar(None, None, Some(&format!("Descargando «{nombre}»")));
                            }
                        }
                        AvisoYtdlp::Duracion(dur) => {
                            if let Some(nombre) = informar(InfoDescarga {
                                titulo: None,
                                duracion: Some(dur),
                            }) {
                                job_ejec.avanzar(None, None, Some(&format!("Descargando «{nombre}»")));
                            }
                        }
                        AvisoYtdlp::Progreso { descargado, total, velocidad } => {
                            let p = progreso.actualizar(descargado, total);
                            let det = velocidad
                                .map(|v| format!("Descargando de YouTube · {}", velocidad_texto(v)));
                            job_ejec.avanzar(Some(p), det.as_deref(), None);
                        }
                    }
                })
            })
            .await
            .unwrap_or(SalidaYtdlp { codigo: None, err: String::new() });

            let cancelada = desc.cancelada_o_cerrada();
            ok = ultimo.codigo == Some(0) && video.is_file() && !cancelada;
            if ok || cancelada || intento >= ESPERAS_REINTENTO.len() || es_definitivo(&ultimo.err) {
                break;
            }
            eprintln!(
                "YouTube falló con {} (intento {}; se reintenta): {}",
                tarea.video_id,
                intento + 1,
                ultimas_lineas(&ultimo.err, 3)
            );
            job.avanzar(None, Some("Falló; se reintenta en unos segundos"), None);
            app.programas.poner_al_dia(&app, "yt-dlp").await;
            desc.dormir_o_cancelar(ESPERAS_REINTENTO.get(intento).copied().unwrap_or(0)).await;
            if desc.cancelada_o_cerrada() {
                break;
            }
        }

        if ok {
            if let Ok(meta) = fs::metadata(&video) {
                let tamano = meta.len() as f64;
                let media = tamano / empezo.elapsed().as_secs_f64().max(1.0);
                if media < LENTO_BYTES_SEG && tamano > 5e6 {
                    let dicho = ultimas_lineas(&ultimo.err, 6);
                    let nota = if dicho.is_empty() { "yt-dlp no dijo nada" } else { &dicho };
                    eprintln!(
                        "YouTube descargó {} despacio ({} de media): {nota}",
                        tarea.video_id,
                        velocidad_texto(media)
                    );
                }
            }
            // Los subtítulos se piden aparte: si YouTube no los da, el video ya está a salvo.
            job.avanzar(Some(0.99), Some("Buscando subtítulos"), None);
            if let Some(args_sub) = args_subtitulos(&tarea.video_id, &tarea.dir, js.as_deref()) {
                let app_sub = app.clone();
                let desc_sub = desc.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    ejecutar_ytdlp(&app_sub, &desc_sub, &args_sub, |_| {})
                })
                .await;
            }
            if desc.cancelada_o_cerrada() {
                ok = false;
            }
        }

        let cancelada = {
            let mut e = bloquear(&desc.0.estado);
            let c = e.cerrado || e.en_curso.as_ref().is_some_and(|cur| cur.cancelada);
            e.en_curso = None;
            c
        };

        let error = if ok {
            job.terminar(Some("Listo"));
            None
        } else if cancelada {
            job.terminar(Some("Cancelado"));
            None
        } else {
            let msg = explicar(&ultimo.err, js.is_some());
            eprintln!(
                "YouTube no pudo descargar {} (código {:?}): {}",
                tarea.video_id,
                ultimo.codigo,
                ultimas_lineas(&ultimo.err, 8)
            );
            job.fallar(msg);
            Some(msg.to_string())
        };
        (tarea.al_terminar)(ResultadoDescarga { ok, cancelada, error });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_enlaces_de_youtube_y_rechaza_lo_ajeno() {
        let id = "dQw4w9WgXcQ";
        for enlace in [
            format!("https://www.youtube.com/watch?v={id}"),
            format!("https://youtube.com/watch?v={id}&t=42s&list=PL123"),
            format!("http://m.youtube.com/watch?feature=share&v={id}"),
            format!("https://youtu.be/{id}"),
            format!("https://youtu.be/{id}?si=abcdef&t=90"),
            format!("youtu.be/{id}"),
            format!("www.youtube.com/watch?v={id}"),
            format!("https://www.youtube.com/shorts/{id}"),
            format!("https://www.youtube.com/live/{id}?feature=share"),
            format!("https://www.youtube.com/embed/{id}"),
            format!("https://www.youtube.com/v/{id}"),
            format!("https://music.youtube.com/watch?v={id}"),
            format!("https://www.youtube-nocookie.com/embed/{id}"),
            format!("  https://youtu.be/{id}  "),
        ] {
            assert_eq!(youtube_id(&enlace).as_deref(), Some(id), "{enlace}");
        }
        assert_eq!(url_video(id).as_deref(), Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert_eq!(url_video("malo"), None);

        let largo = format!("https://youtu.be/{}", "a".repeat(400));
        for malo in [
            "",
            "hola",
            "https://vimeo.com/123456789",
            "https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ",
            "https://evil.example/?u=https://youtu.be/dQw4w9WgXcQ",
            "https://notyoutube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be.evil.example/dQw4w9WgXcQ",
            "ftp://youtu.be/dQw4w9WgXcQ",
            "file:///etc/passwd",
            "https://www.youtube.com/watch?v=corto",
            "https://www.youtube.com/watch?v=demasiado-largo-para-serlo",
            "https://www.youtube.com/watch",
            "https://www.youtube.com/playlist?list=PL123",
            "https://www.youtube.com/@canal",
            "https://user:clave@youtu.be/dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ --exec rm",
            "--exec rm -rf / https://youtu.be/dQw4w9WgXcQ",
            "https://youtu.be/$(reboot)1",
            largo.as_str(),
        ] {
            assert_eq!(youtube_id(malo), None, "{malo}");
        }
    }

    #[test]
    fn extrae_varios_enlaces_con_etiquetas_repetidos_y_tope() {
        let texto = [
            "*Culto de prueba*",
            "* Primer canto: https://youtu.be/AAAAAAAAAA1?si=compartido&t=12",
            "* \u{2060}https://youtu.be/AAAAAAAAAA2?feature=shared (opción 2)",
            "Canto final: https://youtu.be/-AAAAAAAAA3?si=x (no poner video)",
            "Dos: youtube.com/watch?v=AAAAAAAAAA4, www.youtube.com/shorts/AAAAAAAAAA5; m.youtube.com/watch?v=AAAAAAAAAA1&t=3",
            "Seis https://youtu.be/AAAAAAAAAA6, y otra vez https://youtu.be/AAAAAAAAAA4",
            "Otros: https://www.youtube.com/playlist?list=PLprueba https://vimeo.com/123 noyoutube.com/watch?v=AAAAAAAAAA6",
        ]
        .join("\n");
        let (encontrados, saltados) = youtube_enlaces(&texto);
        let resumen: Vec<(&str, &str, usize)> = encontrados
            .iter()
            .map(|e| (e.video_id.as_str(), e.etiqueta.as_str(), e.veces))
            .collect();
        assert_eq!(
            resumen,
            [
                ("AAAAAAAAAA1", "Primer canto", 2),
                ("AAAAAAAAAA2", "(opción 2)", 1),
                ("-AAAAAAAAA3", "Canto final (no poner video)", 1),
                ("AAAAAAAAAA4", "Dos", 2),
                ("AAAAAAAAAA5", "Dos", 1),
                ("AAAAAAAAAA6", "Seis y otra vez", 1),
            ]
        );
        assert_eq!(saltados.len(), 1);
        assert_eq!(
            saltados[0].motivo,
            "es una lista de reproducción (pega el enlace de cada video)"
        );
        assert_eq!(youtube_enlaces("nada que ver"), (Vec::new(), Vec::new()));

        // Más de 50 videos distintos: la capa de Medios corta en MUCHOS_YOUTUBE (50) e informa el resto.
        let sesenta: String = (0..60)
            .map(|i| format!("Video {i}: https://youtu.be/VID000000{i:02}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (todos, sin_saltar) = youtube_enlaces(&sesenta);
        assert_eq!(todos.len(), 60);
        assert!(sin_saltar.is_empty());
        assert_eq!(todos.len().saturating_sub(MUCHOS_YOUTUBE), 10);
    }

    #[test]
    fn arma_argumentos_seguros_con_y_sin_node() {
        let js = runtime_js(Some(Path::new("/opt/manna/node"))).unwrap();
        assert_eq!(js, OsString::from("node:/opt/manna/node"));
        assert_eq!(runtime_js(None), None);

        let args = args_descarga(
            "dQw4w9WgXcQ",
            Path::new("/t/yt"),
            Some(Path::new("/opt/bin")),
            Some(js.as_os_str()),
        )
        .unwrap();
        assert_eq!(
            &args[args.len() - 2..],
            &[OsString::from("--"), OsString::from("https://www.youtube.com/watch?v=dQw4w9WgXcQ")][..]
        );
        let pos_enc = args.iter().position(|a| a == "--encoding").unwrap();
        assert_eq!(args[pos_enc + 1], "utf-8");
        let pos_js = args.iter().position(|a| a == "--js-runtimes").unwrap();
        let pos_fin = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(args[pos_js + 1], "node:/opt/manna/node");
        assert!(pos_js < pos_fin);

        let sin_js = args_descarga("dQw4w9WgXcQ", Path::new("/t/yt"), None, None).unwrap();
        assert!(!sin_js.iter().any(|a| a == "--js-runtimes"));
        assert!(!sin_js.iter().any(|a| a == "--ffmpeg-location"));
        assert!(args_descarga("no-valido", Path::new("/t/yt"), None, None).is_none());

        let subs = args_subtitulos("dQw4w9WgXcQ", Path::new("/t/yt"), Some(js.as_os_str())).unwrap();
        assert!(subs.iter().any(|a| a == "--skip-download"));
        let pos_langs = subs.iter().position(|a| a == "--sub-langs").unwrap();
        assert_eq!(subs[pos_langs + 1], "es,es-orig,en,en-orig");
        let pos_sub_js = subs.iter().position(|a| a == "--js-runtimes").unwrap();
        let pos_sub_fin = subs.iter().position(|a| a == "--").unwrap();
        assert!(pos_sub_js < pos_sub_fin);
    }

    #[test]
    fn lee_titulo_duracion_y_avance_incluso_partido_en_medio_de_tilde() {
        // Como hace yt-dlp de verdad en Windows: la letra «ó» (0xC3 0xB3) llega partida en dos escrituras.
        let linea = "MANNA\ttitle\tCulto de jóvenes\ten vivo\r\n".as_bytes();
        let corte = linea.iter().position(|&b| b >= 0xC0).unwrap() + 1;
        let mut lector = LectorLineas::default();
        assert!(lector.alimentar(&linea[..corte]).is_empty());
        let mut leidas = lector.alimentar(&linea[corte..]);
        leidas.extend(lector.alimentar(b"MANNA\tduration\t222\n"));
        leidas.extend(lector.alimentar(b"MANNA\tprogress\t500\t2000\tNA\t3200000.5\n"));
        leidas.extend(lector.alimentar(b"MANNA\tprogress\t500\tNA\t4000\tNA"));
        if let Some(ultima) = lector.terminar() {
            leidas.push(ultima);
        }

        assert_eq!(
            leer_linea(&leidas[0]),
            Some(AvisoYtdlp::Titulo("Culto de jóvenes en vivo".into()))
        );
        assert_eq!(leer_linea(&leidas[1]), Some(AvisoYtdlp::Duracion(222.0)));
        assert_eq!(
            leer_linea(&leidas[2]),
            Some(AvisoYtdlp::Progreso {
                descargado: 500.0,
                total: 2000.0,
                velocidad: Some(3_200_000.5),
            })
        );
        assert_eq!(
            leer_linea(&leidas[3]),
            Some(AvisoYtdlp::Progreso {
                descargado: 500.0,
                total: 4000.0,
                velocidad: None,
            })
        );
        assert_eq!(leer_linea("MANNA\tduration\tNA"), None);
        assert_eq!(leer_linea("[download] 50% of 10MiB"), None);
        assert_eq!(leer_linea("MANNA\tprogress\tNA\tNA\tNA"), None);

        let mut progreso = ProgresoDescarga::default();
        let vistos: Vec<i64> = [(0.0, 100.0), (50.0, 100.0), (100.0, 100.0), (0.0, 10.0), (5.0, 10.0), (10.0, 10.0)]
            .into_iter()
            .map(|(d, t)| (progreso.actualizar(d, t) * 100.0).round() as i64)
            .collect();
        assert_eq!(vistos, [0, 45, 90, 90, 95, 99]);
        assert_eq!(velocidad_texto(2_500_000.0), "2,5 MB/s");
        assert_eq!(velocidad_texto(450_000.0), "450 KB/s");
    }

    #[test]
    fn explica_errores_y_distingue_definitivos() {
        assert!(es_definitivo("ERROR: [youtube] abc: Private video. Sign in if you have been granted access"));
        assert!(es_definitivo("ERROR: [youtube] abc: Video unavailable"));
        assert!(es_definitivo("ERROR: abc does not pass filter (!is_live), skipping .."));
        assert!(es_definitivo("ERROR: Postprocessing: ffmpeg not found"));
        assert!(!es_definitivo("ERROR: [youtube] abc: Requested format is not available"));
        assert!(!es_definitivo("ERROR: [youtube] abc: Sign in to confirm you're not a bot"));
        assert!(!es_definitivo("ERROR: unable to download video data: HTTP Error 403: Forbidden"));

        assert!(explicar("ERROR: Private video", true).contains("privado"));
        assert!(explicar("ERROR: Video unavailable", true).contains("no está disponible"));
        assert!(explicar("ERROR: Sign in to confirm you're not a bot", true).contains("más tarde"));
        assert!(explicar("ERROR: nodename nor servname provided", true).contains("internet"));
        assert!(explicar("ERROR: does not pass filter (!is_live)", true).contains("directo"));
        assert!(explicar("ERROR: Postprocessing: ffmpeg not found", true).contains("Falta ffmpeg"));
        assert!(explicar("ERROR: both formats failed", true).contains("actualiza yt-dlp"));
        assert!(explicar("ERROR: algo inesperado", false).contains("Node.js 22"));
    }

    #[test]
    fn limpia_subtitulos_automaticos_y_manuales() {
        let auto = "WEBVTT\nKind: captions\nLanguage: es\n\n00:00:00.320 --> 00:00:02.790 align:start position:0%\n \ntexto<00:00:00.560><c> inventado</c><00:00:00.880><c> de</c><00:00:01.040><c> prueba</c>\n\n00:00:02.790 --> 00:00:02.800 align:start position:0%\ntexto inventado de prueba\n \n\n00:00:02.800 --> 00:00:05.110 align:start position:0%\ntexto inventado de prueba\npara<00:00:03.040><c> ver</c><00:00:03.280><c> la</c><00:00:03.440><c> limpieza</c>\n\n00:00:05.110 --> 00:00:05.120 align:start position:0%\npara ver la limpieza\n \n\n00:00:05.120 --> 00:00:07.500 align:start position:0%\npara ver la limpieza\ny<00:00:05.400><c> nada</c><00:00:05.700><c> más</c>\n";
        assert_eq!(
            limpiar_vtt(auto),
            "WEBVTT\n\n00:00:00.320 --> 00:00:02.790\ntexto inventado de prueba\n\n00:00:02.800 --> 00:00:05.110\npara ver la limpieza\n\n00:00:05.120 --> 00:00:07.500\ny nada más\n"
        );
        let manual = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.000 line:80%\nPrimera línea\nsegunda línea\n\n2\n00:00:03.500 --> 00:00:05.000\nOtra\n";
        assert_eq!(
            limpiar_vtt(manual),
            "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nPrimera línea\nsegunda línea\n\n00:00:03.500 --> 00:00:05.000\nOtra\n"
        );
        assert_eq!(limpiar_vtt("nada"), "WEBVTT\n\n\n");
    }
}
