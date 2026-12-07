//! El explorador de archivos (E8, partes 1 y 2, y los favoritos que pidió el dueño el 2026-12-06): los lugares (carpetas
//! de la persona, discos externos y favoritos), recorrer carpetas por páginas y marcar favoritos. Solo para la ventana
//! principal (sección 6 del plan, regla 1). La pantalla nunca manda una ruta del equipo: manda un lugar y una ruta
//! relativa a él, y el servidor la resuelve y comprueba que siga dentro (regla 3: sin enlaces que salgan, y sin la
//! carpeta de datos, el perfil del navegador ni lo oculto).
use crate::{
    azar_hex,
    almacen::Almacen,
    http::{json, Ctx, HttpError},
    modulos::{
        medios::clips::{extension_de, tipo_clip},
        sistema,
    },
    texto_js,
    tiempo_real::parametro,
    App,
};
use axum::{extract::State, http::Uri, response::Response, routing::get, Router};
use serde_json::{json as valor, Value};
use std::{
    fs::{self, Metadata},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::Semaphore, time::MissedTickBehavior};
use unicode_normalization::UnicodeNormalization;

mod importar;
mod miniatura;

const SOLO_VENTANA: &str = "El explorador solo funciona en la ventana principal de Manna.";
const SIN_LUGAR: &str = "Ese lugar ya no está.";
const RUTA_MALA: &str = "Esa ruta no es válida.";
const SIN_CARPETA: &str = "Esa carpeta ya no está.";
const SIN_ARCHIVO: &str = "Ese archivo ya no está.";
const RAIZ_DEL_SISTEMA: &str = "El disco del sistema entero no se puede marcar: elige una carpeta dentro de él.";
const CASA_ENTERA: &str = "La carpeta personal entera no se puede marcar: elige una carpeta dentro de ella.";
const DEMASIADOS: &str = "Ya hay 50 favoritos: quita alguno para añadir otro.";
const TIPO_MALO: &str = "Ese tipo de archivo no es válido.";
const POR_PAGINA: usize = 100;
const TOPE_PAGINA: usize = 500;
/// Lo que se lee de una carpeta antes de rendirse: una carpeta de millones de archivos no puede dejar a Manna esperando.
const TOPE_LEIDAS: usize = 20_000;
const TOPE_FAVORITOS: usize = 50;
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
    /// Las miniaturas en preparación: no más de `miniatura::A_LA_VEZ` a la vez.
    miniaturas: Arc<Semaphore>,
    /// Los ffmpeg de miniaturas que están corriendo, para cerrarlos al apagar Manna.
    vivos: Mutex<miniatura::Vivos>,
}

pub fn registrar(app: &App) -> Router<App> {
    let servicio = Arc::new(Archivos { favoritos: app.almacen("archivos", valor!({ "favoritos": [] })), miniaturas: Arc::new(Semaphore::new(miniatura::A_LA_VEZ)), vivos: Mutex::default() });
    app.dar_servicio(servicio.clone());
    app.al_cerrar(move |_| miniatura::cerrar(&servicio.vivos));
    tokio::spawn(vigilar_discos(app.clone()));
    app.accion("archivos.favorito", None, |app, ctx, d| async move {
        solo_ventana(&ctx)?;
        let (lugar, ruta) = (texto_js(&d["lugar"]), texto_js(&d["ruta"]));
        let f = tokio::task::spawn_blocking(move || {
            let destino = destino(&app, &lugar, &ruta)?;
            archivos(&app)?.agregar_favorito(&app, &destino)
        })
        .await
        .map_err(HttpError::interno)??;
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
    // «Añadir una carpeta…»: la ventana del sistema de `system.contentPick`. Lo que la persona elige es decisión suya, pero
    // pasa por las mismas validaciones que cualquier favorito (raíz, carpeta personal, oculto, datos y perfil).
    app.accion("archivos.favoritoElegir", None, |app, ctx, _| async move {
        solo_ventana(&ctx)?;
        let inicio = casa().map_or_else(|| "/".into(), |c| c.to_string_lossy().into_owned());
        let Some(elegida) = sistema::elegir_carpeta(inicio, "Elige una carpeta para tenerla a mano en el Explorador de Manna").await? else { return Ok(Value::Null) };
        let ruta = PathBuf::from(elegida);
        if !ruta.is_absolute() {
            return Err(HttpError::new(400, RUTA_MALA));
        }
        let f = tokio::task::spawn_blocking(move || archivos(&app)?.agregar_favorito(&app, &ruta)).await.map_err(HttpError::interno)??;
        Ok(valor!({ "id": f["id"], "nombre": f["nombre"], "tipo": "favorito", "disponible": true }))
    });
    app.accion("archivos.importar", None, importar::importar);
    Router::new()
        .route("/api/archivos/lugares", get(lugares_http))
        .route("/api/archivos", get(listado_http))
        .route("/api/archivos/miniatura", get(miniatura::miniatura))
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
        recorrer(&base, &partes, &ocultas(&app), desde, max, tipo.as_deref(), TOPE_LEIDAS)
    });
    Ok(json(pagina.await.map_err(HttpError::interno)??))
}

