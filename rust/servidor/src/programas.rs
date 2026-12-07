//! Programas externos del equipo principal (`server/core/tools.js` e `install.js`): catálogo, detección,
//! instalación con huella SHA-256 y puerta única para lanzarlos y cerrar todo su árbol de procesos.
use crate::{
    azar_hex, bloquear,
    estado::Estado,
    http::HttpError,
    iguales, texto_js, App,
};
use ring::digest::{Context, SHA256};
use serde_json::{json as valor, Value};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::watch;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const ESPERA_SONDEO: Duration = Duration::from_millis(50);
// yt-dlp en Mac se desempaqueta en cada arranque y puede tardar ~9 s en responder su versión.
const TIMEOUT_DETECTAR: Duration = Duration::from_secs(30);
// Un binario recién bajado tarda en arrancar la primera vez en Windows mientras el antivirus lo revisa.
const TIMEOUT_PROBAR: Duration = Duration::from_secs(60);
const TIMEOUT_DESCOMPRIMIR: Duration = Duration::from_secs(120);
const TOPE_SALIDA: u64 = 1024 * 1024;
const SEGUNDOS_CONSULTA: u64 = 8;
const SEGUNDOS_HUELLA: u64 = 30;
const SEGUNDOS_DESCARGA: u64 = 600;
const ESPERA_ACTUALIZAR: Duration = Duration::from_secs(30);

const SIN_INTERNET: &str = "No se pudo descargar. Comprueba que el equipo principal tiene internet y vuelve a intentarlo.";
const NO_ARRANCA: &str = "se descargó, pero este equipo no lo dejó abrir (a veces el antivirus lo revisa la primera vez). El que había sigue igual. Vuelve a intentarlo en un minuto; si se repite, en Ajustes pulsa «Revisar el equipo» y sigue «Prefiero instalarlo a mano».";
const TRAS_ORDEN: &str = "Cuando termine, vuelve aquí y pulsa \"Volver a comprobar\".";
const TERMINAL_WIN: &str = "Abre el menú Inicio, escribe \"PowerShell\" y ábrelo.";
const TERMINAL_MAC: &str = "Abre la app Terminal (está en Aplicaciones, dentro de Utilidades).";
const YT_BASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
const YT_LATEST: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const NODE_BASE: &str = "https://nodejs.org/dist/latest-v24.x";
const DECKCRAFT_CLI_BASE: &str = "https://github.com/delosriosmedia/deckcraft/releases/download/manna-cli-0.12.0-1";
const DECKCRAFT_WEB_VERSION: &str = "manna-web-0.12.0-4";
const DECKCRAFT_WEB_BASE: &str = "https://github.com/delosriosmedia/deckcraft/releases/download/manna-web-0.12.0-4";
const ARCHIVO_VERSION_CARPETA: &str = "version-manna.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nivel {
    Funcion,
    Opcional,
}

impl Nivel {
    pub fn como_texto(self) -> &'static str {
        match self {
            Nivel::Funcion => "feature",
            Nivel::Opcional => "optional",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plataforma {
    Windows,
    Mac,
    Otro,
}

fn plataforma_actual() -> Plataforma {
    if cfg!(windows) {
        Plataforma::Windows
    } else if cfg!(target_os = "macos") {
        Plataforma::Mac
    } else {
        Plataforma::Otro
    }
}

fn arquitectura_actual() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

struct Manual {
    pasos: &'static [&'static str],
    orden: Option<&'static str>,
}

impl Manual {
    fn como_json(&self) -> Value {
        match self.orden {
            Some(orden) => valor!({ "steps": self.pasos, "command": orden }),
            None => valor!({ "steps": self.pasos }),
        }
    }
}

#[derive(Clone, Copy)]
struct CarpetaPrograma {
    nombre: &'static str,
    entrada: &'static str,
    version: &'static str,
}

struct Programa {
    id: &'static str,
    nombre: &'static str,
    nivel: Nivel,
    proposito: &'static str,
    actualizar: Option<&'static str>,
    enlace: &'static str,
    binarios: &'static [&'static str],
    version_args: &'static [&'static str],
    minimo: Option<u32>,
    carpeta: Option<CarpetaPrograma>,
}

const CATALOGO: [Programa; 5] = [
    Programa {
        id: "ffmpeg",
        nombre: "ffmpeg",
        nivel: Nivel::Funcion,
        proposito: "Convierte los videos y audios que el navegador no reproduce, une la imagen y el sonido de YouTube y permite elegir la pista de los himnos.",
        actualizar: None,
        enlace: "https://ffmpeg.org/download.html",
        binarios: &["ffmpeg", "ffprobe"],
        version_args: &["-version"],
        minimo: None,
        carpeta: None,
    },
    Programa {
        id: "yt-dlp",
        nombre: "yt-dlp",
        nivel: Nivel::Funcion,
        proposito: "Descarga los videos de YouTube para proyectarlos sin anuncios ni cortes.",
        // YouTube cambia a menudo y yt-dlp se queda atrás: conviene poder ponerlo al día con un botón.
        actualizar: Some("Si las descargas de YouTube empiezan a fallar, actualízalo."),
        enlace: "https://github.com/yt-dlp/yt-dlp#installation",
        binarios: &["yt-dlp"],
        version_args: &["--version"],
        minimo: None,
        carpeta: None,
    },
    Programa {
        id: "node",
        nombre: "Node.js para YouTube",
        nivel: Nivel::Funcion,
        proposito: "YouTube pide resolver un acertijo en JavaScript antes de dejar descargar, y yt-dlp lo resuelve con Node.js 22 o más nuevo. Manna usa uno propio, solo para eso.",
        actualizar: None,
        enlace: "https://nodejs.org/es/download",
        binarios: &["node"],
        version_args: &["--version"],
        minimo: Some(22),
        carpeta: None,
    },
    Programa {
        id: "deckcraft",
        nombre: "DeckCraft",
        nivel: Nivel::Opcional,
        proposito: "Convierte las presentaciones de PowerPoint y Keynote en diapositivas sin necesitar PowerPoint: un programa libre, de código abierto, que no abre ninguna ventana.",
        actualizar: None,
        enlace: "https://github.com/delosriosmedia/deckcraft",
        binarios: &["deckcraft-cli"],
        version_args: &["--version"],
        minimo: None,
        carpeta: None,
    },
    Programa {
        id: "deckcraft-web",
        nombre: "DeckCraft con animaciones",
        nivel: Nivel::Opcional,
        proposito: "Pasa las presentaciones de PowerPoint en el proyector con sus animaciones y transiciones, dentro de la ventana de Manna (debajo de las capas), en Windows y en Mac. Es la versión web de DeckCraft, en la copia de Manna.",
        actualizar: None,
        enlace: "https://github.com/delosriosmedia/deckcraft",
        binarios: &[],
        version_args: &[],
        minimo: None,
        carpeta: Some(CarpetaPrograma {
            nombre: "deckcraft-web",
            entrada: "index.html",
            version: DECKCRAFT_WEB_VERSION,
        }),
    },
];

fn manual_de(id: &str, plataforma: Plataforma) -> Manual {
    match (id, plataforma) {
        ("ffmpeg", Plataforma::Windows) => Manual {
            pasos: &[TERMINAL_WIN, "Copia esta orden, pégala y pulsa Enter:", TRAS_ORDEN],
            orden: Some("winget install --id Gyan.FFmpeg -e"),
        },
        ("ffmpeg", Plataforma::Mac) => Manual {
            pasos: &[TERMINAL_MAC, "Copia esta orden, pégala y pulsa Enter (necesita Homebrew, de brew.sh):", TRAS_ORDEN],
            orden: Some("brew install ffmpeg"),
        },
        ("ffmpeg", Plataforma::Otro) => Manual {
            pasos: &["Instala el paquete \"ffmpeg\" con el gestor de programas de tu sistema."],
            orden: None,
        },
        ("yt-dlp", Plataforma::Windows) => Manual {
            pasos: &[TERMINAL_WIN, "Copia esta orden, pégala y pulsa Enter:", TRAS_ORDEN],
            orden: Some("winget install --id yt-dlp.yt-dlp -e"),
        },
        ("yt-dlp", Plataforma::Mac) => Manual {
            pasos: &[TERMINAL_MAC, "Copia esta orden, pégala y pulsa Enter (necesita Homebrew, de brew.sh):", TRAS_ORDEN],
            orden: Some("brew install yt-dlp"),
        },
        ("yt-dlp", Plataforma::Otro) => Manual {
            pasos: &["Instala el paquete \"yt-dlp\" con el gestor de programas de tu sistema."],
            orden: None,
        },
        ("deckcraft" | "deckcraft-web", _) => Manual {
            pasos: &["Pulsa «Instalar por mí»: Manna lo descarga de la copia de Manna en GitHub y comprueba que llegó entero."],
            orden: None,
        },
        _ => Manual {
            pasos: &[
                "Descarga Node.js con el botón: elige la versión LTS e instálala normalmente.",
                "Cierra Manna y vuelve a abrirlo con su icono.",
            ],
            orden: None,
        },
    }
}

