//! El explorador de archivos (E8, partes 1 y 2, y los favoritos que pidió el dueño el 2026-12-06): los lugares (carpetas
//! de la persona, discos externos y favoritos), recorrer carpetas por páginas y marcar favoritos. Solo para la ventana
//! principal (sección 6 del plan, regla 1). La pantalla nunca manda una ruta del equipo: manda un lugar y una ruta
//! relativa a él, y el servidor la resuelve y comprueba que siga dentro (regla 3: sin enlaces que salgan, y sin la
//! carpeta de datos, el perfil del navegador ni lo oculto).
use crate::{
    azar_hex,
    almacen::Almacen,
    http::{json, Ctx, HttpError},
    modulos::medios::clips::{extension_de, tipo_clip},
    texto_js,
    tiempo_real::parametro,
    App,
};
use axum::{extract::State, http::Uri, response::Response, routing::get, Router};
use serde_json::{json as valor, Value};
use std::{
    fs::{self, Metadata},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const SOLO_VENTANA: &str = "El explorador solo funciona en la ventana principal de Manna.";
const SIN_LUGAR: &str = "Ese lugar ya no está.";
const RUTA_MALA: &str = "Esa ruta no es válida.";
const SIN_CARPETA: &str = "Esa carpeta ya no está.";
const RAIZ_DEL_SISTEMA: &str = "El disco del sistema entero no se puede marcar: elige una carpeta dentro de él.";
const TIPO_MALO: &str = "Ese tipo de archivo no es válido.";
const POR_PAGINA: usize = 100;
const TOPE_PAGINA: usize = 500;
const TIPOS: [&str; 6] = ["imagen", "video", "audio", "biblia", "letra", "otro"];
// El de `tauri.conf.json`: la carpeta de datos de las vistas web de Windows y Mac se llama así.
const IDENTIFICADOR: &str = "es.manna-iglesia.manna";

/// Un sitio desde donde se recorre: `ruta` no sale nunca de aquí.
struct Lugar {
    id: String,
    nombre: String,
    tipo: &'static str,
    ruta: PathBuf,
    disponible: bool,
}

impl Lugar {
    fn como_json(&self) -> Value {
        let mut v = valor!({ "id": self.id, "nombre": self.nombre, "tipo": self.tipo });
        if self.tipo == "favorito" {
            v["disponible"] = valor!(self.disponible);
        }
        v
    }
}

/// Lo que otros módulos pueden pedirle: `app.servicio::<Archivos>()`.
pub struct Archivos {
    favoritos: Arc<Almacen>,
}

pub fn registrar(app: &App) -> Router<App> {
    app.dar_servicio(Arc::new(Archivos { favoritos: app.almacen("archivos", valor!({ "favoritos": [] })) }));
    tokio::spawn(vigilar_discos(app.clone()));
    app.accion("archivos.favorito", None, |app, ctx, d| async move {
        solo_ventana(&ctx)?;
        let destino = destino(&app, &texto_js(&d["lugar"]), &texto_js(&d["ruta"]))?;
        let f = archivos(&app)?.agregar_favorito(&app, &destino)?;
        Ok(valor!({ "id": f["id"], "nombre": f["nombre"], "tipo": "favorito", "disponible": true }))
    });
    app.accion("archivos.quitarFavorito", None, |app, ctx, d| async move {
        solo_ventana(&ctx)?;
        let id = texto_js(&d["lugar"]);
        // Solo la ficha: nada se borra del disco.
        archivos(&app)?.favoritos.cambiar(|v| {
            let lista = v["favoritos"].as_array_mut().ok_or_else(|| HttpError::new(404, SIN_LUGAR))?;
            let antes = lista.len();
            lista.retain(|f| f["id"].as_str() != Some(&id));
            if lista.len() == antes { Err(HttpError::new(404, SIN_LUGAR)) } else { Ok(Value::Null) }
        })
    });
    // La importación es la parte 4: hasta entonces solo da la misma puerta, para que la red de seguridad la cubra.
    app.accion("archivos.importar", None, |_, ctx, _| async move {
        solo_ventana(&ctx)?;
        Err(HttpError::new(501, "Importar todavía no está disponible."))
    });
    Router::new().route("/api/archivos/lugares", get(lugares_http)).route("/api/archivos", get(listado_http))
}

fn solo_ventana(ctx: &Ctx) -> Result<(), HttpError> {
    if ctx.ventana { Ok(()) } else { Err(HttpError::new(403, SOLO_VENTANA)) }
}

fn archivos(app: &App) -> Result<Arc<Archivos>, HttpError> {
    app.servicio::<Archivos>().ok_or_else(|| HttpError::interno("el explorador no está registrado"))
}

async fn lugares_http(State(app): State<App>, ctx: Ctx) -> Result<Response, HttpError> {
    solo_ventana(&ctx)?;
    let lugares = tokio::task::spawn_blocking(move || archivos(&app).map(|a| a.lugares(&app))).await.map_err(HttpError::interno)??;
    Ok(json(valor!({ "lugares": lugares.iter().map(Lugar::como_json).collect::<Vec<_>>() })))
}

async fn listado_http(State(app): State<App>, ctx: Ctx, uri: Uri) -> Result<Response, HttpError> {
    solo_ventana(&ctx)?;
    let consulta = uri.query();
    let pedido = |k: &str| parametro(consulta, k).unwrap_or_default();
    let numero = |k: &str, defecto: usize| pedido(k).parse::<usize>().unwrap_or(defecto);
    let tipo = Some(pedido("tipo")).filter(|t| !t.is_empty());
    if tipo.as_deref().is_some_and(|t| !TIPOS.contains(&t)) {
        return Err(HttpError::new(400, TIPO_MALO));
    }
    let (lugar, ruta, desde, max) = (pedido("lugar"), pedido("ruta"), numero("desde", 0), numero("max", POR_PAGINA).clamp(1, TOPE_PAGINA));
    let pagina = tokio::task::spawn_blocking(move || {
        let partes = partes(&ruta)?;
        let base = archivos(&app)?.base(&app, &lugar)?;
        recorrer(&base, &partes, &ocultas(&app), desde, max, tipo.as_deref())
    });
    Ok(json(pagina.await.map_err(HttpError::interno)??))
}

impl Archivos {
    /// Carpetas de la persona, discos externos y favoritos, con los id que usa la pantalla.
    fn lugares(&self, app: &App) -> Vec<Lugar> {
        let ocultas = ocultas(app);
        let mut v = carpetas();
        v.extend(discos().into_iter().map(|(id, nombre, ruta)| Lugar { id, nombre, tipo: "disco", ruta, disponible: true }));
        for f in self.favoritos() {
            let (Some(id), Some(nombre), Some(ruta)) = (f["id"].as_str(), f["nombre"].as_str(), f["ruta"].as_str()) else { continue };
            let ruta = PathBuf::from(ruta);
            // Se vuelve a comprobar cada vez: la carpeta puede haber desaparecido, o ser ahora un enlace a otro sitio.
            let disponible = fs::canonicalize(&ruta).is_ok_and(|c| c.is_dir() && validar_favorito(&c, &ocultas).is_ok());
            v.push(Lugar { id: id.into(), nombre: nombre.into(), tipo: "favorito", ruta, disponible });
        }
        v
    }

    fn favoritos(&self) -> Vec<Value> {
        self.favoritos.con(|v| v["favoritos"].as_array().cloned().unwrap_or_default())
    }

    /// La carpeta real de un lugar, ya canónica; 404 si no está o no está disponible.
    fn base(&self, app: &App, id: &str) -> Result<PathBuf, HttpError> {
        let lugar = self.lugares(app).into_iter().find(|l| l.id == id && l.disponible);
        lugar.and_then(|l| fs::canonicalize(l.ruta).ok()).ok_or_else(|| HttpError::new(404, SIN_LUGAR))
    }

    /// Guarda una carpeta como favorita. La ruta es absoluta y la pone el servidor: la de un lugar ya resuelta o, después,
    /// la que dé la ventana de elegir carpeta del sistema; nunca viene de la pantalla. Si ya estaba, devuelve la misma.
    pub fn agregar_favorito(&self, app: &App, ruta: &Path) -> Result<Value, HttpError> {
        let canonica = fs::canonicalize(ruta).ok().filter(|c| c.is_dir()).ok_or_else(|| HttpError::new(404, SIN_CARPETA))?;
        validar_favorito(&canonica, &ocultas(app))?;
        let texto = canonica.to_str().ok_or_else(|| HttpError::new(400, RUTA_MALA))?;
        let nombre = canonica.file_name().unwrap_or(canonica.as_os_str()).to_string_lossy().into_owned();
        self.favoritos.cambiar(|v| {
            let lista = v["favoritos"].as_array_mut().ok_or_else(|| HttpError::interno("favoritos dañados"))?;
            if let Some(ya) = lista.iter().find(|f| f["ruta"] == texto) {
                return Ok(ya.clone());
            }
            let nueva = valor!({ "id": format!("favorito-{}", azar_hex(4)), "nombre": nombre, "ruta": texto });
            lista.push(nueva.clone());
            Ok::<_, HttpError>(nueva)
        })
    }
}

/// El lugar y la ruta que mandó la pantalla, resueltos a una carpeta real dentro de él.
fn destino(app: &App, lugar: &str, ruta: &str) -> Result<PathBuf, HttpError> {
    let partes = partes(ruta)?;
    let base = archivos(app)?.base(app, lugar)?;
    resolver(&base, &partes, &ocultas(app)).ok_or_else(|| HttpError::new(404, SIN_CARPETA))
}

/// Las carpetas que nunca se ven, canónicas: la de datos de Manna (sesiones, claves) y la del perfil del navegador.
fn ocultas(app: &App) -> Vec<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let casa = var("HOME");
    let perfil = [
        var("LOCALAPPDATA").map(|d| d.join(IDENTIFICADOR)),
        casa.as_ref().map(|c| c.join("Library").join("WebKit").join(IDENTIFICADOR)),
    ];
    [Some(app.datos.clone())].into_iter().chain(perfil).flatten().filter_map(|p| fs::canonicalize(p).ok()).collect()
}