impl Archivos {
    /// Todo lo que se ofrece, para la lista de la pantalla.
    fn lugares(&self, app: &App) -> Vec<Lugar> {
        let ocultas = ocultas(app);
        let mut v = carpetas();
        v.extend(discos());
        v.extend(self.favoritos().iter().filter_map(favorito_como_lugar).map(|mut l| {
            l.disponible = abrir(&l, &ocultas).is_some();
            l
        }));
        v
    }

    /// Solo el lugar pedido: no se resuelven los demás discos ni favoritos en cada llamada.
    fn lugar(&self, id: &str) -> Option<Lugar> {
        match id.split_once('-')?.0 {
            "lugar" => carpetas().into_iter().find(|l| l.id == id),
            "disco" => discos().into_iter().find(|l| l.id == id),
            "favorito" => self.favoritos().iter().filter_map(favorito_como_lugar).find(|l| l.id == id),
            _ => None,
        }
    }

    fn favoritos(&self) -> Vec<Value> {
        self.favoritos.con(|v| v["favoritos"].as_array().cloned().unwrap_or_default())
    }

    /// La carpeta real de un lugar, ya canónica; 404 si no está o no se puede abrir.
    fn base(&self, app: &App, id: &str) -> Result<PathBuf, HttpError> {
        self.lugar(id).and_then(|l| abrir(&l, &ocultas(app))).ok_or_else(|| HttpError::new(404, SIN_LUGAR))
    }

    /// Guarda una carpeta como favorita. La ruta es absoluta y la pone el servidor: la de un lugar ya resuelta o, después,
    /// la que dé la ventana de elegir carpeta del sistema; nunca viene de la pantalla. Si ya estaba, devuelve la misma.
    pub fn agregar_favorito(&self, app: &App, ruta: &Path) -> Result<Value, HttpError> {
        let canonica = fs::canonicalize(ruta).ok().filter(|c| c.is_dir()).ok_or_else(|| HttpError::new(404, SIN_CARPETA))?;
        validar_favorito(&canonica, &ocultas(app))?;
        let texto = canonica.to_str().ok_or_else(|| HttpError::new(400, RUTA_MALA))?;
        let nombre = nombre_de_ruta(texto);
        self.favoritos.cambiar(|v| {
            let lista = v["favoritos"].as_array_mut().ok_or_else(|| HttpError::interno("favoritos dañados"))?;
            if let Some(ya) = lista.iter().find(|f| f["ruta"] == texto) {
                return Ok(ya.clone());
            }
            if lista.len() >= TOPE_FAVORITOS {
                return Err(HttpError::new(409, DEMASIADOS));
            }
            let nueva = valor!({ "id": format!("favorito-{}", azar_hex(4)), "nombre": nombre, "ruta": texto });
            lista.push(nueva.clone());
            Ok(nueva)
        })
    }
}

fn favorito_como_lugar(f: &Value) -> Option<Lugar> {
    Some(Lugar { id: f["id"].as_str()?.into(), nombre: f["nombre"].as_str()?.into(), tipo: "favorito", ruta: PathBuf::from(f["ruta"].as_str()?), disponible: false })
}

