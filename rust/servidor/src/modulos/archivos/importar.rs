//! Importar (E8, parte 4): copia archivos de un lugar del equipo a Medios, a las Biblias o a las letras del himnario,
//! como una tarea con avance. Se copia, nunca se mueve; lo que ya existe nunca se sobrescribe; y lo que no es del tipo
//! del destino se rechaza con su motivo. Todo pasa por las mismas reglas que listar (`resolver_entrada`).
use super::{archivos, ocultas, partes, resolver_entrada, solo_ventana, RUTA_MALA, SIN_ARCHIVO};
use crate::{
    azar_hex,
    http::{Ctx, HttpError},
    modulos::{himnario::letras::leer_letras, medios},
    tareas::Tarea,
    texto_js, App,
};
use manna_biblia::leer_biblia;
use serde_json::{json as valor, Value};
use std::{
    collections::HashSet,
    fs,
    io,
    path::{Path, PathBuf},
};

const DESTINO_MALO: &str = "Elige dónde importar: medios, biblias o letras.";
const SIN_ELEGIR: &str = "Elige los archivos que quieres importar.";
const MUCHOS: &str = "Son demasiados archivos: importa hasta 200 a la vez.";
const MAX_ARCHIVOS: usize = 200;
/// Una Biblia grande pesa unos 10 MB; una letra, unos cientos de KB. Se leen enteras en memoria para comprobarlas y
/// copiar exactamente lo comprobado, así que llevan tope.
const TOPE_BIBLIA: u64 = 64 << 20;
const TOPE_LETRA: u64 = 4 << 20;
const PRESENTACIONES: [&str; 8] = [".pdf", ".ppt", ".pptx", ".pps", ".ppsx", ".pptm", ".ppsm", ".key"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Destino {
    Medios,
    Biblias,
    Letras,
}

pub(super) async fn importar(app: App, ctx: Ctx, d: Value) -> Result<Value, HttpError> {
    solo_ventana(&ctx)?;
    let destino = match d["destino"].as_str() {
        Some("medios") => Destino::Medios,
        Some("biblias") => Destino::Biblias,
        Some("letras") => Destino::Letras,
        _ => return Err(HttpError::new(400, DESTINO_MALO)),
    };
    let pedidas = d["rutas"].as_array().filter(|r| !r.is_empty()).ok_or_else(|| HttpError::new(400, SIN_ELEGIR))?;
    if pedidas.len() > MAX_ARCHIVOS {
        return Err(HttpError::new(400, MUCHOS));
    }
    let rutas = pedidas.iter().map(|r| r.as_str().map(String::from).ok_or_else(|| HttpError::new(400, RUTA_MALA))).collect::<Result<Vec<_>, _>>()?;
    let lugar = texto_js(&d["lugar"]);
    let app_resuelve = app.clone();
    let archivos = tokio::task::spawn_blocking(move || resolver_archivos(&app_resuelve, &lugar, &rutas)).await.map_err(HttpError::interno)??;
    let (n, a) = (archivos.len(), match destino { Destino::Medios => "Medios", Destino::Biblias => "las Biblias", Destino::Letras => "las letras del himnario" });
    let tarea = app.tareas.iniciar(&format!("Importando {n} {} a {a}", if n == 1 { "archivo" } else { "archivos" }), "", Some("archivos"), None, false);
    let id = tarea.id.clone();
    tokio::spawn(copiar_todo(app, archivos, destino, tarea));
    Ok(valor!({ "tarea": id }))
}

/// Los archivos pedidos, resueltos a archivos reales dentro del lugar, sin repetidos. Una sola ruta mala echa atrás toda la
/// orden: así nada se copia a medias por un error de la pantalla.
fn resolver_archivos(app: &App, lugar: &str, rutas: &[String]) -> Result<Vec<PathBuf>, HttpError> {
    let base = archivos(app)?.base(app, lugar)?;
    let ocultas = ocultas(app);
    let mut vistos = HashSet::new();
    let mut reales = Vec::new();
    for ruta in rutas {
        let partes = partes(ruta)?;
        if partes.is_empty() {
            return Err(HttpError::new(400, RUTA_MALA));
        }
        let real = resolver_entrada(&base, &partes, &ocultas).filter(|r| fs::metadata(r).is_ok_and(|m| m.is_file())).ok_or_else(|| HttpError::new(404, SIN_ARCHIVO))?;
        if vistos.insert(real.clone()) {
            reales.push(real);
        }
    }
    Ok(reales)
}

/// Uno por uno, para no pelear por el disco. Un archivo que falla no detiene a los demás: la tarea termina con error y
/// dice cuántos no entraron y por qué; los que sí entraron se quedan. Los nombres no salen en la tarea, que ve toda la red
/// (son archivos de la persona): quien los pidió, la ventana principal, los recibe aparte en un `signal` con la tarea.
async fn copiar_todo(app: App, archivos: Vec<PathBuf>, destino: Destino, tarea: Tarea) {
    let total = archivos.len();
    let (mut bien, mut fallidos) = (0, Vec::new());
    for (i, ruta) in archivos.iter().enumerate() {
        tarea.avanzar(Some(i as f64 / total as f64), Some(&format!("{} de {total}", i + 1)), None);
        let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match uno(&app, ruta, &nombre, destino).await {
            Ok(()) => bien += 1,
            Err(motivo) => fallidos.push((nombre, motivo)),
        }
    }
    if fallidos.is_empty() {
        tarea.terminar(Some(&format!("Se importaron {bien}")));
        return;
    }
    let mut motivos: Vec<&str> = fallidos.iter().map(|f| f.1.as_str()).collect();
    motivos.dedup();
    let texto = format!("Se importaron {bien} de {total}. No se importó {}: {}.", if fallidos.len() == 1 { "1".to_string() } else { format!("{} archivos", fallidos.len()) }, motivos.join("; "));
    app.tiempo_real.avisar_ventana(valor!({ "archivos": "importacion", "tarea": tarea.id, "fallidos": fallidos.iter().map(|(n, m)| valor!({ "nombre": n, "motivo": m })).collect::<Vec<_>>() }));
    tarea.fallar(&texto.chars().take(500).collect::<String>());
}

async fn uno(app: &App, ruta: &Path, nombre: &str, destino: Destino) -> Result<(), String> {
    let meta = tokio::fs::metadata(ruta).await.map_err(|_| SIN_ARCHIVO.to_string())?;
    if !meta.is_file() {
        return Err("ya no es un archivo".into());
    }
    // Un archivo que solo está en OneDrive se descarga al leerlo: importarlo es justo pedirlo (a diferencia de la miniatura).
    let ext = medios::clips::extension_de(nombre);
    match destino {
        Destino::Medios if PRESENTACIONES.contains(&ext.as_str()) => Err("las presentaciones (PDF, PowerPoint y Keynote) se añaden desde Diapositivas, no desde el Explorador".into()),
        Destino::Medios => medios::importar(app, ruta, nombre).await.map(|_| ()).map_err(|e| e.1),
        Destino::Biblias | Destino::Letras => {
            let (exts, tope, carpeta, nombre_destino) = if destino == Destino::Biblias {
                ([".xmm", ".xml"].as_slice(), TOPE_BIBLIA, app.contenido.borrow().biblias.clone(), "una Biblia (.xmm o .xml)")
            } else {
                ([".md", ".markdown", ".txt"].as_slice(), TOPE_LETRA, app.contenido.borrow().himnario.join("letras"), "una letra del himnario (.md o .txt)")
            };
            if !exts.contains(&ext.as_str()) {
                return Err(format!("no es {nombre_destino}"));
            }
            let (ruta, nombre) = (ruta.to_path_buf(), nombre.to_string());
            tokio::task::spawn_blocking(move || {
                let bytes = leer_acotado(&ruta, tope)?;
                // Se copia exactamente lo que se comprobó: no se vuelve a leer el original.
                match destino {
                    Destino::Biblias => validar_biblia(&bytes),
                    _ => validar_letra(&bytes),
                }
                .map_err(|motivo| format!("{motivo} (esperaba {nombre_destino})"))?;
                colocar(&carpeta, &nombre_seguro(&nombre), &bytes).map(|_| ()).map_err(|e| format!("no se pudo copiar: {e}"))
            })
            .await
            .map_err(|e| e.to_string())?
        }
    }
}

/// `Reina.xmm` → `Reina (2).xmm`: el nombre con su número antes de la extensión; el 1 es el nombre tal cual.
fn con_numero(nombre: &str, n: u32) -> String {
    if n <= 1 {
        return nombre.into();
    }
    match nombre.rfind('.').filter(|&i| i > 0) {
        Some(i) => format!("{} ({n}){}", &nombre[..i], &nombre[i..]),
        None => format!("{nombre} ({n})"),
    }
}

/// Guarda `bytes` en `dir` con ese nombre, o con « (2)», « (3)»… si ya existe: nada de lo que había se toca. Se escribe
/// aparte (un `.parcial` que nadie lee) y se coloca con un enlace duro, que falla si el nombre ya existe sin sobrescribir.
fn colocar(dir: &Path, nombre: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    use std::io::Write;
    fs::create_dir_all(dir)?;
    let parcial = dir.join(format!("{}.parcial", azar_hex(6)));
    // Con cualquier error el `.parcial` se borra: nunca queda un resto en la carpeta de contenido.
    let puesto = fs::OpenOptions::new().write(true).create_new(true).open(&parcial).and_then(|mut f| f.write_all(bytes)).and_then(|()| poner(&parcial, dir, nombre, &|a, b| fs::hard_link(a, b)));
    let _ = fs::remove_file(&parcial);
    puesto
}

fn poner(parcial: &Path, dir: &Path, nombre: &str, enlazar: &dyn Fn(&Path, &Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let reservar = |destino: &Path| fs::OpenOptions::new().write(true).create_new(true).open(destino);
    for n in 1..=999 {
        let destino = dir.join(con_numero(nombre, n));
        match enlazar(parcial, &destino) {
            Ok(()) => return Ok(destino),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            // Un disco sin enlaces duros (exFAT…): se reserva el nombre sin sobrescribir y se renombra encima de la reserva.
            Err(_) => match reservar(&destino) {
                Ok(reserva) => {
                    // Se cierra antes de renombrar: en Windows no se renombra encima de lo que sigue abierto.
                    drop(reserva);
                    return fs::rename(parcial, &destino).map(|()| destino.clone()).inspect_err(|_| drop(fs::remove_file(&destino)));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            },
        }
    }
    Err(io::Error::other("hay demasiados archivos con ese nombre"))
}

/// El nombre con el que se guarda en `Contenido`: sin lo que Windows no admite (`\ / : * ? " < > |`, controles, nombres
/// reservados como `CON` o `LPT1`, puntos o espacios al final) ni caracteres que cambian la dirección del texto.
fn nombre_seguro(nombre: &str) -> String {
    let limpio: String = nombre
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { '_' } else { c })
        .collect();
    let (cuerpo, ext) = match limpio.rfind('.').filter(|&i| i > 0) {
        Some(i) => (&limpio[..i], limpio[i..].trim_end_matches(['.', ' '])),
        None => (limpio.as_str(), ""),
    };
    let cuerpo: String = cuerpo.trim_end_matches(['.', ' ']).chars().take(150).collect();
    if cuerpo.is_empty() {
        return format!("archivo{ext}");
    }
    // Windows reserva el nombre aunque lleve extensión («con.tabla.xmm»), y COM o LPT con un dígito del 1 al 9.
    let primero = cuerpo.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reservado = matches!(primero.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|r| primero.strip_prefix(r).is_some_and(|d| matches!(d.as_bytes(), [b'1'..=b'9'])));
    if reservado { format!("_{cuerpo}{ext}") } else { format!("{cuerpo}{ext}") }
}

/// El archivo entero si no pasa de `tope` bytes; nunca lee más.
fn leer_acotado(ruta: &Path, tope: u64) -> Result<Vec<u8>, String> {
    let archivo = medios::abrir_validado(ruta).map_err(|_| SIN_ARCHIVO.to_string())?;
    medios::leer_hasta(archivo, tope).map_err(|e| if e.0.as_u16() == 413 { format!("pesa demasiado para ese destino (más de {} MB)", tope >> 20) } else { "no se pudo leer".to_string() })
}

fn validar_biblia(bytes: &[u8]) -> Result<(), &'static str> {
    let texto = std::str::from_utf8(bytes).map_err(|_| "no es un texto UTF-8")?;
    if leer_biblia(texto).is_ok_and(|b| !b.libros.is_empty()) { Ok(()) } else { Err("no tiene libros, capítulos y versículos de una Biblia") }
}

fn validar_letra(bytes: &[u8]) -> Result<(), &'static str> {
    let texto = std::str::from_utf8(bytes).map_err(|_| "no es un texto UTF-8")?;
    if texto.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err("no es un texto");
    }
    if leer_letras(texto).himnos.is_empty() { Err("no tiene himnos con su número y su título") } else { Ok(()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("manna-importar-{}", azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn el_numero_va_antes_de_la_extension() {
        assert_eq!(con_numero("Reina.xmm", 1), "Reina.xmm");
        assert_eq!(con_numero("Reina.xmm", 2), "Reina (2).xmm");
        assert_eq!(con_numero("Reina Valera 1960.XMM", 3), "Reina Valera 1960 (3).XMM");
        assert_eq!(con_numero("sin-extension", 2), "sin-extension (2)");
        assert_eq!(con_numero("a.b.md", 2), "a.b (2).md");
        assert_eq!(con_numero(".md", 2), ".md (2)");
    }

    #[test]
    fn nombres_de_destino_seguros() {
        for (entra, sale) in [
            ("Reina.xmm", "Reina.xmm"),
            ("AUX.xmm", "_AUX.xmm"),
            ("con.tabla.xmm", "_con.tabla.xmm"),
            ("LPT9.md", "_LPT9.md"),
            ("COM1", "_COM1"),
            ("COM10.xmm", "COM10.xmm"),
            ("CONSOLA.xmm", "CONSOLA.xmm"),
            ("Bi\u{202e}bl\u{200f}ia.xmm", "Bi_bl_ia.xmm"),
            ("a:b*c?.xmm", "a_b_c_.xmm"),
            ("a\\b\u{1}.md", "a_b_.md"),
            ("Punto. .xmm", "Punto.xmm"),
            ("x.", "x"),
            ("...", "archivo"),
            ("", "archivo"),
            ("Año nuevo — ñandú.xmm", "Año nuevo — ñandú.xmm"),
        ] {
            assert_eq!(nombre_seguro(entra), sale, "{entra:?}");
        }
        assert!(nombre_seguro(&"a".repeat(400)).chars().count() <= 150);
    }

    #[test]
    fn sin_enlaces_duros_se_coloca_igual_sin_sobrescribir_ni_dejar_restos() {
        // Un disco exFAT no tiene enlaces duros: se reserva el nombre y se renombra encima de la reserva.
        let dir = temporal();
        fs::write(dir.join("Reina.xmm"), "A").unwrap();
        let parcial = dir.join("a.parcial");
        fs::write(&parcial, "NUEVO").unwrap();
        let sin_enlaces = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::Unsupported));
        assert_eq!(poner(&parcial, &dir, "Reina.xmm", &sin_enlaces).unwrap(), dir.join("Reina (2).xmm"));
        assert_eq!(fs::read_to_string(dir.join("Reina.xmm")).unwrap(), "A");
        assert_eq!(fs::read_to_string(dir.join("Reina (2).xmm")).unwrap(), "NUEVO");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn colocar_nunca_sobrescribe() {
        let dir = temporal();
        fs::write(dir.join("Reina.xmm"), "A").unwrap();
        fs::write(dir.join("Reina (2).xmm"), "B").unwrap();
        let puesto = colocar(&dir, "Reina.xmm", b"NUEVO").unwrap();
        assert_eq!(puesto, dir.join("Reina (3).xmm"));
        assert_eq!(fs::read_to_string(dir.join("Reina.xmm")).unwrap(), "A");
        assert_eq!(fs::read_to_string(dir.join("Reina (2).xmm")).unwrap(), "B");
        assert_eq!(fs::read_to_string(dir.join("Reina (3).xmm")).unwrap(), "NUEVO");
        // Sin restos de lo escrito aparte.
        let mut nombres: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        nombres.sort();
        assert_eq!(nombres, ["Reina (2).xmm", "Reina (3).xmm", "Reina.xmm"]);
        // Una carpeta que no existe se crea; un nombre libre no lleva número.
        let nueva = dir.join("Himnario/letras");
        assert_eq!(colocar(&nueva, "a.md", b"x").unwrap(), nueva.join("a.md"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn leer_acotado_no_lee_mas_del_tope() {
        let dir = temporal();
        fs::write(dir.join("a"), vec![1u8; 100]).unwrap();
        assert_eq!(leer_acotado(&dir.join("a"), 100).unwrap().len(), 100);
        assert!(leer_acotado(&dir.join("a"), 99).unwrap_err().contains("pesa demasiado"));
        assert!(leer_acotado(&dir.join("no-esta"), 100).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn una_biblia_es_una_biblia_de_verdad() {
        assert!(validar_biblia(br#"<bible><b n="Salmos"><c n="1"><v n="1">Texto.</v></c></b></bible>"#).is_ok());
        assert!(validar_biblia(b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0").is_err(), "no es texto");
        assert!(validar_biblia(b"<html><body>hola</body></html>").is_err(), "es XML pero no una Biblia");
        assert!(validar_biblia(b"").is_err());
    }

    #[test]
    fn una_letra_tiene_himnos_en_el_formato_de_manna() {
        assert!(validar_letra("# Himnario\n## Pruebas\n### 1. Himno inventado\n**Estrofa 1**\nTexto inventado.\n".as_bytes()).is_ok());
        assert!(validar_letra(b"Solo un texto cualquiera, sin himnos.").is_err());
        assert!(validar_letra(b"### 1. Titulo\n\0\x01\x02").is_err(), "con bytes de control no es texto");
        assert!(validar_letra(&[0xff, 0xfe, 0x41]).is_err(), "no es UTF-8");
    }
}
