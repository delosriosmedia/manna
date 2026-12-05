//! Los datos de Manna rust (fase E3, parte 6; sección 11 del plan): encuentra la carpeta de datos de Manna web y
//! lee y escribe sus mismos archivos JSON, con la misma forma. La firma de lo público no cambia sin avisar al
//! encargo A, que lo usa.
use serde_json::Value;
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Como `storage.js`: las escrituras seguidas se agrupan y salen 200 ms después de la última.
const ESPERA: Duration = Duration::from_millis(200);
/// Si el disco no deja escribir, se vuelve a intentar a los 2 s (como Manna web).
const REINTENTO: Duration = Duration::from_secs(2);

/// Dónde están los datos y el contenido.
#[derive(Debug, Clone)]
pub struct Carpetas {
    pub datos: PathBuf,
    pub contenido: PathBuf,
}

/// Lo que cambia de un equipo a otro al buscar la instalación; las pruebas lo arman con carpetas temporales.
#[derive(Debug, Clone)]
pub struct Entorno {
    /// `MANNA_DATA`.
    pub manna_data: Option<PathBuf>,
    /// Carpeta del programa a la que apunta el icono de Manna web (su `--lanzador`).
    pub lanzador: Option<PathBuf>,
    /// La carpeta oculta del instalador, con `donde.json`.
    pub oculta: PathBuf,
    pub documentos: PathBuf,
}

impl Entorno {
    /// Las mismas carpetas que usan los instaladores de Manna web (`MANNA_BASE` y `MANNA_DOCUMENTOS` incluidos).
    pub fn del_sistema() -> Entorno {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let casa = var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_default();
        let oculta = var("MANNA_BASE").unwrap_or_else(|| {
            if cfg!(windows) {
                var("LOCALAPPDATA").unwrap_or_else(|| casa.join("AppData").join("Local")).join("Manna")
            } else if cfg!(target_os = "macos") {
                casa.join("Library").join("Application Support").join("Manna")
            } else {
                casa.join(".local").join("share").join("Manna")
            }
        });
        // shortcut: en Windows el icono es un .lnk (binario) y no se lee; ahí valen donde.json, la oculta y Documentos.
        let lanzador = cfg!(target_os = "macos").then(|| lanzador_de_mac(&casa)).flatten();
        Entorno { manna_data: var("MANNA_DATA"), lanzador, oculta, documentos: var("MANNA_DOCUMENTOS").unwrap_or_else(|| casa.join("Documents")) }
    }
}

/// El icono de Mac guarda la carpeta del programa en la línea `PROYECTO=` de `Manna.app/Contents/MacOS/Manna`
/// (la escribe `printf %q`, que antecede con `\` los espacios y otros signos).
fn lanzador_de_mac(casa: &Path) -> Option<PathBuf> {
    [PathBuf::from("/Applications"), casa.join("Applications")].iter().find_map(|dir| {
        let texto = fs::read_to_string(dir.join("Manna.app/Contents/MacOS/Manna")).ok()?;
        let valor = texto.lines().find_map(|l| l.strip_prefix("PROYECTO="))?;
        let mut sin_escapes = String::new();
        let mut chars = valor.chars();
        while let Some(c) = chars.next() {
            sin_escapes.push(if c == '\\' { chars.next()? } else { c });
        }
        (!sin_escapes.is_empty()).then(|| PathBuf::from(sin_escapes))
    })
}

fn leer_json(ruta: &Path) -> Option<Value> {
    let texto = fs::read_to_string(ruta).ok()?;
    serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok().filter(|v: &Value| !v.is_null())
}

impl Carpetas {
    /// `MANNA_DATA` si está; si no, la instalación de Manna web como la busca su instalador (`instalacion/ordenar.mjs`).
    pub fn encontrar() -> io::Result<Carpetas> {
        Carpetas::encontrar_en(&Entorno::del_sistema())
    }

    pub fn encontrar_en(ent: &Entorno) -> io::Result<Carpetas> {
        let carpetas = if let Some(datos) = &ent.manna_data {
            // Como `server/app.js`: sin instalación, el contenido es el de ajustes.json o `Contenido` junto a los datos.
            let contenido = leer_json(&datos.join("ajustes.json"))
                .and_then(|a| a.get("contenido")?.as_str().filter(|c| !c.is_empty()).map(PathBuf::from))
                .unwrap_or_else(|| datos.join("..").join("Contenido"));
            Carpetas { datos: datos.clone(), contenido }
        } else {
            instalacion(ent)
        };
        fs::create_dir_all(&carpetas.datos)?;
        Ok(carpetas)
    }
}