/// La carpeta canónica de un lugar si se puede abrir. Los discos y los favoritos se revalidan en cada uso, porque
/// pueden haber cambiado desde que se ofrecieron: un favorito solo vale mientras su ruta siga siendo la canónica (si
/// ahora es un enlace, o alguna carpeta de su camino lo es, ya no es la carpeta que la persona marcó).
fn abrir(l: &Lugar, ocultas: &[PathBuf]) -> Option<PathBuf> {
    let canonica = fs::canonicalize(&l.ruta).ok().filter(|c| c.is_dir())?;
    let vale = match l.tipo {
        "carpeta" => true,
        "disco" => validar_favorito(&canonica, ocultas).is_ok(),
        _ => canonica == l.ruta && validar_favorito(&canonica, ocultas).is_ok(),
    };
    vale.then_some(canonica)
}

/// El lugar y la ruta que mandó la pantalla, resueltos a una carpeta real dentro de él.
fn destino(app: &App, lugar: &str, ruta: &str) -> Result<PathBuf, HttpError> {
    let partes = partes(ruta)?;
    let base = archivos(app)?.base(app, lugar)?;
    resolver(&base, &partes, &ocultas(app)).ok_or_else(|| HttpError::new(404, SIN_CARPETA))
}

fn var(nombre: &str) -> Option<PathBuf> {
    std::env::var_os(nombre).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn casa() -> Option<PathBuf> {
    var("HOME").or_else(|| var("USERPROFILE"))
}

/// Las carpetas que nunca se ven, canónicas: la de datos de Manna (sesiones, claves) y las del perfil del navegador, que
/// las vistas web guardan según el sistema: `AppData\Local` en Windows y varias de `Library` en Mac.
fn ocultas(app: &App) -> Vec<PathBuf> {
    let casa = casa();
    let local = var("LOCALAPPDATA").or_else(|| casa.as_ref().map(|c| c.join("AppData").join("Local")));
    let biblioteca = ["WebKit", "HTTPStorages", "Caches", "Application Support"].map(|d| casa.as_ref().map(|c| c.join("Library").join(d)));
    let perfiles = std::iter::once(local).chain(biblioteca).flatten().map(|d| d.join(IDENTIFICADOR));
    std::iter::once(app.datos.clone()).chain(perfiles).filter_map(|p| fs::canonicalize(p).ok()).collect()
}

/// Una carpeta se puede marcar si no es la raíz del disco del sistema ni la carpeta personal entera, no es oculta ni está
/// dentro de algo oculto (un camino con un nombre con punto, la carpeta de datos o el perfil del navegador).
fn validar_favorito(canonica: &Path, ocultas: &[PathBuf]) -> Result<(), HttpError> {
    let texto = canonica.to_string_lossy();
    if es_raiz_del_sistema(&texto, unidad_del_sistema()) {
        return Err(HttpError::new(400, RAIZ_DEL_SISTEMA));
    }
    if casa().and_then(|c| fs::canonicalize(c).ok()).is_some_and(|c| c == canonica) {
        return Err(HttpError::new(400, CASA_ENTERA));
    }
    // La raíz de una unidad de Windows lleva los atributos Oculto y Sistema: esa no cuenta.
    let marcada = letra_de_unidad(&texto).is_none()
        && (fs::symlink_metadata(canonica).ok().is_none_or(|m| oculto("", &m))
            // También lo que cuelga de una carpeta oculta (`~/Library/Caches/…`, `AppData\Local\…`), no solo ella.
            || ancestros_a_mirar(canonica).into_iter().any(|a| fs::symlink_metadata(a).ok().is_none_or(|m| oculto("", &m))));
    let con_punto = canonica.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
    if marcada || con_punto || ocultas.iter().any(|o| canonica.starts_with(o)) {
        return Err(HttpError::new(404, SIN_CARPETA));
    }
    Ok(())
}

/// Los ancestros de una carpeta (sin ella) cuya marca de oculto importa: todos menos los de primer y segundo nivel
/// (`/private`, `C:\Users`: el sistema los marca así y cuelga de ellos todo), que no dicen nada de lo que hay dentro.
fn ancestros_a_mirar(canonica: &Path) -> Vec<&Path> {
    canonica.ancestors().skip(1).filter(|a| a.components().count() > 3).collect()
}

/// El nombre que ve la persona de una carpeta marcada: el de la carpeta, o el de la unidad si es su raíz.
fn nombre_de_ruta(canonica: &str) -> String {
    match letra_de_unidad(canonica) {
        Some(letra) => format!("Disco ({letra}:)"),
        None => Path::new(canonica).file_name().map_or_else(|| "Disco".into(), |n| n.to_string_lossy().nfc().collect()),
    }
}

// ---- Lugares: carpetas de la persona y discos externos ----

/// Escritorio, Documentos, Descargas, Imágenes y Videos. `MANNA_LUGARES` (solo pruebas) los cambia por otras carpetas
/// separadas por `:` (`;` en Windows). El id es la posición en la lista de candidatas, existan o no: no se mueve.
fn carpetas() -> Vec<Lugar> {
    let candidatas: Vec<(String, PathBuf)> = match std::env::var_os("MANNA_LUGARES").filter(|v| !v.is_empty()) {
        Some(lista) => std::env::split_paths(&lista).map(|p| (p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()), p)).collect(),
        None => estandar(casa().as_deref(), var("OneDrive").as_deref(), if cfg!(target_os = "macos") { "Movies" } else { "Videos" }),
    };
    candidatas.into_iter().enumerate().filter(|(_, (_, ruta))| ruta.is_dir())
        .map(|(i, (nombre, ruta))| Lugar { id: format!("lugar-{i}"), nombre, tipo: "carpeta", ruta, disponible: true }).collect()
}