/// Una carpeta se puede marcar si no es la raíz del disco del sistema y no está dentro de lo oculto.
fn validar_favorito(canonica: &Path, ocultas: &[PathBuf]) -> Result<(), HttpError> {
    if es_raiz_del_sistema(&canonica.to_string_lossy(), unidad_del_sistema()) {
        return Err(HttpError::new(400, RAIZ_DEL_SISTEMA));
    }
    if ocultas.iter().any(|o| canonica.starts_with(o)) {
        return Err(HttpError::new(404, SIN_CARPETA));
    }
    Ok(())
}

// ---- Lugares: carpetas de la persona y discos externos ----

/// Escritorio, Documentos, Descargas, Imágenes y Videos. `MANNA_LUGARES` (solo pruebas) los cambia por otras carpetas
/// separadas por `:` (`;` en Windows). El id es la posición en la lista de candidatas, existan o no: no se mueve.
fn carpetas() -> Vec<Lugar> {
    let candidatas: Vec<(String, PathBuf)> = match std::env::var_os("MANNA_LUGARES").filter(|v| !v.is_empty()) {
        Some(lista) => std::env::split_paths(&lista).map(|p| (p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()), p)).collect(),
        None => {
            let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
            let casa = var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_default();
            let videos = if cfg!(target_os = "macos") { "Movies" } else { "Videos" };
            [("Desktop", "Escritorio"), ("Documents", "Documentos"), ("Downloads", "Descargas"), ("Pictures", "Imágenes"), (videos, "Videos")]
                .into_iter()
                // En Windows, con OneDrive, esas carpetas suelen vivir dentro de él.
                .map(|(dir, nombre)| {
                    let propia = casa.join(dir);
                    (nombre.to_string(), var("OneDrive").map(|o| o.join(dir)).filter(|o| o.is_dir()).unwrap_or(propia))
                })
                .collect()
        }
    };
    candidatas.into_iter().enumerate().filter(|(_, (_, ruta))| ruta.is_dir())
        .map(|(i, (nombre, ruta))| Lugar { id: format!("lugar-{i}"), nombre, tipo: "carpeta", ruta, disponible: true }).collect()
}