fn buscar_catalogo(id: &str) -> Option<&'static Programa> {
    CATALOGO.iter().find(|p| p.id == id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descarga {
    pub url: Option<String>,
    pub sums: Option<String>,
    pub sha256: Option<String>,
    pub latest: Option<String>,
    pub pick: Option<String>,
    pub archivo: Option<String>,
    pub extraer: Vec<String>,
    pub carpeta: Option<String>,
    pub version: Option<String>,
    pub tamano: Option<String>,
    pub prueba: bool,
}

fn descarga_deckcraft_web() -> Descarga {
    Descarga {
        url: Some(format!("{DECKCRAFT_WEB_BASE}/deckcraft-web-manna.zip")),
        sums: Some(format!("{DECKCRAFT_WEB_BASE}/SHA256SUMS.txt")),
        sha256: None,
        latest: None,
        pick: None,
        archivo: None,
        extraer: Vec::new(),
        carpeta: Some("deckcraft-web".into()),
        version: Some(DECKCRAFT_WEB_VERSION.into()),
        tamano: Some("15 MB".into()),
        prueba: false,
    }
}

fn descargas_oficiales(plataforma: Plataforma, arq: &str) -> HashMap<String, Descarga> {
    let mut tabla = HashMap::new();
    match plataforma {
        Plataforma::Windows => {
            tabla.insert(
                "ffmpeg".into(),
                Descarga {
                    url: Some("https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip".into()),
                    sums: None,
                    sha256: Some("https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256".into()),
                    latest: None,
                    pick: None,
                    archivo: None,
                    extraer: vec!["ffmpeg.exe".into(), "ffprobe.exe".into()],
                    carpeta: None,
                    version: None,
                    tamano: Some("115 MB".into()),
                    prueba: false,
                },
            );
            tabla.insert(
                "yt-dlp".into(),
                Descarga {
                    url: Some(format!("{YT_BASE}/yt-dlp.exe")),
                    sums: Some(format!("{YT_BASE}/SHA2-256SUMS")),
                    sha256: None,
                    latest: Some(YT_LATEST.into()),
                    pick: None,
                    archivo: Some("yt-dlp.exe".into()),
                    extraer: Vec::new(),
                    carpeta: None,
                    version: None,
                    tamano: Some("18 MB".into()),
                    prueba: false,
                },
            );
            tabla.insert(
                "node".into(),
                Descarga {
                    url: None,
                    sums: Some(format!("{NODE_BASE}/SHASUMS256.txt")),
                    sha256: None,
                    latest: None,
                    pick: Some(format!("node-v[0-9.]+-win-{arq}\\.zip")),
                    archivo: None,
                    extraer: vec!["node.exe".into()],
                    carpeta: None,
                    version: None,
                    tamano: Some("36 MB".into()),
                    prueba: false,
                },
            );
            // Copia de DeckCraft en versión fija para igualar conversión y proyección (decisión 93).
            tabla.insert(
                "deckcraft".into(),
                Descarga {
                    url: Some(format!("{DECKCRAFT_CLI_BASE}/deckcraft-cli-manna-windows-x64.zip")),
                    sums: Some(format!("{DECKCRAFT_CLI_BASE}/SHA256SUMS.txt")),
                    sha256: None,
                    latest: None,
                    pick: None,
                    archivo: None,
                    extraer: vec!["deckcraft-cli.exe".into()],
                    carpeta: None,
                    version: None,
                    tamano: Some("45 MB".into()),
                    prueba: false,
                },
            );
            tabla.insert("deckcraft-web".into(), descarga_deckcraft_web());
        }
        Plataforma::Mac => {
            tabla.insert(
                "yt-dlp".into(),
                Descarga {
                    url: Some(format!("{YT_BASE}/yt-dlp_macos")),
                    sums: Some(format!("{YT_BASE}/SHA2-256SUMS")),
                    sha256: None,
                    latest: Some(YT_LATEST.into()),
                    pick: None,
                    archivo: Some("yt-dlp".into()),
                    extraer: Vec::new(),
                    carpeta: None,
                    version: None,
                    tamano: Some("37 MB".into()),
                    prueba: false,
                },
            );
            // Manna rust no trae Node: también en Mac se baja el Node.js oficial con su huella.
            tabla.insert(
                "node".into(),
                Descarga {
                    url: None,
                    sums: Some(format!("{NODE_BASE}/SHASUMS256.txt")),
                    sha256: None,
                    latest: None,
                    pick: Some(format!("node-v[0-9.]+-darwin-{arq}\\.tar\\.gz")),
                    archivo: None,
                    extraer: vec!["node".into()],
                    carpeta: None,
                    version: None,
                    tamano: Some("45 MB".into()),
                    prueba: false,
                },
            );
            tabla.insert(
                "deckcraft".into(),
                Descarga {
                    url: Some(format!("{DECKCRAFT_CLI_BASE}/deckcraft-cli-manna-macos-{arq}.tar.gz")),
                    sums: Some(format!("{DECKCRAFT_CLI_BASE}/SHA256SUMS.txt")),
                    sha256: None,
                    latest: None,
                    pick: None,
                    archivo: None,
                    extraer: vec!["deckcraft-cli".into()],
                    carpeta: None,
                    version: None,
                    tamano: Some("45 MB".into()),
                    prueba: false,
                },
            );
            tabla.insert("deckcraft-web".into(), descarga_deckcraft_web());
        }
        Plataforma::Otro => {}
    }
    tabla
}

fn descargas_para(plataforma: Plataforma, arq: &str, sustitucion: Option<&str>) -> HashMap<String, Descarga> {
    let mut tabla = descargas_oficiales(plataforma, arq);
    // Solo para pruebas: MANNA_DESCARGAS sustituye direcciones por un servidor local sin internet.
    let Some(raw) = sustitucion.filter(|s| !s.trim().is_empty()) else {
        return tabla;
    };
    let Ok(Value::Object(mapa)) = serde_json::from_str::<Value>(raw) else {
        return tabla;
    };
    for (id, val) in mapa {
        if !val.is_object() {
            continue;
        }
        let extraer = val["extract"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        tabla.insert(
            id,
            Descarga {
                url: val["url"].as_str().map(String::from),
                sums: val["sums"].as_str().map(String::from),
                sha256: val["sha256"].as_str().map(String::from),
                latest: val["latest"].as_str().map(String::from),
                pick: val["pick"].as_str().map(String::from),
                archivo: val["file"].as_str().map(String::from),
                extraer,
                carpeta: val["folder"].as_str().map(String::from),
                version: val["version"].as_str().map(String::from),
                tamano: val["size"].as_str().map(String::from),
                prueba: true,
            },
        );
    }
    tabla
}

fn parsear_falta(texto: &str) -> HashSet<String> {
    texto
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

#[derive(Clone, Debug)]
struct Hallado {
    archivos: HashMap<&'static str, PathBuf>,
    version: Option<String>,
    propia: bool,
}

#[derive(Clone)]
pub struct Programas(Arc<Interior>);

struct Interior {
    carpeta: PathBuf,
    ocultos: HashSet<String>,
    descargas: HashMap<String, Descarga>,
    plataforma: Plataforma,
    encontrados: Mutex<HashMap<&'static str, Hallado>>,
    instalando: Mutex<HashSet<String>>,
    estado: Estado,
    escaneo_lanzado: AtomicBool,
    comprobado: watch::Sender<bool>,
    cerrado: watch::Sender<bool>,
}

impl Programas {
    pub fn nuevo(datos: &Path, estado: Estado) -> Programas {
        estado.registrar("tools", valor!({ "list": [], "pending": 0, "checked": false }));
        let plataforma = plataforma_actual();
        let arq = arquitectura_actual();
        let ocultos = parsear_falta(&std::env::var("MANNA_FALTA").unwrap_or_default());
        let descargas = descargas_para(plataforma, arq, std::env::var("MANNA_DESCARGAS").ok().as_deref());
        let (comprobado, _) = watch::channel(false);
        let (cerrado, _) = watch::channel(false);
        Programas(Arc::new(Interior {
            carpeta: datos.join("herramientas"),
            ocultos,
            descargas,
            plataforma,
            encontrados: Mutex::default(),
            instalando: Mutex::default(),
            estado,
            escaneo_lanzado: AtomicBool::new(false),
            comprobado,
            cerrado,
        }))
    }

    pub fn iniciar_escaneo_inicial(&self) {
        if self.0.escaneo_lanzado.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            let p = self.clone();
            rt.spawn(async move {
                p.escanear().await;
            });
        } else {
            self.0.escaneo_lanzado.store(false, Ordering::SeqCst);
        }
    }

    pub async fn esperar_escaneo_inicial(&self) {
        if *self.0.comprobado.borrow() {
            return;
        }
        self.iniciar_escaneo_inicial();
        let mut rx = self.0.comprobado.subscribe();
        let _ = rx.wait_for(|&listo| listo).await;
    }

    pub async fn escanear(&self) {
        let carpeta = self.0.carpeta.clone();
        let ocultos = self.0.ocultos.clone();
        let mut tareas = Vec::with_capacity(CATALOGO.len());
        for prog in &CATALOGO {
            let carpeta = carpeta.clone();
            let con_sistema = !ocultos.contains(prog.id);
            tareas.push((
                prog.id,
                tokio::task::spawn_blocking(move || detectar_programa(prog, &carpeta, con_sistema)),
            ));
        }
        let mut nuevos = HashMap::new();
        for (id, tarea) in tareas {
            if let Ok(Some(hallado)) = tarea.await {
                nuevos.insert(id, hallado);
            }
        }
        *bloquear(&self.0.encontrados) = nuevos;
        self.publicar();
        let _ = self.0.comprobado.send_replace(true);
    }

    pub fn tiene(&self, id: &str) -> bool {
        bloquear(&self.0.encontrados).contains_key(id)
    }

    pub fn ruta(&self, id: &str, binario: Option<&str>) -> Option<PathBuf> {
        let clave = binario.unwrap_or(id);
        bloquear(&self.0.encontrados)
            .get(id)
            .and_then(|h| h.archivos.get(clave))
            .cloned()
    }

    pub fn entrada(&self) -> &'static str {
        if self.0.estado.leer("tools")["pending"].as_u64().unwrap_or(0) > 0 {
            "/requisitos"
        } else {
            "/control"
        }
    }

    /// Prepara una orden de un programa del catálogo con lista de argumentos, sin intérprete ni ventana en Windows.
    pub fn comando<I, S>(&self, id: &str, binario: Option<&str>, args: I) -> Result<Command, HttpError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let Some(ruta) = self.ruta(id, binario) else {
            let nombre = buscar_catalogo(id).map_or(id, |p| p.nombre);
            return Err(HttpError::new(
                409,
                format!("Falta {nombre} en el equipo principal. Se instala desde Ajustes, en \"Programas del equipo principal\"."),
            ));
        };
        let mut orden = Command::new(ruta);
        orden
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        preparar_comando(&mut orden);
        Ok(orden)
    }

    /// Única puerta para lanzar programas del catálogo; cerrar con `cerrar_arbol`.
    pub fn lanzar<I, S>(&self, id: &str, binario: Option<&str>, args: I) -> Result<Child, HttpError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.comando(id, binario, args)?
            .spawn()
            .map_err(HttpError::interno)
    }

    /// Lanza un programa con prioridad baja para no quitarle recursos a la proyección.
    pub fn lanzar_baja_prioridad<I, S>(&self, id: &str, binario: Option<&str>, args: I) -> Result<Child, HttpError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        #[cfg(windows)]
        {
            let mut orden = self.comando(id, binario, args)?;
            orden.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
            orden.spawn().map_err(HttpError::interno)
        }
        #[cfg(unix)]
        {
            let hijo = self.lanzar(id, binario, args)?;
            bajar_prioridad(hijo.id());
            Ok(hijo)
        }
        #[cfg(not(any(windows, unix)))]
        {
            self.lanzar(id, binario, args)
        }
    }

    /// Para un trabajo corto que no habla con quien lo lanza: sin salida (nada que se llene y lo bloquee), con prioridad baja y,
    /// si se da, con un archivo ya abierto como entrada estándar. Cerrar con `cerrar_arbol` o `cerrar_arbol_pid`.
    pub fn lanzar_silencioso<I, S>(&self, id: &str, args: I, entrada: Option<std::fs::File>) -> Result<Child, HttpError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut orden = self.comando(id, None, args)?;
        orden.stdin(entrada.map_or_else(Stdio::null, Stdio::from)).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            orden.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
            orden.spawn().map_err(HttpError::interno)
        }
        #[cfg(not(windows))]
        {
            let hijo = orden.spawn().map_err(HttpError::interno)?;
            #[cfg(unix)]
            bajar_prioridad(hijo.id());
            Ok(hijo)
        }
    }

    fn publicar(&self) {
        let encontrados = bloquear(&self.0.encontrados).clone();
        let instalando = bloquear(&self.0.instalando).clone();
        let estado = construir_estado(&encontrados, &self.0.descargas, &instalando, self.0.plataforma);
        self.0.estado.poner("tools", estado);
    }

    fn instalar(&self, app: &App, prog: &'static Programa) {
        let programas = self.clone();
        let app = app.clone();
        tokio::spawn(async move {
            programas.instalar_esperando(&app, prog).await;
        });
    }

    async fn instalar_esperando(&self, app: &App, prog: &'static Programa) {
        let Some(spec) = self.0.descargas.get(prog.id).cloned() else {
            return;
        };
        if !bloquear(&self.0.instalando).insert(prog.id.to_string()) {
            return;
        }
        self.publicar();
        // Un intento anterior que falló deja su aviso: se retira al volver a intentarlo.
        for vieja in app.tareas.lista() {
            if vieja["owner"] != "tools" || vieja["ref"] != prog.id {
                continue;
            }
            if let Some(id_vieja) = vieja["id"].as_str() {
                app.tareas.descartar(id_vieja);
            }
        }
        let tarea = app.tareas.iniciar(
            &format!("Descargando {}", prog.nombre),
            spec.tamano.as_deref().unwrap_or(""),
            Some("tools"),
            Some(prog.id),
            false,
        );
        let carpeta = self.0.carpeta.clone();
        let resultado = tokio::task::spawn_blocking(move || instalar_en_disco(&spec, &carpeta, prog)).await;
        bloquear(&self.0.instalando).remove(prog.id);
        match resultado {
            Ok(Ok(())) => {
                self.escanear().await;
                if self.tiene(prog.id) {
                    tarea.terminar(Some("Instalado"));
                } else {
                    let msg = format!("{} {NO_ARRANCA}", prog.nombre);
                    eprintln!("{}: no se pudo instalar: {msg}", prog.id);
                    tarea.fallar(&msg);
                }
            }
            Ok(Err(msg)) => {
                self.publicar();
                eprintln!("{}: no se pudo instalar: {msg}", prog.id);
                tarea.fallar(&msg);
            }
            Err(e) => {
                self.publicar();
                eprintln!("{}: no se pudo instalar: {e}", prog.id);
                tarea.fallar("No se pudo completar.");
            }
        }
    }

    fn esta_cerrado(&self) -> bool {
        *self.0.cerrado.borrow()
    }

    fn cerrar(&self) {
        let _ = self.0.cerrado.send_replace(true);
    }

    /// Pone al día un programa instalado por Manna en `<datos>/herramientas/` (`freshen` de Manna web).
    pub async fn poner_al_dia(&self, app: &App, id: &str) -> bool {
        if self.esta_cerrado() {
            return false;
        }
        let Some(prog) = buscar_catalogo(id) else {
            return false;
        };
        let Some(spec) = self.0.descargas.get(id).cloned() else {
            return false;
        };
        if spec.latest.is_none() && spec.pick.is_none() {
            return false;
        }
        // En pruebas con MANNA_FALTA no se sale a internet, salvo si MANNA_DESCARGAS sustituye la fuente.
        if !spec.prueba && self.0.ocultos.contains(id) {
            return false;
        }
        if bloquear(&self.0.instalando).contains(id) {
            return false;
        }
        let actual = {
            let encontrados = bloquear(&self.0.encontrados);
            let Some(hallado) = encontrados.get(id) else {
                return false;
            };
            // Solo se actualizan los programas propios de Manna, nunca los instalados en el sistema.
            if !hallado.propia {
                return false;
            }
            match hallado.version.clone().filter(|v| !v.is_empty()) {
                Some(v) => v,
                None => return false,
            }
        };
        let publicada = tokio::task::spawn_blocking(move || consultar_version_publicada(&spec))
            .await
            .ok()
            .flatten();
        let Some(publicada) = publicada else {
            return false;
        };
        if self.esta_cerrado() || !necesita_actualizar(&actual, &publicada) {
            return false;
        }
        println!("{id}: hay una versión nueva ({actual} → {publicada}); se pone al día.");
        self.instalar_esperando(app, prog).await;
        bloquear(&self.0.encontrados)
            .get(id)
            .and_then(|h| h.version.as_deref())
            != Some(actual.as_str())
    }

    fn programar_actualizacion(&self, app: &App) {
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let programas = self.clone();
        let app = app.clone();
        let mut cerrar_rx = self.0.cerrado.subscribe();
        rt.spawn(async move {
            tokio::select! {
                _ = tokio::time::sleep(ESPERA_ACTUALIZAR) => {}
                _ = cerrar_rx.wait_for(|&c| c) => return,
            }
            programas.esperar_escaneo_inicial().await;
            for id in ["yt-dlp", "node"] {
                if programas.esta_cerrado() {
                    return;
                }
                programas.poner_al_dia(&app, id).await;
            }
        });
    }
}