/// Las cinco carpetas de siempre dentro de la carpeta personal; sin ella no hay ninguna (nunca rutas relativas a donde
/// esté corriendo Manna). En Windows, con OneDrive, suelen vivir dentro de él.
fn estandar(casa: Option<&Path>, onedrive: Option<&Path>, videos: &str) -> Vec<(String, PathBuf)> {
    let Some(casa) = casa else { return vec![] };
    [("Desktop", "Escritorio"), ("Documents", "Documentos"), ("Downloads", "Descargas"), ("Pictures", "Imágenes"), (videos, "Videos")]
        .into_iter()
        .map(|(dir, nombre)| (nombre.to_string(), onedrive.map(|o| o.join(dir)).filter(|o| o.is_dir()).unwrap_or_else(|| casa.join(dir))))
        .collect()
}

/// Todo almacenamiento externo, no solo lo que el sistema marca como extraíble: un SSD por USB o Thunderbolt casi nunca
/// lo está. Se le pregunta a `sysinfo`, que en Mac no lista los volúmenes de red ni los internos (`Recovery`) y en Windows
/// da las unidades. Se descartan los discos de red, los ocultos y los que por dentro son la raíz del disco del sistema
/// (una unidad creada con `subst`). El id sale de un resumen del punto de montaje: el nombre del volumen puede llevar
/// `+`, `&`, `%` o cualquier cosa que rompa una dirección.
fn discos() -> Vec<Lugar> {
    let Ok(lista) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    let sistema = unidad_del_sistema();
    let mut v: Vec<Lugar> = lista.iter().filter_map(|d| {
        let montaje = d.mount_point();
        let texto = montaje.to_string_lossy();
        let nombre = nombre_de_disco(&texto, &d.name().to_string_lossy(), d.is_removable(), sistema)?;
        let ofrecido = d.total_space() > 0
            && !es_de_red(&d.file_system().to_string_lossy())
            && fs::symlink_metadata(montaje).is_ok_and(|m| !marca_oculta_de_mac(&m))
            && fs::canonicalize(montaje).is_ok_and(|c| !es_raiz_del_sistema(&c.to_string_lossy(), sistema));
        ofrecido.then(|| Lugar { id: format!("disco-{}", huella(&texto)), nombre, tipo: "disco", ruta: montaje.to_path_buf(), disponible: true })
    }).collect();
    v.sort_by(|a, b| (&a.nombre, &a.id).cmp(&(&b.nombre, &b.id)));
    v
}