/// Todo almacenamiento externo, no solo lo que el sistema marca como extraíble: un SSD por USB o Thunderbolt casi nunca
/// lo está. `(id, nombre, ruta)`; el id sale del nombre del volumen o de la letra de la unidad.
fn discos() -> Vec<(String, String, PathBuf)> {
    let mut v = if cfg!(windows) { discos_de_windows() } else { discos_de_mac() };
    v.sort();
    v
}

/// Mac: lo que haya montado en `/Volumes`, menos el alias del disco del sistema (un enlace a `/`).
fn discos_de_mac() -> Vec<(String, String, PathBuf)> {
    let entradas = fs::read_dir("/Volumes").into_iter().flatten().flatten();
    entradas.filter_map(|e| {
        let nombre = e.file_name().into_string().ok()?;
        let tipo = e.file_type().ok()?;
        volumen_ofrecido(&nombre, tipo.is_dir(), tipo.is_symlink()).then(|| (format!("disco-{nombre}"), nombre, e.path()))
    }).collect()
}

/// Windows: las unidades con algo dentro que no son la del sistema, con el nombre que ve la persona: «Memoria (E:)».
fn discos_de_windows() -> Vec<(String, String, PathBuf)> {
    let sistema = unidad_del_sistema();
    let Ok(discos) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    discos.iter().filter_map(|d| {
        let montaje = d.mount_point().to_string_lossy().into_owned();
        let letra = letra_de_unidad(&montaje).filter(|l| !l.eq_ignore_ascii_case(&sistema) && d.total_space() > 0)?;
        let etiqueta = d.name().to_string_lossy().into_owned();
        let etiqueta = if etiqueta.is_empty() { if d.is_removable() { "Memoria" } else { "Disco" }.to_string() } else { etiqueta };
        Some((format!("disco-{letra}"), format!("{etiqueta} ({letra}:)"), d.mount_point().to_path_buf()))
    }).collect()
}