/// La primera carpeta con `carpetas.json`, en el orden de `ordenar.mjs`: el icono, la pista `donde.json`, la oculta
/// y `Documentos/Manna/Programa`. Sin ninguna, las carpetas propias (sección 11).
fn instalacion(ent: &Entorno) -> Carpetas {
    let pista = leer_json(&ent.oculta.join("donde.json")).and_then(|d| d.get("programa")?.as_str().map(PathBuf::from));
    let propia = ent.documentos.join("Manna").join("Programa");
    let antes = [ent.lanzador.as_ref().and_then(|l| l.parent()).map(Path::to_path_buf), pista, Some(ent.oculta.clone()), Some(propia)]
        .into_iter()
        .flatten()
        .find(|d| d.join("carpetas.json").is_file());
    let Some(antes) = antes else {
        return Carpetas { datos: ent.oculta.join("datos"), contenido: ent.documentos.join("Manna").join("Contenido") };
    };
    let guardado = leer_json(&antes.join("carpetas.json")).unwrap_or(Value::Null);
    let texto = |k: &str| guardado.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(PathBuf::from);
    let raiz = texto("raiz")
        .or_else(|| (antes.file_name().is_some_and(|n| n == "Programa")).then(|| antes.parent().map(Path::to_path_buf)).flatten())
        .unwrap_or_else(|| ent.documentos.join("Manna"));
    Carpetas { datos: texto("datos").unwrap_or_else(|| antes.join("datos")), contenido: texto("contenido").unwrap_or_else(|| raiz.join("Contenido")) }
}

/// Fecha y hora UTC como `AAAA-MM-DD` y `HHMMSS`.
fn ahora() -> (String, String) {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Días desde 1970 a fecha civil (algoritmo de Howard Hinnant).
    let z = (s / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let anio = yoe + era * 400 + i64::from(mes <= 2);
    let r = s % 86400;
    (format!("{anio:04}-{mes:02}-{dia:02}"), format!("{:02}{:02}{:02}", r / 3600, r % 3600 / 60, r % 60))
}

fn copiar_carpeta(de: &Path, a: &Path) -> io::Result<()> {
    fs::create_dir_all(a)?;
    for e in fs::read_dir(de)? {
        let e = e?;
        let destino = a.join(e.file_name());
        if e.file_type()?.is_dir() {
            copiar_carpeta(&e.path(), &destino)?;
        } else {
            fs::copy(e.path(), destino)?;
        }
    }
    Ok(())
}

/// Las carpetas de datos que ya tienen su respaldo en este programa: una sola vez, aunque haya varios `Archivo`.
static RESPALDADAS: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// Copia a `respaldo-<fecha>/` los `.json`, `certificado/` y `paginas/`, antes de la primera escritura en `datos`.
/// Se arma con otro nombre y se renombra al final: un respaldo a medias no se confunde con uno completo.
fn respaldar(datos: &Path) -> io::Result<()> {
    let mut hechas = RESPALDADAS.lock().unwrap_or_else(|p| p.into_inner());
    let clave = fs::canonicalize(datos).unwrap_or_else(|_| datos.to_path_buf());
    if hechas.get_or_insert_with(HashSet::new).contains(&clave) {
        return Ok(());
    }
    // Una vez por carpeta, no en cada arranque: un respaldo completo dice que Manna rust ya escribió aquí antes.
    let ya = fs::read_dir(datos).is_ok_and(|mut it| {
        it.any(|e| e.is_ok_and(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("respaldo-") && !n.ends_with(".parcial"))))
    });
    if datos.is_dir() && !ya {
        let (dia, hora) = ahora();
        let final_ = datos.join(format!("respaldo-{dia}-{hora}"));
        let parcial = datos.join(format!("respaldo-{dia}-{hora}.parcial"));
        let _ = fs::remove_dir_all(&parcial);
        fs::create_dir_all(&parcial)?;
        for e in fs::read_dir(datos)? {
            let e = e?;
            let nombre = e.file_name();
            if e.file_type()?.is_dir() {
                if nombre == "certificado" || nombre == "paginas" {
                    copiar_carpeta(&e.path(), &parcial.join(&nombre))?;
                }
            } else if nombre.to_string_lossy().ends_with(".json") {
                fs::copy(e.path(), parcial.join(&nombre))?;
            }
        }
        fs::rename(&parcial, &final_)?;
    }
    hechas.get_or_insert_with(HashSet::new).insert(clave);
    Ok(())
}