/// El nombre de un disco si su punto de montaje es el de uno externo: en Windows, cualquier unidad que no sea la del
/// sistema, como «Memoria (E:)»; en Mac, una carpeta directa de `/Volumes` que no sea oculta.
fn nombre_de_disco(montaje: &str, etiqueta: &str, extraible: bool, sistema: char) -> Option<String> {
    if let Some(letra) = letra_de_unidad(montaje) {
        let nombre = if etiqueta.is_empty() { if extraible { "Memoria" } else { "Disco" } } else { etiqueta };
        return (!letra.eq_ignore_ascii_case(&sistema)).then(|| format!("{nombre} ({letra}:)"));
    }
    let nombre = montaje.strip_prefix("/Volumes/")?;
    (!nombre.is_empty() && !nombre.contains('/') && !nombre.starts_with('.')).then(|| nombre.nfc().collect())
}

/// Un volumen de red (SMB, NFS, AFP, WebDAV…): mirarlo puede dejar a Manna esperando una red que no contesta.
fn es_de_red(sistema_de_archivos: &str) -> bool {
    let f = sistema_de_archivos.to_ascii_lowercase();
    ["smbfs", "nfs", "nfs4", "afpfs", "webdav", "davfs", "cifs", "ftp", "autofs", "sshfs"].contains(&f.trim_start_matches("fuse."))
}

/// Ocho cifras hexadecimales que salen del texto: el mismo punto de montaje da siempre el mismo id.
fn huella(texto: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, texto.as_bytes()).as_ref()[..4].iter().map(|b| format!("{b:02x}")).collect()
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
    // Si una consulta tarda, no se acumulan las siguientes: se vuelve a esperar 2 s.
    pulso.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        pulso.tick().await;
        let ahora = tokio::task::spawn_blocking(|| discos().into_iter().map(|l| (l.id, l.nombre)).collect::<Vec<_>>()).await.unwrap_or_default();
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
/// enlace saldría del lugar o entraría en algo oculto.
fn resolver(base: &Path, partes: &[&str], ocultas: &[PathBuf]) -> Option<PathBuf> {
    resolver_entrada(base, partes, ocultas).filter(|r| r.is_dir())
}

/// Lo mismo, pero sea lo que sea (carpeta o archivo): para abrir un archivo, con las mismas reglas que para listar.
fn resolver_entrada(base: &Path, partes: &[&str], ocultas: &[PathBuf]) -> Option<PathBuf> {
    let mut actual = base.to_path_buf();
    for nombre in partes {
        actual.push(nombre);
        if oculto(nombre, &fs::symlink_metadata(&actual).ok()?) {
            return None;
        }
    }
    let real = fs::canonicalize(actual).ok()?;
    (!escondida(base, &real, ocultas)).then_some(real)
}

/// ¿Está `real` (canónica) fuera de `base`, dentro de lo oculto, o alguno de sus niveles bajo `base` es oculto? Mira cada
/// nivel con su nombre y con las marcas del sistema: un enlace llega por otro camino que el que tenía a la vista.
fn escondida(base: &Path, real: &Path, ocultas: &[PathBuf]) -> bool {
    let Ok(dentro) = real.strip_prefix(base) else { return true };
    let mut actual = base.to_path_buf();
    ocultas.iter().any(|o| real.starts_with(o))
        || dentro.components().any(|c| {
            actual.push(c);
            fs::symlink_metadata(&actual).ok().is_none_or(|m| oculto(&c.as_os_str().to_string_lossy(), &m))
        })
}

struct Fila {
    nombre: String,
    carpeta: bool,
    tipo: Option<&'static str>,
    tamano: Option<u64>,
    nube: bool,
}