/// Una entrada de `/Volumes` se ofrece si es una carpeta de verdad: un enlace es el alias del disco del sistema.
fn volumen_ofrecido(nombre: &str, es_carpeta: bool, es_enlace: bool) -> bool {
    es_carpeta && !es_enlace && !nombre.starts_with('.')
}

/// «C:\», «\\?\C:\» y «C:» dan `C`; cualquier otra cosa (una carpeta dentro de la unidad, una ruta Unix), nada.
fn letra_de_unidad(montaje: &str) -> Option<char> {
    let t = montaje.strip_prefix(r"\\?\").unwrap_or(montaje);
    let b = t.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(&b[2..], b"" | b"\\" | b"/")).then(|| b[0] as char)
}

fn unidad_del_sistema() -> char {
    std::env::var("SystemDrive").ok().and_then(|d| d.chars().next()).filter(char::is_ascii_alphabetic).unwrap_or('C')
}

/// ¿Es esta ruta canónica la raíz del disco del sistema? En Mac, `/` y su volumen de datos; en Windows, su unidad.
fn es_raiz_del_sistema(canonica: &str, sistema: char) -> bool {
    match letra_de_unidad(canonica) {
        Some(letra) => letra.eq_ignore_ascii_case(&sistema),
        None => matches!(canonica, "/" | "/System/Volumes/Data"),
    }
}