pub fn registrar(app: &App) {
    app.accion("tools.scan", Some("system.admin"), |app, _, _| async move {
        app.programas.escanear().await;
        Ok(Value::Null)
    });
    app.accion("tools.install", Some("system.admin"), |app, ctx, datos| async move {
        if !ctx.local {
            return Err(HttpError::new(403, "Los programas solo se instalan desde el equipo principal."));
        }
        let clave = texto_js(&datos["id"]);
        let Some(prog) = buscar_catalogo(&clave) else {
            return Err(HttpError::new(
                400,
                "Ese programa no se puede instalar automáticamente en este equipo. Sigue los pasos para instalarlo a mano.",
            ));
        };
        if !app.programas.0.descargas.contains_key(prog.id) {
            return Err(HttpError::new(
                400,
                "Ese programa no se puede instalar automáticamente en este equipo. Sigue los pasos para instalarlo a mano.",
            ));
        }
        // No se espera a que termine: el avance se ve en las tareas.
        app.programas.instalar(&app, prog);
        Ok(Value::Null)
    });
    let prog_cierre = app.programas.clone();
    app.al_cerrar(move |_| {
        prog_cierre.cerrar();
    });
    app.programas.iniciar_escaneo_inicial();
    app.programas.programar_actualizacion(app);
}

fn construir_estado(
    encontrados: &HashMap<&'static str, Hallado>,
    descargas: &HashMap<String, Descarga>,
    instalando: &HashSet<String>,
    plataforma: Plataforma,
) -> Value {
    let mut pendientes = 0usize;
    let lista: Vec<Value> = CATALOGO
        .iter()
        .map(|prog| {
            let hallado = encontrados.get(prog.id);
            let descarga = descargas.get(prog.id);
            let esta = hallado.is_some();
            if prog.nivel == Nivel::Funcion && !esta {
                pendientes += 1;
            }
            let detalle = hallado.filter(|h| h.propia).map(|_| "Instalado por Manna");
            let actualizar = match (descarga, prog.actualizar) {
                (Some(_), Some(motivo)) => Some(motivo),
                (Some(d), None) => {
                    let fija = d.version.as_deref().or_else(|| prog.carpeta.map(|c| c.version));
                    match (hallado, fija) {
                        (Some(h), Some(v)) if h.version.as_deref() != Some(v) => {
                            Some("Esta versión de Manna usa otra versión de DeckCraft con animaciones.")
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            valor!({
                "id": prog.id,
                "name": prog.nombre,
                "level": prog.nivel.como_texto(),
                "purpose": prog.proposito,
                "link": prog.enlace,
                "found": esta,
                "version": hallado.and_then(|h| h.version.as_deref()),
                "detail": detalle,
                "manual": manual_de(prog.id, plataforma).como_json(),
                "installable": descarga.is_some(),
                "update": actualizar,
                "downloadSize": descarga.and_then(|d| d.tamano.as_deref()),
                "installing": instalando.contains(prog.id),
            })
        })
        .collect();
    valor!({ "list": lista, "pending": pendientes, "checked": true })
}

fn preparar_comando(orden: &mut Command) {
    #[cfg(windows)]
    {
        orden.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        // Cada proceso externo va en su propio grupo para poder cerrarlo entero con sus hijos.
        // shortcut: si Manna se cierra de golpe en Mac o Linux, lo lanzado puede quedar vivo (en Windows lo cierra el job de la app).
        orden.process_group(0);
    }
}

#[cfg(unix)]
fn bajar_prioridad(pid: u32) {
    const PRIO_PROCESS: std::ffi::c_int = 0;
    const PRIO_PGRP: std::ffi::c_int = 1;
    const PRIORIDAD_BAJA: std::ffi::c_int = 10;
    unsafe extern "C" {
        fn setpriority(which: std::ffi::c_int, who: std::ffi::c_uint, prio: std::ffi::c_int) -> std::ffi::c_int;
    }
    if pid <= 1 {
        return;
    }
    // unsafe: baja la prioridad del grupo propio sin añadir dependencias.
    unsafe {
        if setpriority(PRIO_PGRP, pid, PRIORIDAD_BAJA) != 0 {
            setpriority(PRIO_PROCESS, pid, PRIORIDAD_BAJA);
        }
    }
}

#[cfg(unix)]
fn enviar_senal_grupo(pid: u32, senal: std::ffi::c_int) -> bool {
    unsafe extern "C" {
        fn kill(pid: std::ffi::c_int, sig: std::ffi::c_int) -> std::ffi::c_int;
    }
    let Some(pgid) = std::ffi::c_int::try_from(pid).ok().filter(|&p| p > 1) else {
        return false;
    };
    // unsafe: señal POSIX sobre el grupo propio del proceso lanzado sin añadir dependencias.
    unsafe { kill(-pgid, senal) == 0 }
}

/// Congela el grupo de procesos de un hijo lanzado por `lanzar` (SIGSTOP en Mac y Linux).
#[cfg(unix)]
pub fn congelar_grupo(pid: u32) -> bool {
    // En macOS SIGSTOP es 17; en Linux, 19.
    const SIGSTOP: std::ffi::c_int = if cfg!(target_os = "macos") { 17 } else { 19 };
    enviar_senal_grupo(pid, SIGSTOP)
}

/// Reanuda un grupo de procesos congelado (SIGCONT en Mac y Linux).
#[cfg(unix)]
pub fn seguir_grupo(pid: u32) -> bool {
    // En macOS SIGCONT es 19; en Linux, 18.
    const SIGCONT: std::ffi::c_int = if cfg!(target_os = "macos") { 19 } else { 18 };
    enviar_senal_grupo(pid, SIGCONT)
}

/// Cierra por PID el árbol de un proceso lanzado por `lanzar`, sin bloquear al dueño de `Child`.
#[cfg(windows)]
pub fn cerrar_arbol_pid(pid: u32) {
    let mut matar = Command::new("taskkill");
    matar
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    if let Ok(mut tk) = matar.spawn() {
        let _ = tk.wait();
    }
}

/// Cierra por PID el grupo de un proceso lanzado por `lanzar`, descongelándolo antes si hacía falta.
#[cfg(unix)]
pub fn cerrar_arbol_pid(pid: u32) {
    const SIGKILL: std::ffi::c_int = 9;
    let _ = seguir_grupo(pid);
    let _ = enviar_senal_grupo(pid, SIGKILL);
}

/// Cierra por PID el árbol de un proceso lanzado por `lanzar`.
#[cfg(not(any(windows, unix)))]
pub fn cerrar_arbol_pid(_pid: u32) {}

/// Cierra un proceso lanzado por `lanzar` junto con todos sus hijos.
pub fn cerrar_arbol(hijo: &mut Child) {
    cerrar_arbol_pid(hijo.id());
    let _ = hijo.kill();
    let _ = hijo.wait();
}

#[cfg(windows)]
fn carpeta_usuario() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let disco = std::env::var("HOMEDRIVE").ok()?;
            let ruta = std::env::var("HOMEPATH").ok()?;
            (!disco.is_empty() && !ruta.is_empty()).then(|| PathBuf::from(format!("{disco}{ruta}")))
        })
}

#[cfg(not(windows))]
fn carpeta_usuario() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn directorios_sistema() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(path_var) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path_var).filter(|p| !p.as_os_str().is_empty()));
    }
    // Al abrir Manna desde el icono, el sistema no siempre entrega el PATH completo.
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            dirs.push(PathBuf::from(local).join("Microsoft").join("WinGet").join("Links"));
        }
        if let Some(pf) = std::env::var_os("PROGRAMFILES").filter(|v| !v.is_empty()) {
            dirs.push(PathBuf::from(pf).join("ffmpeg").join("bin"));
        }
        dirs.push(PathBuf::from(r"C:\ffmpeg\bin"));
        if let Some(pd) = std::env::var_os("PROGRAMDATA").filter(|v| !v.is_empty()) {
            dirs.push(PathBuf::from(pd).join("chocolatey").join("bin"));
        }
        if let Some(home) = carpeta_usuario() {
            dirs.push(home.join("scoop").join("shims"));
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/usr/bin"));
        if let Some(home) = carpeta_usuario() {
            dirs.push(home.join(".local").join("bin"));
        }
    }
    dirs
}