/// Una página de `partes` dentro de `base`: carpetas primero, luego por nombre; `tipo` filtra los archivos, no las carpetas.
fn recorrer(base: &Path, partes: &[&str], ocultas: &[PathBuf], desde: usize, max: usize, tipo: Option<&str>, leer_max: usize) -> Result<Value, HttpError> {
    let sin_carpeta = || HttpError::new(404, SIN_CARPETA);
    let dir = resolver(base, partes, ocultas).ok_or_else(sin_carpeta)?;
    let mut filas = Vec::new();
    let (mut leidas, mut truncado) = (0, false);
    for e in fs::read_dir(&dir).map_err(|_| sin_carpeta())?.flatten() {
        if leidas == leer_max {
            truncado = true;
            break;
        }
        leidas += 1;
        let (Ok(nombre), Ok(directa)) = (e.file_name().into_string(), e.metadata()) else { continue };
        // Un enlace (o una unión de Windows) se sigue solo si lo que alcanza está dentro del lugar y no es oculto.
        let (ruta, meta) = if directa.is_symlink() || es_union(directa.is_dir(), atributos(&directa)) {
            let Ok(real) = fs::canonicalize(e.path()) else { continue };
            let Ok(meta) = fs::metadata(&real) else { continue };
            if escondida(base, &real, ocultas) { continue }
            (real, meta)
        } else {
            (e.path(), directa.clone())
        };
        if oculto(&nombre, &directa) || ocultas.iter().any(|o| ruta.starts_with(o)) {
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
    Ok(valor!({ "entradas": entradas, "total": total, "siguiente": (fin < total).then_some(fin), "truncado": truncado }))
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
const PUNTO_DE_REANALISIS: u32 = 0x400;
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

/// Una carpeta con punto de reanálisis de Windows (una unión de `mklink /J`, o una carpeta de OneDrive) se resuelve como un
/// enlace antes de mostrarla. Los archivos no: los de OneDrive también lo llevan y resolverlos no hace falta.
fn es_union(es_carpeta: bool, atributos: u32) -> bool {
    es_carpeta && atributos & PUNTO_DE_REANALISIS != 0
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

    /// En un Windows sin RUNNER_TEMP ni MANNA_PRUEBA_TEMP, %TEMP% cuelga de AppData (oculta) y ahí un favorito se rechaza a
    /// propósito: las pruebas que marcan favoritos se saltan diciéndolo.
    fn sin_favoritos() -> bool {
        let fuera = std::env::var_os("RUNNER_TEMP").is_some() || std::env::var_os("MANNA_PRUEBA_TEMP").is_some();
        let sin = cfg!(windows) && !fuera && std::env::temp_dir().components().any(|c| c.as_os_str().eq_ignore_ascii_case("AppData"));
        if sin {
            eprintln!("saltada: %TEMP% cuelga de AppData (oculta); pon MANNA_PRUEBA_TEMP");
        }
        sin
    }

    fn temporal() -> PathBuf {
        // En Windows, %TEMP% cuelga de AppData, que está oculta, y ahí un favorito se rechaza a propósito: GitHub da
        // RUNNER_TEMP, fuera de ella; en otro Windows, MANNA_PRUEBA_TEMP.
        let base = std::env::var_os("RUNNER_TEMP").or_else(|| std::env::var_os("MANNA_PRUEBA_TEMP")).map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("manna-archivos-{}", azar_hex(6)));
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
    }

    #[test]
    fn que_discos_se_ofrecen_y_con_que_nombre() {
        let nombre = |m, e, x| nombre_de_disco(m, e, x, 'C');
        assert_eq!(nombre("/Volumes/AngelSSD", "", false).as_deref(), Some("AngelSSD"));
        // El nombre de un volumen de Mac viene descompuesto (n + tilde): se ve como una sola «ñ».
        assert_eq!(nombre("/Volumes/n\u{303}", "", false).as_deref(), Some("\u{f1}"));
        for no in ["/", "/System/Volumes/Data", "/Volumes/", "/Volumes/.timemachine", "/Volumes/a/b", "/Users/x", ""] {
            assert_eq!(nombre(no, "", false), None, "{no:?}");
        }
        assert_eq!(nombre(r"E:\", "Datos", false).as_deref(), Some("Datos (E:)"));
        assert_eq!(nombre(r"E:\", "", true).as_deref(), Some("Memoria (E:)"));
        assert_eq!(nombre(r"d:\", "", false).as_deref(), Some("Disco (d:)"));
        assert_eq!((nombre(r"C:\", "Windows", false), nombre(r"c:\", "", false)), (None, None));
    }

    #[test]
    fn los_discos_de_red_no_se_ofrecen() {
        for red in ["smbfs", "NFS", "afpfs", "webdav", "autofs", "fuse.sshfs", "cifs"] {
            assert!(es_de_red(red), "{red}");
        }
        for local in ["apfs", "hfs", "exfat", "msdos", "NTFS", "ufsd_NTFS", "macfuse", ""] {
            assert!(!es_de_red(local), "{local}");
        }
    }

    #[test]
    fn el_id_de_un_disco_es_seguro_y_estable() {
        let id = huella("/Volumes/R+&%20 ñ");
        assert_eq!(id.len(), 8);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(id, huella("/Volumes/R+&%20 ñ"));
        assert_ne!(id, huella("/Volumes/otro"));
    }

    #[test]
    fn nombre_de_una_carpeta_marcada() {
        assert_eq!(nombre_de_ruta("/Volumes/AngelSSD/fotos"), "fotos");
        assert_eq!(nombre_de_ruta(r"\\?\E:\"), "Disco (E:)");
        assert_eq!(nombre_de_ruta(r"D:\"), "Disco (D:)");
        assert_eq!(nombre_de_ruta("/Volumes/n\u{303}"), "\u{f1}");
    }

    #[test]
    fn sin_carpeta_personal_no_hay_lugares_ni_rutas_relativas() {
        assert!(estandar(None, None, "Movies").is_empty());
        let casa = temporal();
        let nombres: Vec<_> = estandar(Some(&casa), None, "Movies").into_iter().map(|(n, r)| (n, r.file_name().unwrap().to_string_lossy().into_owned())).collect();
        assert_eq!(nombres[0], ("Escritorio".to_string(), "Desktop".to_string()));
        assert_eq!(nombres[4], ("Videos".to_string(), "Movies".to_string()));
        // Con OneDrive, la carpeta que existe allí gana a la de la carpeta personal.
        let onedrive = temporal();
        fs::create_dir(onedrive.join("Desktop")).unwrap();
        let e = estandar(Some(&casa), Some(&onedrive), "Videos");
        assert_eq!((e[0].1.clone(), e[1].1.clone()), (onedrive.join("Desktop"), casa.join("Documents")));
        fs::remove_dir_all(&casa).unwrap();
        fs::remove_dir_all(&onedrive).unwrap();
    }

    #[test]
    fn una_union_de_windows_se_trata_como_enlace_pero_un_archivo_de_onedrive_no() {
        assert!(es_union(true, 0x400 | 0x10) && es_union(true, 0x400));
        assert!(!es_union(false, 0x400 | 0x400000), "un archivo de OneDrive también es un punto de reanálisis");
        assert!(!es_union(true, 0x10));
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

        let p = recorrer(&lugar, &[], &ocultas, 0, 4, None, 100).unwrap();
        assert_eq!(nombres(&p), ["A", "b", "f0.txt", "f1.txt"]);
        assert_eq!((p["total"].as_u64(), p["siguiente"].as_u64()), (Some(8), Some(4)));
        let u = recorrer(&lugar, &[], &ocultas, 4, 4, None, 100).unwrap();
        assert_eq!(nombres(&u), ["f2.txt", "f3.txt", "f4.txt", "foto.png"]);
        assert!(u["siguiente"].is_null());
        assert!(nombres(&recorrer(&lugar, &[], &ocultas, usize::MAX, 4, None, 100).unwrap()).is_empty());

        let solo_imagenes = recorrer(&lugar, &[], &ocultas, 0, 100, Some("imagen"), 100).unwrap();
        assert_eq!(nombres(&solo_imagenes), ["A", "b", "foto.png"]);
        let foto = &solo_imagenes["entradas"][2];
        assert_eq!((foto["tipo"].as_str(), foto["tamano"].as_u64(), foto["nube"].as_bool()), (Some("imagen"), Some(1), Some(false)));
        assert_eq!(recorrer(&lugar, &["no"], &ocultas, 0, 4, None, 100).unwrap_err().0.as_u16(), 404);
        fs::remove_dir_all(&lugar).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn de_los_ancestros_se_miran_los_de_tercer_nivel_en_adelante() {
        let miran = |p: &str| ancestros_a_mirar(Path::new(p)).into_iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(miran("/Users/ana/Library/Caches/x"), ["/Users/ana/Library/Caches", "/Users/ana/Library"]);
        assert!(miran("/Volumes/Disco/fotos").is_empty());
        assert!(miran("/private/tmp").is_empty() && miran("/").is_empty() && miran("/Users/ana").is_empty());
        assert_eq!(miran("/private/var/folders/ab/T/x"), ["/private/var/folders/ab/T", "/private/var/folders/ab", "/private/var/folders"]);
    }

    #[test]
    fn la_raiz_del_sistema_y_lo_oculto_no_se_marcan() {
        if sin_favoritos() {
            return;
        }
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

    #[test]
    fn lo_oculto_no_entra_por_un_enlace_interno() {
        let lugar = temporal();
        fs::create_dir_all(lugar.join(".privado/sub")).unwrap();
        fs::write(lugar.join(".privado/secreto.txt"), "x").unwrap();
        fs::write(lugar.join("visible.txt"), "x").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(lugar.join(".privado/secreto.txt"), lugar.join("atajo.txt")).unwrap();
            symlink(lugar.join(".privado/sub"), lugar.join("ver")).unwrap();
            let p = recorrer(&lugar, &[], &[], 0, 100, None, 100).unwrap();
            assert_eq!(nombres(&p), ["visible.txt"]);
            assert_eq!(resolver(&lugar, &["ver"], &[]), None);
        }
        // Un nivel con la marca de oculto de macOS (sin punto en el nombre) tampoco se atraviesa.
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::symlink;
            fs::create_dir_all(lugar.join("Privado/sub")).unwrap();
            assert!(std::process::Command::new("chflags").arg("hidden").arg(lugar.join("Privado")).status().unwrap().success());
            symlink(lugar.join("Privado/sub"), lugar.join("ver-mac")).unwrap();
            assert_eq!(resolver(&lugar, &["ver-mac"], &[]), None);
            assert_eq!(resolver(&lugar, &["Privado"], &[]), None);
            assert!(!nombres(&recorrer(&lugar, &[], &[], 0, 100, None, 100).unwrap()).iter().any(|n| n.starts_with("ver-mac") || n == "Privado"));
        }
        fs::remove_dir_all(&lugar).unwrap();
    }

    #[test]
    fn una_carpeta_enorme_se_lee_hasta_su_tope() {
        let lugar = temporal();
        for i in 0..6 {
            fs::write(lugar.join(format!("f{i}")), "").unwrap();
        }
        let corta = recorrer(&lugar, &[], &[], 0, 100, None, 4).unwrap();
        assert_eq!((corta["truncado"].as_bool(), corta["total"].as_u64()), (Some(true), Some(4)));
        let entera = recorrer(&lugar, &[], &[], 0, 100, None, 6).unwrap();
        assert_eq!((entera["truncado"].as_bool(), entera["total"].as_u64()), (Some(false), Some(6)));
        fs::remove_dir_all(&lugar).unwrap();
    }

    #[test]
    fn un_favorito_vale_mientras_su_ruta_siga_siendo_la_canonica() {
        if sin_favoritos() {
            return;
        }
        let lugar = temporal();
        let fuera = temporal();
        fs::create_dir(lugar.join("fotos")).unwrap();
        let favorito = |ruta: PathBuf| Lugar { id: "favorito-1".into(), nombre: "fotos".into(), tipo: "favorito", ruta, disponible: false };
        let ruta = fs::canonicalize(lugar.join("fotos")).unwrap();
        assert_eq!(abrir(&favorito(ruta.clone()), &[]), Some(ruta.clone()));
        #[cfg(unix)]
        {
            fs::remove_dir(&ruta).unwrap();
            std::os::unix::fs::symlink(&fuera, &ruta).unwrap();
            assert_eq!(abrir(&favorito(ruta.clone()), &[]), None, "ahora es un enlace a otro sitio");
            // Un enlace a una carpeta que ni siquiera es rara tampoco sirve: no es la que se marcó.
            assert_eq!(abrir(&favorito(ruta), &[]), None);
        }
        assert_eq!(abrir(&favorito(lugar.join("no-existe")), &[]), None);
        fs::remove_dir_all(&lugar).unwrap();
        fs::remove_dir_all(&fuera).unwrap();
    }

    #[test]
    fn un_camino_con_punto_no_se_marca_y_uno_normal_si() {
        if sin_favoritos() {
            return;
        }
        let base = temporal();
        fs::create_dir_all(base.join(".config/sub")).unwrap();
        fs::create_dir_all(base.join("normal/sub")).unwrap();
        assert_eq!(validar_favorito(&base.join(".config/sub"), &[]).unwrap_err().0.as_u16(), 404);
        assert!(validar_favorito(&base.join("normal/sub"), &[]).is_ok());
        fs::remove_dir_all(&base).unwrap();
    }
}