/// Una consulta cada 2 s comparada con la anterior (sección 6: empezar simple). Al cambiar, solo la ventana principal
/// recibe el aviso y vuelve a pedir los lugares.
async fn vigilar_discos(app: App) {
    let mut antes: Option<Vec<(String, String)>> = None;
    let mut pulso = tokio::time::interval(Duration::from_secs(2));
    loop {
        pulso.tick().await;
        let ahora = tokio::task::spawn_blocking(|| discos().into_iter().map(|(id, nombre, _)| (id, nombre)).collect::<Vec<_>>()).await.unwrap_or_default();
        if antes.as_ref().is_some_and(|a| *a != ahora) {
            app.tiempo_real.avisar_ventana(valor!({ "archivos": "memorias" }));
        }
        antes = Some(ahora);
    }
}

/// Lo libre y el tamaño del disco donde está `dir` (`/api/system/disk`): el de punto de montaje más largo que lo contiene.
pub fn espacio(dir: &Path) -> Option<(u64, u64)> {
    let canonica = fs::canonicalize(dir).ok()?;
    let texto = canonica.to_string_lossy();
    let dir = Path::new(texto.strip_prefix(r"\\?\").unwrap_or(&texto));
    let discos = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let d = discos.iter().filter(|d| dir.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len())?;
    Some((d.available_space(), d.total_space()))
}

// ---- Rutas y carpetas ----

/// La ruta relativa que manda la pantalla, partida en nombres: sin `..`, sin raíces, sin `\` ni caracteres de control.
fn partes(ruta: &str) -> Result<Vec<&str>, HttpError> {
    if ruta.is_empty() {
        return Ok(vec![]);
    }
    let mala = |n: &str| n.is_empty() || n == "." || n == ".." || n.chars().any(|c| c == '\\' || c.is_control() || (cfg!(windows) && c == ':'));
    if ruta.len() > 4096 || ruta.split('/').any(mala) {
        return Err(HttpError::new(400, RUTA_MALA));
    }
    Ok(ruta.split('/').collect())
}

/// `partes` dentro de `base` (canónica): la carpeta real, o `None` si no existe, no es una carpeta, es oculta, o por un
/// enlace saldría del lugar.
fn resolver(base: &Path, partes: &[&str], ocultas: &[PathBuf]) -> Option<PathBuf> {
    let mut actual = base.to_path_buf();
    for nombre in partes {
        actual.push(nombre);
        if oculto(nombre, &fs::symlink_metadata(&actual).ok()?) {
            return None;
        }
    }
    let real = fs::canonicalize(actual).ok()?;
    let dentro = real.strip_prefix(base).ok()?;
    let escondida = dentro.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) || ocultas.iter().any(|o| real.starts_with(o));
    (real.is_dir() && !escondida).then_some(real)
}

struct Fila {
    nombre: String,
    carpeta: bool,
    tipo: Option<&'static str>,
    tamano: Option<u64>,
    nube: bool,
}

/// Una página de `partes` dentro de `base`: carpetas primero, luego por nombre; `tipo` filtra los archivos, no las carpetas.
fn recorrer(base: &Path, partes: &[&str], ocultas: &[PathBuf], desde: usize, max: usize, tipo: Option<&str>) -> Result<Value, HttpError> {
    let sin_carpeta = || HttpError::new(404, SIN_CARPETA);
    let dir = resolver(base, partes, ocultas).ok_or_else(sin_carpeta)?;
    let mut filas = Vec::new();
    for e in fs::read_dir(&dir).map_err(|_| sin_carpeta())?.flatten() {
        let (Ok(nombre), Ok(directa)) = (e.file_name().into_string(), e.metadata()) else { continue };
        // Un enlace se sigue solo si lo que alcanza está dentro del lugar.
        let (ruta, meta) = if directa.is_symlink() {
            let Ok(real) = fs::canonicalize(e.path()) else { continue };
            let Ok(meta) = fs::metadata(&real) else { continue };
            if !real.starts_with(base) { continue }
            (real, meta)
        } else {
            (e.path(), directa.clone())
        };
        let real_nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if oculto(&nombre, &directa) || oculto(&real_nombre, &meta) || ocultas.iter().any(|o| ruta.starts_with(o)) {
            continue;
        }
        let carpeta = meta.is_dir();
        let t = (!carpeta).then(|| tipo_de(&nombre));
        if tipo.is_some_and(|f| !carpeta && t != Some(f)) {
            continue;
        }
        filas.push(Fila { nombre, carpeta, tipo: t, tamano: (!carpeta).then_some(meta.len()), nube: en_la_nube(&meta) });
    }
    filas.sort_by_cached_key(|f| (!f.carpeta, f.nombre.to_lowercase(), f.nombre.clone()));
    let total = filas.len();
    let (inicio, fin) = (desde.min(total), desde.saturating_add(max).min(total));
    let entradas: Vec<Value> = filas[inicio..fin].iter()
        .map(|f| valor!({ "nombre": f.nombre, "carpeta": f.carpeta, "tipo": f.tipo, "tamano": f.tamano, "nube": f.nube }))
        .collect();
    Ok(valor!({ "entradas": entradas, "total": total, "siguiente": (fin < total).then_some(fin) }))
}

/// Qué es un archivo, por su extensión. Las letras del himnario son `.md`: un `.txt` es demasiado corriente para serlo.
fn tipo_de(nombre: &str) -> &'static str {
    match extension_de(nombre).as_str() {
        ".png" | ".jpg" | ".jpeg" | ".gif" | ".webp" => "imagen",
        ".xmm" => "biblia",
        ".md" | ".markdown" => "letra",
        _ => tipo_clip(nombre).unwrap_or("otro"),
    }
}