fn directorios_busqueda_con(carpeta_propia: &Path, con_sistema: bool, sistema: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = Vec::with_capacity(1 + if con_sistema { sistema.len() } else { 0 });
    dirs.push(carpeta_propia.to_path_buf());
    if con_sistema {
        dirs.extend(sistema.iter().cloned());
    }
    let mut vistos = HashSet::new();
    dirs.retain(|d| !d.as_os_str().is_empty() && vistos.insert(d.clone()));
    dirs
}

fn nombre_ejecutable(nombre: &str) -> String {
    // En Windows solo .exe: los .cmd y .bat no se pueden ejecutar sin pasar por una consola.
    if cfg!(windows) {
        format!("{nombre}.exe")
    } else {
        nombre.to_string()
    }
}

fn buscar_binario(nombre: &str, carpetas: &[PathBuf]) -> Option<PathBuf> {
    let archivo = nombre_ejecutable(nombre);
    carpetas
        .iter()
        .map(|d| d.join(&archivo))
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file()))
}

fn detectar_programa(prog: &Programa, carpeta_propia: &Path, con_sistema: bool) -> Option<Hallado> {
    let sistema = if con_sistema { directorios_sistema() } else { Vec::new() };
    detectar_con(prog, carpeta_propia, con_sistema, &sistema, |ruta, args| {
        ejecutar_salida(ruta, args, TIMEOUT_DETECTAR)
    })
}

fn detectar_carpeta(id: &'static str, carpeta_prog: CarpetaPrograma, carpeta_propia: &Path) -> Option<Hallado> {
    let dir = carpeta_propia.join(carpeta_prog.nombre);
    let indice = dir.join(carpeta_prog.entrada);
    if !fs::metadata(&indice).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let version = fs::read_to_string(dir.join(ARCHIVO_VERSION_CARPETA))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "anterior".to_string());
    let mut archivos = HashMap::new();
    archivos.insert(id, indice);
    Some(Hallado {
        archivos,
        version: Some(version),
        propia: true,
    })
}

fn detectar_con<F>(
    prog: &Programa,
    carpeta_propia: &Path,
    con_sistema: bool,
    sistema: &[PathBuf],
    mut probar: F,
) -> Option<Hallado>
where
    F: FnMut(&Path, &[&str]) -> Option<String>,
{
    if let Some(carpeta_prog) = prog.carpeta {
        if !con_sistema {
            return None;
        }
        return detectar_carpeta(prog.id, carpeta_prog, carpeta_propia);
    }
    let dirs = directorios_busqueda_con(carpeta_propia, con_sistema, sistema);
    let mut archivos = HashMap::new();
    for &binario in prog.binarios {
        let ruta = buscar_binario(binario, &dirs)?;
        archivos.insert(binario, ruta);
    }
    let principal = archivos.get(prog.binarios.first()?)?;
    let salida = probar(principal, prog.version_args)?;
    let version = leer_version(prog.id, &salida);
    if !cumple_minimo(prog.minimo, version.as_deref()) {
        return None;
    }
    let propia = principal.starts_with(carpeta_propia);
    Some(Hallado { archivos, version, propia })
}

fn buscar_version_tras(salida: &str, prefijo: &str) -> Option<String> {
    let mut resto = salida;
    while let Some(pos) = resto.find(prefijo) {
        let tras = &resto[pos + prefijo.len()..];
        let token: String = tras.chars().take_while(|c| !c.is_whitespace()).collect();
        if !token.is_empty() {
            return Some(token);
        }
        resto = tras;
    }
    None
}

/// Lee el número de versión de la salida de cada programa del catálogo.
pub fn leer_version(id: &str, salida: &str) -> Option<String> {
    match id {
        "ffmpeg" => buscar_version_tras(salida, "ffmpeg version "),
        "deckcraft" => buscar_version_tras(salida, "deckcraft-cli "),
        "yt-dlp" => salida.split_whitespace().next().map(String::from),
        "node" => {
            let tras = salida.strip_prefix('v')?;
            let token: String = tras.chars().take_while(|c| !c.is_whitespace()).collect();
            (!token.is_empty()).then_some(token)
        }
        _ => None,
    }
}

fn cumple_minimo(minimo: Option<u32>, version: Option<&str>) -> bool {
    match minimo {
        None => true,
        Some(min) => version
            .and_then(|v| v.split('.').next())
            .and_then(|mayor| mayor.parse::<u32>().ok())
            .is_some_and(|mayor| mayor >= min),
    }
}

pub(crate) struct SalidaProceso {
    pub(crate) exito: bool,
    codigo: Option<i32>,
    salida: String,
    texto: String,
}

pub(crate) fn ejecutar_proceso(mut orden: Command, timeout: Duration) -> io::Result<SalidaProceso> {
    preparar_comando(&mut orden);
    orden.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut hijo = orden.spawn()?;
    let stdout = hijo.stdout.take();
    let stderr = hijo.stderr.take();
    // Se leen ambas salidas en paralelo para evitar bloqueos cuando la tubería se llena.
    let leer_salida = std::thread::spawn(move || leer_tuberia(stdout));
    let leer_error = std::thread::spawn(move || leer_tuberia(stderr));

    let limite = Instant::now() + timeout;
    let estado = loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => break estado,
            Ok(None) => {
                if Instant::now() >= limite {
                    cerrar_arbol(&mut hijo);
                    let _ = leer_salida.join();
                    let _ = leer_error.join();
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "el programa tardó demasiado"));
                }
                std::thread::sleep(ESPERA_SONDEO);
            }
            Err(e) => {
                cerrar_arbol(&mut hijo);
                let _ = leer_salida.join();
                let _ = leer_error.join();
                return Err(e);
            }
        }
    };

    let salida_bytes = leer_salida.join().unwrap_or_default();
    let error = leer_error.join().unwrap_or_default();
    let salida = String::from_utf8_lossy(&salida_bytes).into_owned();
    let mut texto = salida.clone();
    texto.push_str(&String::from_utf8_lossy(&error));
    Ok(SalidaProceso { exito: estado.success(), codigo: estado.code(), salida, texto })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinLectura {
    Cortado,
    Termino { exito: bool },
    Tiempo,
}