/// `JSON.stringify` escribe `3` y no `3.0`: los decimales enteros se pasan a entero para que el texto sea el de Node.
fn como_node(v: &Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => v.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(como_node).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), como_node(x))).collect()),
        _ => v.clone(),
    }
}

struct Estado {
    valor: Value,
    sucio: bool,
    /// Cuenta las escrituras: el hilo que espera sabe si llegó otra mientras dormía.
    cambios: u64,
    hilo: bool,
}

/// Un archivo `<datos>/<nombre>.json`, como `app.storage(nombre, porDefecto)` de Manna web. Se trabaja sobre el
/// `Value` entero: así lo que Manna rust no conoce se conserva al volver a escribir, en su mismo orden.
pub struct Archivo {
    ruta: Arc<PathBuf>,
    estado: Arc<Mutex<Estado>>,
}

fn bloquear(m: &Mutex<Estado>) -> MutexGuard<'_, Estado> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Escribe lo pendiente: respaldo (la primera vez), temporal con fsync, copia de lo de antes en `.anterior` y renombre.
fn escribir(ruta: &Path, e: &mut Estado) -> io::Result<()> {
    if !e.sucio {
        return Ok(());
    }
    if let Some(datos) = ruta.parent() {
        respaldar(datos)?;
    }
    let texto = serde_json::to_vec_pretty(&como_node(&e.valor))?;
    let con_sufijo = |s: &str| {
        let mut n = ruta.as_os_str().to_os_string();
        n.push(s);
        PathBuf::from(n)
    };
    let tmp = con_sufijo(".tmp");
    {
        use io::Write;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&texto)?;
        f.sync_all()?;
    }
    if ruta.exists() {
        fs::copy(ruta, con_sufijo(".anterior"))?;
    }
    fs::rename(&tmp, ruta)?;
    e.sucio = false;
    Ok(())
}

impl Archivo {
    /// Un archivo dañado no se pisa (se aparta como `<nombre>.dañado-<fecha>.json` y se usa `.anterior`, si sirve) ni
    /// da pánico. Los valores por defecto que falten se añaden, como `{ ...porDefecto, ...cargado }` en Manna web.
    pub fn abrir(datos: &Path, nombre: &str, por_defecto: Value) -> Archivo {
        let ruta = datos.join(format!("{nombre}.json"));
        let mut cargado = leer_json(&ruta);
        if cargado.is_none() && ruta.exists() {
            let (dia, hora) = ahora();
            let aparte = datos.join(format!("{nombre}.dañado-{}-{hora}.json", dia.replace('-', "")));
            let _ = fs::rename(&ruta, &aparte);
            cargado = leer_json(&datos.join(format!("{nombre}.json.anterior")));
            eprintln!("{nombre}.json estaba dañado: quedó aparte como {}.", aparte.display());
        }
        let valor = match (por_defecto, cargado) {
            (Value::Object(mut base), Some(Value::Object(c))) => {
                base.extend(c);
                Value::Object(base)
            }
            (_, Some(c)) => c,
            (d, None) => d,
        };
        Archivo { ruta: Arc::new(ruta), estado: Arc::new(Mutex::new(Estado { valor, sucio: false, cambios: 0, hilo: false })) }
    }

    pub fn leer(&self) -> Value {
        bloquear(&self.estado).valor.clone()
    }

    /// Lo deja pendiente y sale 200 ms después de la última escritura seguida; `vaciar` lo escribe ya.
    pub fn guardar(&self, valor: Value) -> io::Result<()> {
        let mut e = bloquear(&self.estado);
        e.valor = valor;
        e.sucio = true;
        e.cambios += 1;
        if !e.hilo {
            e.hilo = true;
            let (ruta, estado, mut visto) = (self.ruta.clone(), self.estado.clone(), e.cambios);
            thread::spawn(move || {
                let mut espera = ESPERA;
                loop {
                    thread::sleep(espera);
                    let mut e = bloquear(&estado);
                    if e.cambios != visto {
                        visto = e.cambios;
                        espera = ESPERA;
                    } else if let Err(err) = escribir(&ruta, &mut e) {
                        eprintln!("No se pudo guardar {} (se vuelve a intentar): {err}", ruta.display());
                        espera = REINTENTO;
                    } else {
                        e.hilo = false;
                        return;
                    }
                }
            });
        }
        Ok(())
    }

    /// Escribe lo pendiente; se llama al apagar.
    pub fn vaciar(&self) -> io::Result<()> {
        escribir(&self.ruta, &mut bloquear(&self.estado))
    }
}

impl Drop for Archivo {
    fn drop(&mut self) {
        let _ = self.vaciar();
    }
}