// ---- Lo oculto y lo que está en la nube ----

const OCULTO: u32 = 0x2;
const DEL_SISTEMA: u32 = 0x4;
const SOLO_EN_LA_NUBE: u32 = 0x40000 | 0x400000; // RECALL_ON_OPEN y RECALL_ON_DATA_ACCESS de OneDrive

fn oculto(nombre: &str, m: &Metadata) -> bool {
    nombre.starts_with('.') || atributos_ocultos(atributos(m)) || marca_oculta_de_mac(m)
}

fn atributos_ocultos(a: u32) -> bool {
    a & (OCULTO | DEL_SISTEMA) != 0
}

/// En Windows, lo que solo está en OneDrive: leerlo lo descargaría, así que nunca se abre.
fn en_la_nube(m: &Metadata) -> bool {
    atributo_en_la_nube(atributos(m))
}

fn atributo_en_la_nube(a: u32) -> bool {
    a & SOLO_EN_LA_NUBE != 0
}

#[cfg(windows)]
fn atributos(m: &Metadata) -> u32 {
    std::os::windows::fs::MetadataExt::file_attributes(m)
}
#[cfg(not(windows))]
fn atributos(_: &Metadata) -> u32 {
    0
}

#[cfg(target_os = "macos")]
fn marca_oculta_de_mac(m: &Metadata) -> bool {
    const UF_HIDDEN: u32 = 0x8000;
    std::os::macos::fs::MetadataExt::st_flags(m) & UF_HIDDEN != 0
}
#[cfg(not(target_os = "macos"))]
fn marca_oculta_de_mac(_: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("manna-archivos-{}", azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }

    fn nombres(v: &Value) -> Vec<String> {
        v["entradas"].as_array().unwrap().iter().map(|e| e["nombre"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn la_ruta_de_la_pantalla_solo_baja() {
        assert_eq!(partes("").unwrap(), Vec::<&str>::new());
        assert_eq!(partes("a/b c/ñ").unwrap(), ["a", "b c", "ñ"]);
        for mala in ["..", "../", "a/../b", "/etc", "a//b", "a/", "./a", "a\\b", "a\0b", "a\nb"] {
            assert_eq!(partes(mala).unwrap_err().1, RUTA_MALA, "{mala:?}");
        }
        assert!(partes(&"a/".repeat(3000)).is_err());
    }

    #[test]
    fn cual_es_el_disco_del_sistema() {
        assert_eq!(letra_de_unidad(r"C:\"), Some('C'));
        assert_eq!(letra_de_unidad(r"\\?\e:\"), Some('e'));
        assert_eq!(letra_de_unidad("D:"), Some('D'));
        for no in [r"C:\Users", "/", "/Volumes/X", "", "CC:\\", r"\\servidor\recurso"] {
            assert_eq!(letra_de_unidad(no), None, "{no:?}");
        }
        assert!(es_raiz_del_sistema("/", 'C') && es_raiz_del_sistema("/System/Volumes/Data", 'C'));
        assert!(es_raiz_del_sistema(r"\\?\C:\", 'C') && es_raiz_del_sistema(r"c:\", 'C'));
        for no in [r"E:\", r"C:\Users", "/Users", "/Volumes/AngelSSD"] {
            assert!(!es_raiz_del_sistema(no, 'C'), "{no:?}");
        }
        // En /Volumes, el alias del disco del sistema es un enlace: no se ofrece, ni lo oculto ni lo que no es carpeta.
        assert!(volumen_ofrecido("AngelSSD", true, false));
        assert!(!volumen_ofrecido("Macintosh HD", true, true));
        assert!(!volumen_ofrecido(".timemachine", true, false) && !volumen_ofrecido("suelto.txt", false, false));
    }

    #[test]
    fn oculto_y_en_la_nube_de_windows() {
        assert!(atributos_ocultos(0x2) && atributos_ocultos(0x4 | 0x10) && !atributos_ocultos(0x10 | 0x20));
        assert!(atributo_en_la_nube(0x400000) && atributo_en_la_nube(0x40000 | 0x20) && !atributo_en_la_nube(0x20 | 0x10));
    }

    #[test]
    fn el_tipo_sale_de_la_extension() {
        assert_eq!(
            ["a.PNG", "a.jpeg", "a.mp4", "a.MP3", "RV.xmm", "letra.md", "notas.txt", "sin-extension"].map(tipo_de),
            ["imagen", "imagen", "video", "audio", "biblia", "letra", "otro", "otro"]
        );
    }

    #[test]
    fn una_ruta_no_sale_del_lugar_ni_toca_lo_oculto() {
        let lugar = temporal();
        let fuera = temporal();
        let datos = lugar.join("datos");
        fs::create_dir_all(datos.join("perfil")).unwrap();
        fs::create_dir_all(lugar.join("fotos/viejas")).unwrap();
        fs::create_dir_all(lugar.join(".git")).unwrap();
        let ocultas = [datos.clone()];

        assert_eq!(resolver(&lugar, &[], &ocultas), Some(lugar.clone()));
        assert_eq!(resolver(&lugar, &["fotos", "viejas"], &ocultas), Some(lugar.join("fotos/viejas")));
        for no in [&["no-existe"][..], &["datos"], &["datos", "perfil"], &[".git"]] {
            assert_eq!(resolver(&lugar, no, &ocultas), None, "{no:?}");
        }
        fs::write(lugar.join("a.txt"), "").unwrap();
        assert_eq!(resolver(&lugar, &["a.txt"], &ocultas), None, "un archivo no es una carpeta");

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&fuera, lugar.join("afuera")).unwrap();
            symlink(lugar.join("fotos"), lugar.join("atajo")).unwrap();
            symlink(&datos, lugar.join("a-datos")).unwrap();
            assert_eq!(resolver(&lugar, &["afuera"], &ocultas), None);
            assert_eq!(resolver(&lugar, &["a-datos"], &ocultas), None);
            assert_eq!(resolver(&lugar, &["atajo"], &ocultas), Some(lugar.join("fotos")));
            // Un enlace del que se entra y se sale por dentro tampoco escapa.
            symlink(&fuera, lugar.join("fotos/viejas/salida")).unwrap();
            assert_eq!(resolver(&lugar, &["fotos", "viejas", "salida"], &ocultas), None);
        }
        fs::remove_dir_all(&lugar).unwrap();
        fs::remove_dir_all(&fuera).unwrap();
    }

    #[test]
    fn recorre_por_paginas_con_carpetas_primero_y_filtro() {
        let lugar = temporal();
        for c in ["b", "A"] {
            fs::create_dir(lugar.join(c)).unwrap();
        }
        for i in 0..5 {
            fs::write(lugar.join(format!("f{i}.txt")), "x").unwrap();
        }
        fs::write(lugar.join("foto.png"), "x").unwrap();
        fs::write(lugar.join(".oculto"), "x").unwrap();
        fs::create_dir(lugar.join("datos")).unwrap();
        let ocultas = [lugar.join("datos")];

        let p = recorrer(&lugar, &[], &ocultas, 0, 4, None).unwrap();
        assert_eq!(nombres(&p), ["A", "b", "f0.txt", "f1.txt"]);
        assert_eq!((p["total"].as_u64(), p["siguiente"].as_u64()), (Some(8), Some(4)));
        let u = recorrer(&lugar, &[], &ocultas, 4, 4, None).unwrap();
        assert_eq!(nombres(&u), ["f2.txt", "f3.txt", "f4.txt", "foto.png"]);
        assert!(u["siguiente"].is_null());
        assert!(nombres(&recorrer(&lugar, &[], &ocultas, usize::MAX, 4, None).unwrap()).is_empty());

        let solo_imagenes = recorrer(&lugar, &[], &ocultas, 0, 100, Some("imagen")).unwrap();
        assert_eq!(nombres(&solo_imagenes), ["A", "b", "foto.png"]);
        let foto = &solo_imagenes["entradas"][2];
        assert_eq!((foto["tipo"].as_str(), foto["tamano"].as_u64(), foto["nube"].as_bool()), (Some("imagen"), Some(1), Some(false)));
        assert_eq!(recorrer(&lugar, &["no"], &ocultas, 0, 4, None).unwrap_err().0.as_u16(), 404);
        fs::remove_dir_all(&lugar).unwrap();
    }

    #[test]
    fn la_raiz_del_sistema_y_lo_oculto_no_se_marcan() {
        let datos = temporal();
        let otra = temporal();
        assert_eq!(validar_favorito(Path::new("/"), &[]).unwrap_err().1, RAIZ_DEL_SISTEMA);
        assert_eq!(validar_favorito(&datos.join("perfil"), std::slice::from_ref(&datos)).unwrap_err().0.as_u16(), 404);
        assert_eq!(validar_favorito(&datos, std::slice::from_ref(&datos)).unwrap_err().0.as_u16(), 404);
        assert!(validar_favorito(&otra, std::slice::from_ref(&datos)).is_ok());
        fs::remove_dir_all(&datos).unwrap();
        fs::remove_dir_all(&otra).unwrap();
    }

    #[test]
    fn el_espacio_del_disco_de_una_carpeta() {
        let dir = temporal();
        let (libre, total) = espacio(&dir).expect("el disco de la carpeta temporal");
        assert!(total > 0 && libre <= total);
        assert_eq!(espacio(&dir.join("no-existe")), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