/// Lanza `orden` como las demás (preparar_comando: sin ventana en Windows, su propio grupo en Mac), lee su salida
/// estándar mientras llega y la corta en cuanto `basta(&leido)` dice que ya hay suficiente. Devuelve lo leído y cómo acabó.
pub(crate) fn ejecutar_hasta(
    mut orden: Command,
    timeout: Duration,
    mut basta: impl FnMut(&[u8]) -> bool + Send + 'static,
) -> io::Result<(Vec<u8>, FinLectura)> {
    const TOPE_LECTURA: usize = 256 * 1024;
    preparar_comando(&mut orden);
    orden.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut hijo = orden.spawn()?;
    let stdout = hijo.stdout.take();

    let leido = Arc::new(Mutex::new(Vec::new()));
    let cortar = Arc::new(AtomicBool::new(false));
    let leido_hilo = Arc::clone(&leido);
    let cortar_hilo = Arc::clone(&cortar);
    let lector = std::thread::spawn(move || {
        let Some(mut tuberia) = stdout else { return };
        let mut trozo = [0u8; 4096];
        loop {
            match tuberia.read(&mut trozo) {
                Ok(0) => break,
                Ok(n) => {
                    let listo = {
                        let mut buf = bloquear(&leido_hilo);
                        let espacio = TOPE_LECTURA.saturating_sub(buf.len());
                        let tomar = n.min(espacio);
                        buf.extend_from_slice(&trozo[..tomar]);
                        buf.len() >= TOPE_LECTURA || basta(buf.as_slice())
                    };
                    if listo {
                        cortar_hilo.store(true, Ordering::Release);
                        break;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });

    let limite = Instant::now() + timeout;
    let fin = loop {
        // Comprobar el aviso antes que try_wait: cerrar la tubería al parar puede terminar el hijo por SIGPIPE.
        if cortar.load(Ordering::Acquire) {
            cerrar_arbol(&mut hijo);
            break FinLectura::Cortado;
        }
        match hijo.try_wait() {
            Ok(Some(estado)) => break FinLectura::Termino { exito: estado.success() },
            Ok(None) => {
                if Instant::now() >= limite {
                    cerrar_arbol(&mut hijo);
                    break FinLectura::Tiempo;
                }
                std::thread::sleep(ESPERA_SONDEO);
            }
            Err(e) => {
                cerrar_arbol(&mut hijo);
                let _ = lector.join();
                return Err(e);
            }
        }
    };

    let _ = lector.join();
    let bytes = std::mem::take(&mut *bloquear(&leido));
    Ok((bytes, fin))
}

fn ejecutar_salida(ruta: &Path, args: &[&str], timeout: Duration) -> Option<String> {
    let mut orden = Command::new(ruta);
    orden.args(args);
    let resultado = ejecutar_proceso(orden, timeout).ok()?;
    resultado.exito.then_some(resultado.texto)
}

fn leer_tuberia<R: Read>(tuberia: Option<R>) -> Vec<u8> {
    let Some(tuberia) = tuberia else { return Vec::new() };
    let mut buf = Vec::new();
    let _ = tuberia.take(TOPE_SALIDA).read_to_end(&mut buf);
    buf
}

/// Calcula la huella SHA-256 en hexadecimal minúsculas de un archivo en disco.
pub fn sha256_archivo(ruta: &Path) -> io::Result<String> {
    let mut archivo = fs::File::open(ruta)?;
    let mut ctx = Context::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = archivo.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    let digest = ctx.finish();
    Ok(digest.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

/// Comprueba que el archivo en `ruta` coincide con la huella SHA-256 esperada.
pub fn verificar_huella(ruta: &Path, esperada: &str) -> Result<(), String> {
    let calculada = sha256_archivo(ruta)
        .map_err(|_| "La descarga llegó incompleta o dañada. Vuelve a intentarlo.".to_string())?;
    let limpia = esperada.trim().to_ascii_lowercase();
    if limpia.len() == 64 && iguales(calculada.as_bytes(), limpia.as_bytes()) {
        Ok(())
    } else {
        Err("La descarga llegó incompleta o dañada. Vuelve a intentarlo.".into())
    }
}

fn extraer_sha256(texto: &str) -> Option<String> {
    texto
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .find(|tok| tok.len() == 64 && tok.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
}

fn extraer_huella_de_lista(texto: &str, nombre: &str) -> Option<String> {
    let linea = texto.lines().find(|l| {
        l.split_whitespace()
            .last()
            .is_some_and(|ultimo| ultimo.strip_prefix('*').unwrap_or(ultimo) == nombre)
    })?;
    extraer_sha256(linea)
}

fn cuadra_pick(patron: &str, nombre: &str) -> bool {
    let limpio = patron.replace("\\.", ".");
    if let Some((antes, despues)) = limpio.split_once("[0-9.]+") {
        nombre
            .strip_prefix(antes)
            .and_then(|s| s.strip_suffix(despues))
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
    } else {
        nombre == limpio
    }
}

fn elegir_nombre(lista: &str, patron: &str) -> Option<String> {
    lista.lines().find_map(|linea| {
        let ultimo = linea.split_whitespace().last()?;
        let nombre = ultimo.strip_prefix('*').unwrap_or(ultimo);
        (es_nombre_archivo(nombre) && cuadra_pick(patron, nombre)).then(|| nombre.to_string())
    })
}

fn nombre_en_url(url: &str) -> Option<&str> {
    let sin_fragmento = url.split('#').next().unwrap_or(url);
    let sin_consulta = sin_fragmento.split('?').next().unwrap_or(sin_fragmento);
    let nombre = sin_consulta.rsplit('/').next()?;
    (!nombre.is_empty()).then_some(nombre)
}

fn resolver_url_relativa(base: &str, nombre: &str) -> Option<String> {
    if !es_nombre_archivo(nombre) {
        return None;
    }
    let sin_fragmento = base.split('#').next().unwrap_or(base);
    let sin_consulta = sin_fragmento.split('?').next().unwrap_or(sin_fragmento);
    let barra = sin_consulta.rfind('/')?;
    Some(format!("{}/{nombre}", &sin_consulta[..barra]))
}

fn es_nombre_archivo(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre != "."
        && nombre != ".."
        && !nombre.contains('/')
        && !nombre.contains('\\')
        && !nombre.contains(':')
}

fn es_http_local(url: &str) -> bool {
    [
        "http://127.0.0.1:",
        "http://127.0.0.1/",
        "http://localhost:",
        "http://localhost/",
        "http://[::1]:",
        "http://[::1]/",
    ]
    .iter()
    .any(|p| url.starts_with(p))
}

fn protocolo_permitido(url: &str, permitir_http_local: bool) -> Option<&'static str> {
    if url.starts_with("https://") {
        Some("=https")
    } else if permitir_http_local && es_http_local(url) {
        Some("=http,https")
    } else {
        None
    }
}

fn descargar_archivo(url: &str, destino: &Path, max_segundos: u64, permitir_http_local: bool) -> Result<(), String> {
    let Some(proto) = protocolo_permitido(url, permitir_http_local) else {
        return Err("La dirección de descarga no está permitida.".into());
    };
    let mut orden = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    orden
        .args(["-fsSL", "--proto", proto, "--max-time", &max_segundos.to_string()])
        .arg("-o")
        .arg(destino)
        .arg(url);
    match ejecutar_proceso(orden, Duration::from_secs(max_segundos + 15)) {
        Ok(salida) if salida.exito => Ok(()),
        Ok(salida) if salida.codigo == Some(22) => {
            Err("La descarga no está disponible en este momento. Inténtalo más tarde o instálalo a mano.".into())
        }
        _ => Err(SIN_INTERNET.into()),
    }
}

fn consultar_texto(url: &str, cabeceras: &[&str], max_segundos: u64, permitir_http_local: bool) -> Option<String> {
    let proto = protocolo_permitido(url, permitir_http_local)?;
    let mut orden = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    orden.args(["-fsSL", "--proto", proto, "--max-time", &max_segundos.to_string()]);
    for cabecera in cabeceras {
        orden.arg("-H").arg(cabecera);
    }
    orden.arg(url);
    let salida = ejecutar_proceso(orden, Duration::from_secs(max_segundos + 5)).ok()?;
    salida.exito.then_some(salida.salida)
}

pub(crate) struct RespuestaHttp {
    pub(crate) estado: u16,
    pub(crate) cuerpo: Vec<u8>,
    pub(crate) excedido: bool,
}

struct LimpiarArchivo(PathBuf);

impl Drop for LimpiarArchivo {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn ultimo_estado_http(texto: &str) -> Option<u16> {
    let mut ultimo = None;
    let mut inicio_bloque = true;
    for linea in texto.lines() {
        let linea = linea.strip_suffix('\r').unwrap_or(linea);
        if linea.is_empty() {
            inicio_bloque = true;
            continue;
        }
        if inicio_bloque {
            inicio_bloque = false;
            if let Some(resto) = linea.strip_prefix("HTTP/") {
                let mut partes = resto.split_whitespace();
                let _ver = partes.next();
                if let Some(cod) = partes
                    .next()
                    .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|c| c.parse::<u16>().ok())
                    .filter(|c| (200..=599).contains(c))
                {
                    ultimo = Some(cod);
                }
            }
        }
    }
    ultimo
}

/// Consulta o descarga con `curl` y tope estricto de bytes, devolviendo el estado HTTP final.
pub(crate) fn consultar_http(
    url: &str,
    max_bytes: usize,
    max_segundos: u64,
    permitir_http_local: bool,
) -> io::Result<RespuestaHttp> {
    const TOPE_CABECERAS: u64 = 64 * 1024;
    let Some(proto) = protocolo_permitido(url, permitir_http_local) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "dirección no permitida"));
    };
    let cabeceras_ruta = std::env::temp_dir().join(format!("manna-http-{}.hdr", azar_hex(8)));
    let _limpiar = LimpiarArchivo(cabeceras_ruta.clone());

    let mut orden = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    let max_time = max_segundos.to_string();
    orden
        .args([
            "-sS",
            "-L",
            "--max-redirs",
            "10",
            "--proto",
            proto,
            "--proto-redir",
            proto,
            "--max-time",
            &max_time,
            "-A",
            "Manna",
            "-D",
        ])
        .arg(&cabeceras_ruta)
        .arg("--url")
        .arg(url);
    preparar_comando(&mut orden);
    orden.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut hijo = orden.spawn()?;
    let stdout = hijo.stdout.take();

    let excedido = Arc::new(AtomicBool::new(false));
    let excedido_hilo = Arc::clone(&excedido);
    let lector = std::thread::spawn(move || {
        let Some(mut tuberia) = stdout else {
            return Vec::new();
        };
        let mut cuerpo = Vec::new();
        let mut trozo = [0u8; 16 * 1024];
        let mut total = 0usize;
        loop {
            match tuberia.read(&mut trozo) {
                Ok(0) => break,
                Ok(n) => {
                    total = total.saturating_add(n);
                    if total > max_bytes {
                        excedido_hilo.store(true, Ordering::Release);
                        cuerpo.clear();
                        break;
                    }
                    cuerpo.extend_from_slice(&trozo[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        cuerpo
    });

    let limite = Instant::now() + Duration::from_secs(max_segundos + 5);
    let estado_proceso = loop {
        // Comprobar el tope antes que try_wait: cerrar la tubería puede matar a curl con SIGPIPE.
        if excedido.load(Ordering::Acquire) {
            cerrar_arbol(&mut hijo);
            let _ = lector.join();
            return Ok(RespuestaHttp { estado: 200, cuerpo: Vec::new(), excedido: true });
        }
        match hijo.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= limite {
                    cerrar_arbol(&mut hijo);
                    let _ = lector.join();
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "tiempo agotado"));
                }
                std::thread::sleep(ESPERA_SONDEO);
            }
            Err(e) => {
                cerrar_arbol(&mut hijo);
                let _ = lector.join();
                return Err(e);
            }
        }
    };

    let cuerpo = lector.join().unwrap_or_default();
    if excedido.load(Ordering::Acquire) {
        return Ok(RespuestaHttp { estado: 200, cuerpo: Vec::new(), excedido: true });
    }
    if !estado_proceso.success() {
        return Err(io::Error::other("falló la petición HTTP"));
    }
    let archivo_cab = fs::File::open(&cabeceras_ruta)?;
    let mut bytes_cab = Vec::new();
    let _ = archivo_cab.take(TOPE_CABECERAS).read_to_end(&mut bytes_cab);
    let Some(estado) = ultimo_estado_http(&String::from_utf8_lossy(&bytes_cab)) else {
        return Err(io::Error::other("sin estado HTTP"));
    };
    Ok(RespuestaHttp { estado, cuerpo, excedido: false })
}

/// Apunta una letra recién instalada en `HKCU` para que la vean todos los programas del usuario en Windows.
#[cfg(windows)]
pub(crate) fn registrar_letra_windows(nombre_valor: &str, archivo: &Path) {
    let mut orden = Command::new("reg");
    orden
        .args([
            "add",
            r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts",
            "/v",
            nombre_valor,
            "/t",
            "REG_SZ",
            "/d",
        ])
        .arg(archivo)
        .arg("/f");
    let _ = ejecutar_proceso(orden, Duration::from_secs(10));
}

/// Abre una o varias carpetas en el Finder de macOS (`open` con lista de rutas).
#[cfg(target_os = "macos")]
pub(crate) fn abrir_en_finder(carpetas: &[PathBuf]) {
    let validas: Vec<&PathBuf> = carpetas.iter().filter(|c| c.is_absolute() && c.is_dir()).collect();
    if validas.is_empty() {
        return;
    }
    let mut orden = Command::new("open");
    orden
        .args(validas)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut hijo) = orden.spawn() {
        let _ = std::thread::spawn(move || {
            let _ = hijo.wait();
        });
    }
}

/// Extrae una versión `X.Y.Z` del nombre de archivo elegido en una lista de huellas (Node.js).
pub fn extraer_semver(texto: &str) -> Option<String> {
    let bytes = texto.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let inicio = i;
            let mut puntos = 0usize;
            while i < bytes.len() {
                let d0 = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == d0 {
                    break;
                }
                if puntos == 2 {
                    return Some(texto[inicio..i].to_string());
                }
                if i < bytes.len() && bytes[i] == b'.' {
                    puntos += 1;
                    i += 1;
                } else {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Lee `tag_name` de la respuesta de GitHub Releases para `yt-dlp`.
pub fn extraer_tag_github(json_texto: &str) -> Option<String> {
    let valor: Value = serde_json::from_str(json_texto).ok()?;
    let tag = valor["tag_name"].as_str()?.trim();
    (!tag.is_empty()).then(|| tag.to_string())
}

fn partes_version(texto: &str) -> Option<Vec<u64>> {
    let mut partes = Vec::new();
    for parte in texto.split('.') {
        if parte.is_empty() || !parte.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        partes.push(parte.parse::<u64>().ok()?);
    }
    (!partes.is_empty()).then_some(partes)
}

/// Dice si `publicada` debe reemplazar a `actual`: evita bajar a una versión anterior en números de versión.
pub fn necesita_actualizar(actual: &str, publicada: &str) -> bool {
    let a = actual.trim().trim_start_matches(['v', 'V']);
    let b = publicada.trim().trim_start_matches(['v', 'V']);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    match (partes_version(a), partes_version(b)) {
        (Some(pa), Some(pb)) => {
            let largo = pa.len().max(pb.len());
            for i in 0..largo {
                let va = pa.get(i).copied().unwrap_or(0);
                let vb = pb.get(i).copied().unwrap_or(0);
                if vb != va {
                    return vb > va;
                }
            }
            false
        }
        _ => a != b,
    }
}

fn consultar_version_publicada(spec: &Descarga) -> Option<String> {
    if let Some(patron) = spec.pick.as_deref() {
        let sums_url = spec.sums.as_deref()?;
        let lista = consultar_texto(sums_url, &[], SEGUNDOS_CONSULTA, spec.prueba)?;
        let elegido = elegir_nombre(&lista, patron)?;
        return extraer_semver(&elegido);
    }
    if let Some(latest_url) = spec.latest.as_deref() {
        let cabeceras = ["User-Agent: Manna", "Accept: application/vnd.github+json"];
        let cuerpo = consultar_texto(latest_url, &cabeceras, SEGUNDOS_CONSULTA, spec.prueba)?;
        return extraer_tag_github(&cuerpo);
    }
    None
}

fn descomprimir(archivo: &Path, destino: &Path) -> Result<(), String> {
    // tar viene con Windows 10 y 11 y con macOS, y abre .zip y .tar.gz.
    let mut orden = Command::new(if cfg!(windows) { "tar.exe" } else { "tar" });
    orden.arg("-xf").arg(archivo).arg("-C").arg(destino);
    match ejecutar_proceso(orden, TIMEOUT_DESCOMPRIMIR) {
        Ok(salida) if salida.exito => Ok(()),
        _ => Err("No se pudo abrir el archivo descargado. Instálalo a mano siguiendo los pasos.".into()),
    }
}

fn buscar_adentro(dir: &Path, nombre: &str) -> Option<PathBuf> {
    let entradas = fs::read_dir(dir).ok()?;
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        let Ok(tipo) = entrada.file_type() else { continue };
        if tipo.is_dir() {
            if let Some(hallado) = buscar_adentro(&ruta, nombre) {
                return Some(hallado);
            }
        } else if tipo.is_file() && entrada.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(nombre)) {
            return Some(ruta);
        }
    }
    None
}

fn buscar_carpeta(dir: &Path, nombre: &str) -> Option<PathBuf> {
    let entradas = fs::read_dir(dir).ok()?;
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        let Ok(tipo) = entrada.file_type() else { continue };
        if !tipo.is_dir() {
            continue;
        }
        if entrada.file_name().to_str() == Some(nombre) {
            return Some(ruta);
        }
        if let Some(hallada) = buscar_carpeta(&ruta, nombre) {
            return Some(hallada);
        }
    }
    None
}

fn instalar_carpeta(
    archivo: &Path,
    trabajo: &Path,
    carpeta: &Path,
    carpeta_prog: CarpetaPrograma,
    buscar: Option<&str>,
    version: Option<&str>,
) -> Result<(), String> {
    let nombre_buscar = buscar.unwrap_or(carpeta_prog.nombre);
    if !es_nombre_archivo(nombre_buscar)
        || !es_nombre_archivo(carpeta_prog.nombre)
        || !es_nombre_archivo(carpeta_prog.entrada)
    {
        return Err(format!("El archivo descargado no contiene {}. Vuelve a intentarlo.", carpeta_prog.nombre));
    }
    let abierto = trabajo.join("abierto");
    fs::create_dir_all(&abierto)
        .map_err(|_| "No se pudo abrir el archivo descargado. Instálalo a mano siguiendo los pasos.".to_string())?;
    descomprimir(archivo, &abierto)?;
    let hallada = buscar_carpeta(&abierto, nombre_buscar)
        .ok_or_else(|| format!("El archivo descargado no contiene {nombre_buscar}. Vuelve a intentarlo."))?;
    let indice = hallada.join(carpeta_prog.entrada);
    if !fs::symlink_metadata(&indice).is_ok_and(|m| m.is_file()) {
        return Err(format!(
            "El archivo descargado no contiene {nombre_buscar}/{}. Vuelve a intentarlo.",
            carpeta_prog.entrada
        ));
    }
    if let Some(ver) = version.map(str::trim).filter(|v| !v.is_empty()) {
        fs::write(hallada.join(ARCHIVO_VERSION_CARPETA), ver)
            .map_err(|_| "No se pudo preparar la carpeta descargada.".to_string())?;
    }
    let destino = carpeta.join(carpeta_prog.nombre);
    // Se aparta la anterior dentro de trabajo para restaurarla si falla el reemplazo.
    let respaldo = trabajo.join("anterior");
    let habia_anterior = fs::symlink_metadata(&destino).is_ok();
    if habia_anterior {
        renombrar_con_reintentos(&destino, &respaldo)
            .map_err(|_| "No se pudo guardar el programa en su carpeta. Cierra lo que lo esté usando y vuelve a intentarlo.".to_string())?;
    }
    if renombrar_con_reintentos(&hallada, &destino).is_err() {
        if habia_anterior {
            let _ = renombrar_con_reintentos(&respaldo, &destino);
        }
        return Err("No se pudo guardar el programa en su carpeta. Cierra lo que lo esté usando y vuelve a intentarlo.".into());
    }
    Ok(())
}

fn hacer_ejecutable(ruta: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        fs::set_permissions(ruta, fs::Permissions::from_mode(0o755))
    }
    #[cfg(not(unix))]
    {
        let _ = ruta;
        Ok(())
    }
}

fn renombrar_con_reintentos(origen: &Path, destino: &Path) -> io::Result<()> {
    let mut ultimo = None;
    for intento in 0..3 {
        match fs::rename(origen, destino) {
            Ok(()) => return Ok(()),
            Err(e) => {
                ultimo = Some(e);
                if intento < 2 {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
    }
    Err(ultimo.unwrap_or_else(|| io::Error::other("no se pudo reemplazar el archivo")))
}

struct LimpiarDir(PathBuf);

impl Drop for LimpiarDir {
    fn drop(&mut self) {
        for intento in 0..3 {
            match fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return,
                Err(_) if intento < 2 => std::thread::sleep(Duration::from_millis(150)),
                Err(_) => return,
            }
        }
    }
}

fn instalar_en_disco(spec: &Descarga, carpeta: &Path, prog: &Programa) -> Result<(), String> {
    fs::create_dir_all(carpeta).map_err(|_| "No se pudo preparar la carpeta de programas.".to_string())?;
    // Dentro de la misma carpeta de destino para que mover el archivo ya comprobado no cambie de disco.
    let trabajo = carpeta.join(format!(".descarga-{}", azar_hex(6)));
    fs::create_dir_all(&trabajo).map_err(|_| "No se pudo preparar la carpeta temporal.".to_string())?;
    let _limpiar = LimpiarDir(trabajo.clone());

    let mut texto_sums: Option<String> = None;
    let url = if let Some(patron) = spec.pick.as_deref() {
        let sums_url = spec
            .sums
            .as_deref()
            .ok_or_else(|| "No se pudo comprobar la descarga: falta su huella de verificación. Instálalo a mano.".to_string())?;
        let ruta_sums = trabajo.join("huellas.txt");
        descargar_archivo(sums_url, &ruta_sums, SEGUNDOS_HUELLA, spec.prueba)?;
        let contenido = fs::read_to_string(&ruta_sums).map_err(|_| SIN_INTERNET.to_string())?;
        let elegido = elegir_nombre(&contenido, patron)
            .ok_or_else(|| "No se encontró la descarga en la lista oficial. Instálalo a mano siguiendo los pasos.".to_string())?;
        let resuelta = resolver_url_relativa(sums_url, &elegido)
            .ok_or_else(|| "No se encontró la descarga en la lista oficial. Instálalo a mano siguiendo los pasos.".to_string())?;
        texto_sums = Some(contenido);
        resuelta
    } else {
        spec.url
            .clone()
            .ok_or_else(|| "No se encontró la descarga en la lista oficial. Instálalo a mano siguiendo los pasos.".to_string())?
    };

    let descarga = trabajo.join("descarga");
    descargar_archivo(&url, &descarga, SEGUNDOS_DESCARGA, spec.prueba)?;

    let esperada = if let Some(sums_url) = spec.sums.as_deref() {
        let contenido = match texto_sums {
            Some(c) => c,
            None => {
                let ruta_sums = trabajo.join("huellas.txt");
                descargar_archivo(sums_url, &ruta_sums, SEGUNDOS_HUELLA, spec.prueba)?;
                fs::read_to_string(&ruta_sums).map_err(|_| SIN_INTERNET.to_string())?
            }
        };
        let nombre = nombre_en_url(&url)
            .ok_or_else(|| "No se pudo comprobar la descarga: falta su huella de verificación. Instálalo a mano.".to_string())?;
        let hash = extraer_huella_de_lista(&contenido, nombre)
            .ok_or_else(|| "No se pudo comprobar la descarga: falta su huella de verificación. Instálalo a mano.".to_string())?;
        Some(hash)
    } else if let Some(sha_url) = spec.sha256.as_deref() {
        let ruta_sha = trabajo.join("huella.sha256");
        descargar_archivo(sha_url, &ruta_sha, SEGUNDOS_HUELLA, spec.prueba)?;
        let contenido = fs::read_to_string(&ruta_sha).map_err(|_| SIN_INTERNET.to_string())?;
        let hash = extraer_sha256(&contenido)
            .ok_or_else(|| "No se pudo comprobar la descarga: falta su huella de verificación. Instálalo a mano.".to_string())?;
        Some(hash)
    } else if !spec.prueba {
        return Err("No se pudo comprobar la descarga: falta su huella de verificación. Instálalo a mano.".into());
    } else {
        None
    };

    if let Some(esperada) = esperada {
        verificar_huella(&descarga, &esperada)?;
    }

    if let Some(carpeta_prog) = prog.carpeta {
        let version = spec.version.as_deref().or(Some(carpeta_prog.version));
        return instalar_carpeta(&descarga, &trabajo, carpeta, carpeta_prog, spec.carpeta.as_deref(), version);
    }

    let mut instalados: Vec<(PathBuf, PathBuf)> = Vec::new();
    if !spec.extraer.is_empty() {
        let abierto = trabajo.join("abierto");
        fs::create_dir_all(&abierto).map_err(|_| "No se pudo abrir el archivo descargado. Instálalo a mano siguiendo los pasos.".to_string())?;
        descomprimir(&descarga, &abierto)?;
        for nombre in &spec.extraer {
            if !es_nombre_archivo(nombre) {
                return Err(format!("El archivo descargado no contiene {nombre}. Instálalo a mano siguiendo los pasos."));
            }
            let hallado = buscar_adentro(&abierto, nombre)
                .ok_or_else(|| format!("El archivo descargado no contiene {nombre}. Instálalo a mano siguiendo los pasos."))?;
            instalados.push((hallado, carpeta.join(nombre)));
        }
    } else if let Some(archivo) = spec.archivo.as_deref().filter(|n| es_nombre_archivo(n)) {
        // Con su nombre antes de probarlo: en Windows sin «.exe» no se ejecuta.
        let candidato = trabajo.join(archivo);
        fs::rename(&descarga, &candidato).map_err(|_| "No se pudo preparar el programa descargado.".to_string())?;
        instalados.push((candidato, carpeta.join(archivo)));
    } else {
        return Err("No se encontró el archivo de destino para la descarga.".into());
    }

    for (origen, _) in &instalados {
        hacer_ejecutable(origen).map_err(|_| "No se pudo dar permiso de ejecución al programa descargado.".to_string())?;
    }

    // Se prueba el binario nuevo antes de reemplazar al que había para no dejar sin programa si falla.
    if let Some((primero, _)) = instalados.first() {
        let salida = ejecutar_salida(primero, prog.version_args, TIMEOUT_PROBAR);
        let valido = salida.as_deref().is_some_and(|texto| {
            let version = leer_version(prog.id, texto);
            cumple_minimo(prog.minimo, version.as_deref())
        });
        if !valido {
            return Err(format!("{} {NO_ARRANCA}", prog.nombre));
        }
    }

    for (origen, destino) in &instalados {
        renombrar_con_reintentos(origen, destino)
            .map_err(|_| "No se pudo guardar el programa en su carpeta. Cierra lo que lo esté usando y vuelve a intentarlo.".to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir_temporal(etiqueta: &str) -> (PathBuf, LimpiarDir) {
        let ruta = std::env::temp_dir().join(format!("manna-prog-{etiqueta}-{}", azar_hex(6)));
        fs::create_dir_all(&ruta).unwrap();
        (ruta.clone(), LimpiarDir(ruta))
    }

    #[test]
    fn lee_version_de_cada_programa() {
        assert_eq!(
            leer_version("ffmpeg", "ffmpeg version 7.1.1 Copyright (c) 2000-2024 the FFmpeg developers\nbuilt with clang"),
            Some("7.1.1".into())
        );
        assert_eq!(
            leer_version("ffmpeg", "ffmpeg version N-118000-g1234abcd-20250101 ..."),
            Some("N-118000-g1234abcd-20250101".into())
        );
        assert_eq!(leer_version("ffmpeg", "salida inesperada"), None);

        assert_eq!(leer_version("yt-dlp", "2025.02.19\n"), Some("2025.02.19".into()));
        assert_eq!(leer_version("yt-dlp", "  2099.01.01 \r\n"), Some("2099.01.01".into()));
        assert_eq!(leer_version("yt-dlp", "   \n"), None);

        assert_eq!(leer_version("node", "v22.14.0\n"), Some("22.14.0".into()));
        assert_eq!(leer_version("node", "v24.1.0\r\n"), Some("24.1.0".into()));
        assert_eq!(leer_version("node", "22.14.0\n"), None);

        assert_eq!(leer_version("deckcraft", "deckcraft-cli 0.12.0\n"), Some("0.12.0".into()));
        assert_eq!(leer_version("deckcraft", "deckcraft-cli 0.10.0 (abc123)\r\n"), Some("0.10.0".into()));
        assert_eq!(leer_version("deckcraft", "aviso\ndeckcraft-cli 0.12.0\n"), Some("0.12.0".into()));
        assert_eq!(leer_version("deckcraft", "salida inesperada"), None);
        assert_eq!(leer_version("deckcraft", "deckcraft-cli   \n"), None);

        assert!(cumple_minimo(Some(22), Some("22.0.0")));
        assert!(cumple_minimo(Some(22), Some("24.3.1")));
        assert!(!cumple_minimo(Some(22), Some("21.9.9")));
        assert!(!cumple_minimo(Some(22), Some("18.20.4")));
        assert!(!cumple_minimo(Some(22), None));
    }

    #[test]
    fn orden_de_busqueda_prioriza_la_copia_propia() {
        let (base, _limpiar) = dir_temporal("orden");
        let propia = base.join("herramientas");
        let sistema = base.join("sistema");
        fs::create_dir_all(&propia).unwrap();
        fs::create_dir_all(&sistema).unwrap();

        let nombre = nombre_ejecutable("yt-dlp");
        let en_propia = propia.join(&nombre);
        let en_sistema = sistema.join(&nombre);
        fs::write(&en_propia, b"propia").unwrap();
        fs::write(&en_sistema, b"sistema").unwrap();

        let dirs = directorios_busqueda_con(&propia, true, std::slice::from_ref(&sistema));
        assert_eq!(dirs[0], propia);
        assert_eq!(buscar_binario("yt-dlp", &dirs), Some(en_propia.clone()));

        fs::remove_file(&en_propia).unwrap();
        assert_eq!(buscar_binario("yt-dlp", &dirs), Some(en_sistema));

        let solo_propia = directorios_busqueda_con(&propia, false, std::slice::from_ref(&sistema));
        assert_eq!(solo_propia, [propia]);
        assert_eq!(buscar_binario("yt-dlp", &solo_propia), None);
    }

    #[test]
    fn estado_con_y_sin_manna_falta() {
        let (base, _limpiar) = dir_temporal("estado");
        let propia = base.join("herramientas");
        let sistema = base.join("sistema");
        fs::create_dir_all(&propia).unwrap();
        fs::create_dir_all(&sistema).unwrap();

        for bin in ["ffmpeg", "ffprobe", "node"] {
            fs::write(sistema.join(nombre_ejecutable(bin)), b"sys").unwrap();
        }
        fs::write(propia.join(nombre_ejecutable("yt-dlp")), b"own").unwrap();

        let probar_falso = |ruta: &Path, _args: &[&str]| -> Option<String> {
            let nombre = ruta.file_name()?.to_str()?;
            if nombre.starts_with("ffmpeg") {
                Some("ffmpeg version 7.1.1 Copyright".into())
            } else if nombre.starts_with("yt-dlp") {
                Some("2099.01.01\n".into())
            } else if nombre.starts_with("node") {
                Some("v22.14.0\n".into())
            } else {
                None
            }
        };

        // Sin MANNA_FALTA: se encuentran los tres (ffmpeg y node del sistema, yt-dlp propio).
        let ocultos_vacios = parsear_falta("");
        let mut sin_falta = HashMap::new();
        for prog in &CATALOGO {
            if let Some(h) = detectar_con(prog, &propia, !ocultos_vacios.contains(prog.id), std::slice::from_ref(&sistema), probar_falso) {
                sin_falta.insert(prog.id, h);
            }
        }
        let descargas = descargas_para(Plataforma::Mac, "arm64", None);
        let estado = construir_estado(&sin_falta, &descargas, &HashSet::new(), Plataforma::Mac);
        assert_eq!(estado["checked"], true);
        assert_eq!(estado["pending"], 0);
        let lista = estado["list"].as_array().unwrap();
        assert_eq!(lista.len(), 5);
        let ffmpeg = lista.iter().find(|t| t["id"] == "ffmpeg").unwrap();
        assert_eq!(ffmpeg["found"], true);
        assert_eq!(ffmpeg["version"], "7.1.1");
        assert!(ffmpeg["detail"].is_null());
        assert_eq!(ffmpeg["installable"], false);
        let ytdlp = lista.iter().find(|t| t["id"] == "yt-dlp").unwrap();
        assert_eq!(ytdlp["found"], true);
        assert_eq!(ytdlp["version"], "2099.01.01");
        assert_eq!(ytdlp["detail"], "Instalado por Manna");
        assert_eq!(ytdlp["installable"], true);
        let node = lista.iter().find(|t| t["id"] == "node").unwrap();
        assert_eq!(node["found"], true);
        assert_eq!(node["version"], "22.14.0");
        assert_eq!(node["installable"], true);
        let dc = lista.iter().find(|t| t["id"] == "deckcraft").unwrap();
        assert_eq!(dc["found"], false);
        assert_eq!(dc["level"], "optional");
        assert_eq!(dc["installable"], true);
        let dcw = lista.iter().find(|t| t["id"] == "deckcraft-web").unwrap();
        assert_eq!(dcw["found"], false);
        assert_eq!(dcw["level"], "optional");
        assert_eq!(dcw["installable"], true);

        // Con MANNA_FALTA: los del sistema desaparecen, pero yt-dlp en herramientas/ sigue contando.
        let ocultos = parsear_falta("ffmpeg, yt-dlp, node");
        let mut con_falta = HashMap::new();
        for prog in &CATALOGO {
            if let Some(h) = detectar_con(prog, &propia, !ocultos.contains(prog.id), std::slice::from_ref(&sistema), probar_falso) {
                con_falta.insert(prog.id, h);
            }
        }
        let estado_falta = construir_estado(&con_falta, &descargas, &HashSet::new(), Plataforma::Mac);
        assert_eq!(estado_falta["pending"], 2);
        let lista_falta = estado_falta["list"].as_array().unwrap();
        assert_eq!(lista_falta.iter().find(|t| t["id"] == "ffmpeg").unwrap()["found"], false);
        assert_eq!(lista_falta.iter().find(|t| t["id"] == "node").unwrap()["found"], false);
        let ytdlp_falta = lista_falta.iter().find(|t| t["id"] == "yt-dlp").unwrap();
        assert_eq!(ytdlp_falta["found"], true);
        assert_eq!(ytdlp_falta["detail"], "Instalado por Manna");

        // Un Node anterior al 22 cuenta como que falta incluso sin MANNA_FALTA.
        let prog_node = buscar_catalogo("node").unwrap();
        let node_viejo = detectar_con(prog_node, &propia, true, std::slice::from_ref(&sistema), |_, _| Some("v20.11.0\n".into()));
        assert!(node_viejo.is_none());
    }

    #[test]
    fn comprueba_huella_buena_y_mala() {
        let (base, _limpiar) = dir_temporal("huella");
        let archivo = base.join("muestra.bin");
        fs::write(&archivo, b"abc").unwrap();

        let buena = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let mala = "0000000000000000000000000000000000000000000000000000000000000000";

        assert_eq!(sha256_archivo(&archivo).unwrap(), buena);
        assert!(verificar_huella(&archivo, buena).is_ok());
        assert!(verificar_huella(&archivo, &buena.to_ascii_uppercase()).is_ok());
        assert!(verificar_huella(&archivo, mala).is_err());

        let lista_sums = format!(
            "{mala}  node-v24.1.0-win-x64.zip\n{buena}  node-v24.1.0-darwin-arm64.tar.gz\n{buena} *yt-dlp_macos\n"
        );
        assert_eq!(
            elegir_nombre(&lista_sums, "node-v[0-9.]+-darwin-arm64\\.tar\\.gz"),
            Some("node-v24.1.0-darwin-arm64.tar.gz".into())
        );
        assert_eq!(
            extraer_huella_de_lista(&lista_sums, "node-v24.1.0-darwin-arm64.tar.gz"),
            Some(buena.into())
        );
        assert_eq!(extraer_huella_de_lista(&lista_sums, "yt-dlp_macos"), Some(buena.into()));
        assert_eq!(extraer_huella_de_lista(&lista_sums, "otro"), None);
        assert_eq!(
            resolver_url_relativa("https://nodejs.org/dist/latest-v24.x/SHASUMS256.txt", "node-v24.1.0-darwin-arm64.tar.gz"),
            Some("https://nodejs.org/dist/latest-v24.x/node-v24.1.0-darwin-arm64.tar.gz".into())
        );
    }

    #[test]
    fn descargas_oficiales_y_sustitucion_de_prueba() {
        let win = descargas_para(Plataforma::Windows, "x64", None);
        assert!(
            win.contains_key("ffmpeg")
                && win.contains_key("yt-dlp")
                && win.contains_key("node")
                && win.contains_key("deckcraft")
                && win.contains_key("deckcraft-web")
        );
        let dc_win = win.get("deckcraft").unwrap();
        assert_eq!(
            dc_win.url.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-cli-0.12.0-1/deckcraft-cli-manna-windows-x64.zip")
        );
        assert_eq!(
            dc_win.sums.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-cli-0.12.0-1/SHA256SUMS.txt")
        );
        assert_eq!(dc_win.extraer, vec!["deckcraft-cli.exe"]);
        assert_eq!(dc_win.tamano.as_deref(), Some("45 MB"));
        assert!(dc_win.latest.is_none() && dc_win.pick.is_none());

        let mac_arm = descargas_para(Plataforma::Mac, "arm64", None);
        assert!(
            !mac_arm.contains_key("ffmpeg")
                && mac_arm.contains_key("yt-dlp")
                && mac_arm.contains_key("node")
                && mac_arm.contains_key("deckcraft")
                && mac_arm.contains_key("deckcraft-web")
        );
        let dc_arm = mac_arm.get("deckcraft").unwrap();
        assert_eq!(
            dc_arm.url.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-cli-0.12.0-1/deckcraft-cli-manna-macos-arm64.tar.gz")
        );
        assert_eq!(dc_arm.extraer, vec!["deckcraft-cli"]);
        let mac_x64 = descargas_para(Plataforma::Mac, "x64", None);
        assert_eq!(
            mac_x64.get("deckcraft").unwrap().url.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-cli-0.12.0-1/deckcraft-cli-manna-macos-x64.tar.gz")
        );

        let dcw = mac_arm.get("deckcraft-web").unwrap();
        assert_eq!(dcw, win.get("deckcraft-web").unwrap());
        assert_eq!(
            dcw.url.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-web-0.12.0-4/deckcraft-web-manna.zip")
        );
        assert_eq!(
            dcw.sums.as_deref(),
            Some("https://github.com/delosriosmedia/deckcraft/releases/download/manna-web-0.12.0-4/SHA256SUMS.txt")
        );
        assert_eq!(dcw.carpeta.as_deref(), Some("deckcraft-web"));
        assert_eq!(dcw.version.as_deref(), Some(DECKCRAFT_WEB_VERSION));
        assert_eq!(dcw.tamano.as_deref(), Some("15 MB"));
        assert!(dcw.latest.is_none() && dcw.pick.is_none());

        let con_prueba = descargas_para(
            Plataforma::Otro,
            "x64",
            Some(r#"{"yt-dlp":{"url":"http://127.0.0.1:9000/yt-dlp","latest":"http://127.0.0.1:9000/latest","file":"yt-dlp"},"deckcraft-web":{"url":"http://127.0.0.1:9000/dcw.tar.gz","folder":"deckcraft-web","version":"prueba-1"}}"#),
        );
        let yt = con_prueba.get("yt-dlp").unwrap();
        assert!(yt.prueba);
        assert_eq!(yt.url.as_deref(), Some("http://127.0.0.1:9000/yt-dlp"));
        assert_eq!(yt.latest.as_deref(), Some("http://127.0.0.1:9000/latest"));
        assert_eq!(yt.archivo.as_deref(), Some("yt-dlp"));
        let dcw_prueba = con_prueba.get("deckcraft-web").unwrap();
        assert!(dcw_prueba.prueba);
        assert_eq!(dcw_prueba.carpeta.as_deref(), Some("deckcraft-web"));
        assert_eq!(dcw_prueba.version.as_deref(), Some("prueba-1"));
    }

    #[test]
    fn detecta_deckcraft_web_y_ofrece_actualizar_si_cambia_version() {
        let (base, _limpiar) = dir_temporal("dcw-detectar");
        let propia = base.join("herramientas");
        let dcw_dir = propia.join("deckcraft-web");
        fs::create_dir_all(&dcw_dir).unwrap();
        let prog = buscar_catalogo("deckcraft-web").unwrap();
        let descargas = descargas_para(Plataforma::Mac, "arm64", None);

        // Sin index.html no se da por encontrado.
        fs::write(dcw_dir.join("app.js"), b"// sin indice").unwrap();
        assert!(detectar_con(prog, &propia, true, &[], |_, _| None).is_none());

        // Con index.html y sin version-manna.txt: versión "anterior" y ofrece actualizar.
        fs::write(dcw_dir.join("index.html"), b"<!doctype html>").unwrap();
        let sin_ver = detectar_con(prog, &propia, true, &[], |_, _| None).unwrap();
        assert_eq!(sin_ver.version.as_deref(), Some("anterior"));
        assert_eq!(
            sin_ver.archivos.get("deckcraft-web").map(PathBuf::as_path),
            Some(dcw_dir.join("index.html").as_path())
        );
        let mut encontrados = HashMap::new();
        encontrados.insert(prog.id, sin_ver);
        let estado = construir_estado(&encontrados, &descargas, &HashSet::new(), Plataforma::Mac);
        let item = estado["list"].as_array().unwrap().iter().find(|t| t["id"] == "deckcraft-web").unwrap();
        assert_eq!(item["found"], true);
        assert_eq!(item["version"], "anterior");
        assert!(item["update"].as_str().is_some());

        // Con otra versión en version-manna.txt: la informa y sigue ofreciendo actualizar.
        fs::write(dcw_dir.join(ARCHIVO_VERSION_CARPETA), "manna-web-0.12.0-2\n").unwrap();
        let otra = detectar_con(prog, &propia, true, &[], |_, _| None).unwrap();
        assert_eq!(otra.version.as_deref(), Some("manna-web-0.12.0-2"));
        encontrados.insert(prog.id, otra);
        let estado = construir_estado(&encontrados, &descargas, &HashSet::new(), Plataforma::Mac);
        let item = estado["list"].as_array().unwrap().iter().find(|t| t["id"] == "deckcraft-web").unwrap();
        assert_eq!(item["found"], true);
        assert_eq!(item["version"], "manna-web-0.12.0-2");
        assert!(item["update"].as_str().is_some());

        // Con la versión fija: encontrado y sin aviso de actualizar.
        fs::write(dcw_dir.join(ARCHIVO_VERSION_CARPETA), format!("{DECKCRAFT_WEB_VERSION}\n")).unwrap();
        let fija = detectar_con(prog, &propia, true, &[], |_, _| None).unwrap();
        assert_eq!(fija.version.as_deref(), Some(DECKCRAFT_WEB_VERSION));
        encontrados.insert(prog.id, fija);
        let estado = construir_estado(&encontrados, &descargas, &HashSet::new(), Plataforma::Mac);
        let item = estado["list"].as_array().unwrap().iter().find(|t| t["id"] == "deckcraft-web").unwrap();
        assert_eq!(item["found"], true);
        assert_eq!(item["version"], DECKCRAFT_WEB_VERSION);
        assert!(item["update"].is_null());

        // MANNA_FALTA oculta la carpeta incluso si está en herramientas/.
        assert!(detectar_con(prog, &propia, false, &[], |_, _| None).is_none());
    }

    fn empaquetar_tar_gz(origen: &Path, entrada: &str, salida: &Path) {
        let mut orden = Command::new(if cfg!(windows) { "tar.exe" } else { "tar" });
        orden.arg("-czf").arg(salida).arg("-C").arg(origen).arg(entrada);
        let res = ejecutar_proceso(orden, TIMEOUT_DESCOMPRIMIR).unwrap();
        assert!(res.exito, "tar no pudo crear el paquete de prueba: {}", res.texto);
    }

    #[test]
    fn instalar_carpeta_reemplaza_y_conserva_la_anterior_si_falta_index() {
        let (base, _limpiar) = dir_temporal("dcw-instalar");
        let herramientas = base.join("herramientas");
        fs::create_dir_all(&herramientas).unwrap();
        let prog = buscar_catalogo("deckcraft-web").unwrap();
        let carpeta_prog = prog.carpeta.unwrap();

        let instalar = |paquete: &Path, version: &str| -> Result<(), String> {
            let trabajo = herramientas.join(format!(".descarga-{}", azar_hex(6)));
            fs::create_dir_all(&trabajo).unwrap();
            let _limpiar_trabajo = LimpiarDir(trabajo.clone());
            instalar_carpeta(paquete, &trabajo, &herramientas, carpeta_prog, None, Some(version))
        };

        // Primera instalación: deja la carpeta completa y su archivo de versión.
        let origen1 = base.join("origen1");
        fs::create_dir_all(origen1.join("deckcraft-web").join("assets")).unwrap();
        fs::write(origen1.join("deckcraft-web").join("index.html"), "<title>v1</title>").unwrap();
        fs::write(origen1.join("deckcraft-web").join("assets").join("app.js"), "v1").unwrap();
        fs::write(origen1.join("deckcraft-web").join("viejo.txt"), "solo-v1").unwrap();
        let pkg1 = base.join("v1.tar.gz");
        empaquetar_tar_gz(&origen1, "deckcraft-web", &pkg1);

        instalar(&pkg1, "manna-web-prueba-1").unwrap();
        let destino = herramientas.join("deckcraft-web");
        assert_eq!(fs::read_to_string(destino.join("index.html")).unwrap(), "<title>v1</title>");
        assert_eq!(fs::read_to_string(destino.join("assets").join("app.js")).unwrap(), "v1");
        assert_eq!(fs::read_to_string(destino.join("viejo.txt")).unwrap(), "solo-v1");
        assert_eq!(fs::read_to_string(destino.join(ARCHIVO_VERSION_CARPETA)).unwrap(), "manna-web-prueba-1");

        // Un paquete sin index.html falla y deja la carpeta anterior intacta.
        let origen_roto = base.join("origen-roto");
        fs::create_dir_all(origen_roto.join("deckcraft-web")).unwrap();
        fs::write(origen_roto.join("deckcraft-web").join("solo.js"), "roto").unwrap();
        let pkg_roto = base.join("roto.tar.gz");
        empaquetar_tar_gz(&origen_roto, "deckcraft-web", &pkg_roto);

        let err = instalar(&pkg_roto, "manna-web-rota").unwrap_err();
        assert!(err.contains("index.html"), "error inesperado: {err}");
        assert_eq!(fs::read_to_string(destino.join("index.html")).unwrap(), "<title>v1</title>");
        assert_eq!(fs::read_to_string(destino.join("viejo.txt")).unwrap(), "solo-v1");
        assert_eq!(fs::read_to_string(destino.join(ARCHIVO_VERSION_CARPETA)).unwrap(), "manna-web-prueba-1");
        assert!(!destino.join("solo.js").exists());

        // Un paquete válido reemplaza la carpeta entera (sin restos de la anterior).
        let origen2 = base.join("origen2");
        fs::create_dir_all(origen2.join("deckcraft-web").join("assets")).unwrap();
        fs::write(origen2.join("deckcraft-web").join("index.html"), "<title>v2</title>").unwrap();
        fs::write(origen2.join("deckcraft-web").join("assets").join("nuevo.js"), "v2").unwrap();
        let pkg2 = base.join("v2.tar.gz");
        empaquetar_tar_gz(&origen2, "deckcraft-web", &pkg2);

        instalar(&pkg2, DECKCRAFT_WEB_VERSION).unwrap();
        assert_eq!(fs::read_to_string(destino.join("index.html")).unwrap(), "<title>v2</title>");
        assert_eq!(fs::read_to_string(destino.join("assets").join("nuevo.js")).unwrap(), "v2");
        assert!(!destino.join("viejo.txt").exists());
        assert_eq!(fs::read_to_string(destino.join(ARCHIVO_VERSION_CARPETA)).unwrap(), DECKCRAFT_WEB_VERSION);

        let restantes: Vec<String> = fs::read_dir(&herramientas)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(restantes, vec!["deckcraft-web"]);
    }

    #[test]
    fn compara_versiones_para_poner_al_dia() {
        assert!(necesita_actualizar("2025.02.19", "2025.03.01"));
        assert!(necesita_actualizar("2025.02.19", "2025.02.19.1"));
        assert!(!necesita_actualizar("2025.02.19", "2025.02.19"));
        assert!(!necesita_actualizar("2025.02.19", "2025.2.19"));
        assert!(!necesita_actualizar("2099.01.01", "2026.12.01"));

        assert!(necesita_actualizar("24.2.0", "24.10.0"));
        assert!(necesita_actualizar("v24.1.0", "24.1.1"));
        assert!(!necesita_actualizar("24.10.0", "24.2.0"));
        assert!(!necesita_actualizar("24.1.0", "v24.1.0"));
        assert!(!necesita_actualizar("", "24.1.0"));
        assert!(!necesita_actualizar("24.1.0", ""));

        assert!(necesita_actualizar("2025.02.19-rc1", "2025.02.19"));
        assert!(!necesita_actualizar("dev", "dev"));

        assert_eq!(extraer_semver("node-v24.10.2-darwin-arm64.tar.gz"), Some("24.10.2".into()));
        assert_eq!(extraer_semver("node-v24.1.0-win-x64.zip"), Some("24.1.0".into()));
        assert_eq!(extraer_semver("24.1."), None);
        assert_eq!(extraer_semver("sin-version.zip"), None);
        assert_eq!(extraer_tag_github(r#"{"tag_name":"2026.12.05"}"#), Some("2026.12.05".into()));
        assert_eq!(extraer_tag_github(r#"{"tag_name":""}"#), None);
        assert_eq!(extraer_tag_github("no json"), None);
    }

    #[cfg(unix)]
    #[test]
    fn ejecutar_hasta_corta_al_bastar_y_lee_cuando_termina() {
        let mut lenta = Command::new("sh");
        lenta.args(["-c", "printf x; sleep 5"]);
        let inicio = Instant::now();
        let (leido, fin) = ejecutar_hasta(lenta, Duration::from_secs(10), |b| !b.is_empty()).unwrap();
        assert_eq!(fin, FinLectura::Cortado);
        assert_eq!(leido, b"x");
        assert!(inicio.elapsed() < Duration::from_secs(2));

        let mut corta = Command::new("sh");
        corta.args(["-c", "printf hola"]);
        let (leido, fin) = ejecutar_hasta(corta, Duration::from_secs(5), |_| false).unwrap();
        assert_eq!(fin, FinLectura::Termino { exito: true });
        assert_eq!(leido, b"hola");
    }
}
