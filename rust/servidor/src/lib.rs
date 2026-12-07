//! Manna rust: el servidor (fase E3, partes 1 y 3 de `docs/plan-escritorio-rust.md`). Es el núcleo de Manna web
//! (`server/core/` y `server/app.js`) en Rust: estado por espacios, tiempo real, órdenes con permisos, sesiones,
//! usuarios y PIN, almacén y tareas, con el mismo contrato por HTTP (`test/contrato/`).
//!
//! Un módulo es una función `fn(&App) -> Router<App>` de la lista `MODULOS`, como `MODULES` de `server/app.js`. En ella
//! registra su espacio (`app.estado.registrar`, o `registrar_personal` si cada sesión ve otro), sus órdenes
//! (`app.accion("modulo.verbo", Some("modulo.permiso"), |app, ctx, datos| async move { … })`), sus archivos
//! (`app.almacen`), sus carpetas (`app.montar`) y devuelve sus rutas de lectura y subida (axum, con `Ctx`).
//! Un tipo de contenido proyectable se registra con `app.tipo("nombre", Arc::new(MiTipo))` (ver `modulos/tipos.rs`);
//! lo que otro módulo usa de él, con `app.dar_servicio(Arc::new(…))` y `app.servicio::<T>()` (`app.services`).
pub mod almacen;
pub mod candado;
pub mod cortafuegos;
pub mod estado;
mod estatico;
pub mod funciones;
pub mod http;
pub mod modulos;
pub mod pantalla_externa;
pub mod programas;
pub mod recordadas;
pub mod red;
pub mod sesiones;
pub mod tareas;
pub mod tiempo_real;
pub mod usuarios;
pub mod ventana;

use almacen::Almacen;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    response::Response,
    routing::{get, post},
    Router,
};
use estado::Estado;
use http::{json, json_con, Ctx, Cuerpo, HttpError};
use modulos::tipos::Tipo;
use programas::Programas;
use recordadas::{Guardada, Recordadas};
use serde_json::{json as valor, Value};
use sesiones::Sesiones;
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    fs,
    future::Future,
    io,
    net::Ipv4Addr,
    ops::Deref,
    path::PathBuf,
    pin::Pin,
    process::{Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tareas::Tareas;
use tiempo_real::TiempoReal;
use tokio::sync::watch;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Para añadir un módulo: su archivo en `src/modulos/` y su función aquí. Las capas van al final: leen los tipos de todos.
const MODULOS: [fn(&App) -> Router<App>; 14] = [
    modulos::sistema::registrar,
    modulos::usuarios::registrar,
    modulos::biblia::registrar,
    modulos::himnario::registrar,
    modulos::proyeccion::registrar,
    modulos::orden::registrar,
    modulos::medios::registrar,
    modulos::presentaciones::registrar,
    modulos::paginas::registrar,
    modulos::textos::registrar,
    modulos::tiempo::registrar,
    modulos::navegador::registrar,
    modulos::archivos::registrar,
    modulos::capas::registrar,
];

type Respuesta = Pin<Box<dyn Future<Output = Result<Value, HttpError>> + Send>>;
type Manejador = Arc<dyn Fn(App, Ctx, Value) -> Respuesta + Send + Sync>;
type Carpeta = Arc<dyn Fn() -> PathBuf + Send + Sync>;
type Cierre = Box<dyn Fn(&App) + Send>;

#[derive(Clone)]
struct Accion {
    permiso: Option<&'static str>,
    manejar: Manejador,
}

/// Dónde está lo de la iglesia. Cambia con Manna abierto (`system.contentSet`): quien lo use se suscribe.
#[derive(Clone, Debug)]
pub struct Contenido {
    pub dir: PathBuf,
    pub biblias: PathBuf,
    pub medios: PathBuf,
    pub himnario: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fin {
    Apagar,
    Reiniciar,
}

/// Lo que recibe cada módulo (el `app` de Manna web).
#[derive(Clone)]
pub struct App(Arc<Nucleo>);

impl Deref for App {
    type Target = Nucleo;
    fn deref(&self) -> &Nucleo {
        &self.0
    }
}

pub struct Nucleo {
    pub datos: PathBuf,
    pub web: PathBuf,
    /// Identifica esta instalación (`ajustes.json → id`, el de `GET /api/ping`).
    pub id: String,
    /// La clave de este arranque: sin su cookie, ni apagar ni reiniciar (sección 4 del plan).
    pub clave_arranque: String,
    pub nombre_red: String,
    pub(crate) ips_locales: watch::Sender<Vec<Ipv4Addr>>,
    pub ajustes: Almacen,
    pub estado: Estado,
    pub tiempo_real: TiempoReal,
    pub sesiones: Sesiones,
    pub tareas: Tareas,
    pub programas: Programas,
    pub recordadas: Recordadas,
    pub contenido: watch::Sender<Contenido>,
    acciones: Mutex<HashMap<String, Accion>>,
    montajes: Mutex<Vec<(String, Carpeta)>>,
    almacenes: Mutex<Vec<Arc<Almacen>>>,
    tipos: Mutex<HashMap<String, Arc<dyn Tipo>>>,
    servicios: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
    cierres: Mutex<Vec<Cierre>>,
    bloqueado: Mutex<Option<Value>>,
    fin: watch::Sender<Option<Fin>>,
}

impl App {
    pub fn nuevo(datos: PathBuf, contenido: PathBuf, web: PathBuf, clave_arranque: String) -> io::Result<App> {
        let ajustes = Almacen::abrir(&datos, "ajustes", valor!({}));
        let id = match ajustes.con(|v| v["id"].as_str().map(String::from)) {
            Some(id) => id,
            None => {
                let id = azar_hex(8);
                let _ = ajustes.cambiar(|v| {
                    v["id"] = valor!(id);
                    Ok::<_, HttpError>(())
                });
                id
            }
        };
        // La elegida en Ajustes; si no, la de la instalación. Las variables de Manna web mandan sobre cada parte.
        let dir = ajustes.con(|v| v["contenido"].as_str().map(PathBuf::from)).unwrap_or(contenido);
        let parte = |variable: &str, sub: &str| std::env::var_os(variable).filter(|v| !v.is_empty()).map_or_else(|| dir.join(sub), PathBuf::from);
        let contenido = Contenido { biblias: parte("MANNA_BIBLIAS", "Biblias"), medios: parte("MANNA_MEDIOS", "Medios"), himnario: parte("MANNA_HIMNARIO", "Himnario"), dir };
        fs::create_dir_all(&contenido.biblias)?;
        // Lo que se sube desde la app se guarda aquí y se sirve por /media/.
        let subidas = datos.join("media");
        fs::create_dir_all(&subidas)?;
        let mut ips_locales: Vec<Ipv4Addr> = manna_borde::red::interfaces_crudas(false).into_iter().map(|(_, ip, _)| ip).collect();
        ips_locales.sort_unstable();
        ips_locales.dedup();
        let estado = Estado::default();
        let app = App(Arc::new(Nucleo {
            tiempo_real: TiempoReal::nuevo(&estado),
            tareas: Tareas::nuevo(estado.clone()),
            programas: Programas::nuevo(&datos, estado.clone()),
            recordadas: Recordadas::default(),
            sesiones: Sesiones::abrir(&datos),
            estado,
            datos,
            web,
            id,
            clave_arranque,
            nombre_red: manna_borde::nombre_red(),
            ips_locales: watch::Sender::new(ips_locales),
            ajustes,
            contenido: watch::Sender::new(contenido),
            acciones: Mutex::default(),
            montajes: Mutex::default(),
            almacenes: Mutex::default(),
            tipos: Mutex::default(),
            servicios: Mutex::default(),
            cierres: Mutex::default(),
            bloqueado: Mutex::default(),
            fin: watch::Sender::new(None),
        }));
        app.montar("/media/", move || subidas.clone());
        Ok(app)
    }

    /// `app.action('modulo.verbo', { permission }, handler)`. El manejador recibe el `payload` (un objeto si llegó
    /// vacío) y devuelve lo que va en `{ result }`.
    pub fn accion<F, R>(&self, tipo: &str, permiso: Option<&'static str>, manejar: F)
    where
        F: Fn(App, Ctx, Value) -> R + Send + Sync + 'static,
        R: Future<Output = Result<Value, HttpError>> + Send + 'static,
    {
        let manejar: Manejador = Arc::new(move |app, ctx, datos| Box::pin(manejar(app, ctx, datos)));
        bloquear(&self.acciones).insert(tipo.into(), Accion { permiso, manejar });
    }

    /// `app.mount('/prefijo/', carpeta)`: la carpeta se pregunta en cada petición (la de contenido cambia).
    pub fn montar(&self, prefijo: &str, carpeta: impl Fn() -> PathBuf + Send + Sync + 'static) {
        bloquear(&self.montajes).push((prefijo.into(), Arc::new(carpeta)));
    }

    fn montada(&self, ruta: &str) -> Option<(PathBuf, String)> {
        let montajes = bloquear(&self.montajes);
        let (prefijo, carpeta) = montajes.iter().find(|(p, _)| ruta.starts_with(p.as_str()))?;
        Some((carpeta(), ruta[prefijo.len()..].into()))
    }

    /// `app.storage('nombre', porDefecto)`: se guarda lo pendiente al apagar.
    pub fn almacen(&self, nombre: &str, defecto: Value) -> Arc<Almacen> {
        let a = Arc::new(Almacen::abrir(&self.datos, nombre, defecto));
        bloquear(&self.almacenes).push(a.clone());
        a
    }

    /// `app.kind(nombre, def)`: un tipo de contenido proyectable.
    pub fn tipo(&self, nombre: &str, tipo: Arc<dyn Tipo>) {
        bloquear(&self.tipos).insert(nombre.into(), tipo);
    }

    pub fn tipo_de(&self, nombre: &str) -> Option<Arc<dyn Tipo>> {
        bloquear(&self.tipos).get(nombre).cloned()
    }

    /// Lo que un módulo ofrece a los demás (`app.services`), uno por tipo.
    pub fn dar_servicio<T: Any + Send + Sync>(&self, servicio: Arc<T>) {
        bloquear(&self.servicios).insert(TypeId::of::<T>(), servicio);
    }

    pub fn servicio<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        bloquear(&self.servicios).get(&TypeId::of::<T>()).cloned()?.downcast().ok()
    }

    /// `app.onClose`: lo que un módulo hace al apagar, antes de guardar lo pendiente.
    pub fn al_cerrar(&self, f: impl Fn(&App) + Send + 'static) {
        bloquear(&self.cierres).push(Box::new(f));
    }

    /// Cambia la carpeta de contenido y avisa a quien la sigue.
    pub fn poner_contenido(&self, dir: PathBuf) -> io::Result<()> {
        let nuevo = Contenido { biblias: dir.join("Biblias"), medios: dir.join("Medios"), himnario: dir.join("Himnario"), dir };
        fs::create_dir_all(&nuevo.biblias)?;
        self.contenido.send_replace(nuevo);
        Ok(())
    }

    /// Mantiene las IPv4 locales en memoria para comprobar `Host` sin bloquear cada petición.
    pub(crate) fn poner_ips_locales(&self, mut ips: Vec<Ipv4Addr>) {
        ips.sort_unstable();
        ips.dedup();
        self.ips_locales.send_if_modified(|actual| {
            if *actual == ips {
                return false;
            }
            *actual = ips;
            true
        });
    }

    /// Si otro Manna con el mismo nombre funciona en este equipo o en la red.
    pub fn esta_bloqueado(&self) -> bool {
        bloquear(&self.bloqueado).is_some()
    }

    pub fn poner_bloqueado(&self, valor_bloqueo: Option<Value>) {
        *bloquear(&self.bloqueado) = valor_bloqueo.clone();
        let nuevo = valor_bloqueo.unwrap_or(Value::Null);
        if self.estado.leer("system")["blocked"] != nuevo {
            self.estado.poner("system", valor!({ "blocked": nuevo }));
        }
    }

    /// Apaga o reinicia tras un instante, para que la respuesta llegue antes al navegador.
    pub fn terminar(&self, fin: Fin) {
        let app = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            // Lo primero que se pidió es lo que vale.
            app.fin.send_if_modified(|f| f.is_none() && f.replace(fin).is_none());
        });
    }

    fn vaciar(&self) {
        for f in bloquear(&self.cierres).iter() {
            f(self);
        }
        self.ajustes.vaciar();
        self.sesiones.vaciar();
        for a in bloquear(&self.almacenes).iter() {
            a.vaciar();
        }
    }
}

/// Las rutas del núcleo y las de cada módulo, con sus dos puertas (`http.rs`) y la interfaz de fondo.
pub fn rutas(app: &App) -> Router {
    app.accion("jobs.dismiss", Some("jobs.manage"), |app, _, datos| async move {
        app.tareas.descartar(&texto_js(&datos["id"]));
        Ok(Value::Null)
    });
    programas::registrar(app);
    let mut r = Router::new()
        .route("/api/action", post(orden))
        .route("/api/action/{clave}", get(estado_orden))
        .route("/api/state", get(foto))
        .merge(tiempo_real::rutas());
    for registrar in MODULOS {
        r = r.merge(registrar(app));
    }
    r.route_layer(middleware::from_fn_with_state(app.clone(), http::con_sesion_desde_internet))
        .method_not_allowed_fallback(estatico::servir)
        .fallback(estatico::servir)
        .layer(middleware::from_fn_with_state(app.clone(), http::contexto))
        .with_state(app.clone())
}

/// `POST /api/action` con `{ type, payload }`.
async fn orden(State(app): State<App>, ctx: Ctx, cabeceras: HeaderMap, Cuerpo(cuerpo): Cuerpo) -> Result<Response, HttpError> {
    let tipo = &cuerpo["type"];
    let accion = tipo.as_str().and_then(|t| bloquear(&app.acciones).get(t).cloned());
    let Some(accion) = accion else {
        let nombre = match cuerpo.get("type") { None => "undefined".into(), Some(Value::Null) => "null".into(), Some(t) => recortar(&texto_js(t), 60) };
        return Err(HttpError::new(404, format!("Manna no reconoce la orden «{nombre}». Si acabas de actualizarlo, reinícialo desde Ajustes.")));
    };
    if app.esta_bloqueado() && !matches!(tipo.as_str(), Some("system.shutdown" | "system.recheck")) {
        return Err(HttpError::new(409, http::BLOQUEADO));
    }
    ctx.exigir(accion.permiso)?;
    let datos = if verdadero(&cuerpo["payload"]) { cuerpo["payload"].clone() } else { valor!({}) };
    let Some(valor_clave) = cabeceras.get("x-manna-orden") else {
        let resultado = (accion.manejar)(app.clone(), ctx, datos).await?;
        return Ok(json(valor!({ "result": resultado })));
    };
    let Some(clave) = valor_clave.to_str().ok().filter(|s| recordadas::clave_valida(s)) else {
        return Err(HttpError::new(400, "La clave de la orden no es válida."));
    };
    let sesion = ctx.sesion.as_ref().map(|s| s.id.clone());
    let app_ejec = app.clone();
    let guardada = app.recordadas.ejecutar(clave, sesion, move || async move {
        match (accion.manejar)(app_ejec, ctx, datos).await {
            Ok(resultado) => Guardada { estado: StatusCode::OK, cuerpo: valor!({ "result": resultado }) },
            Err(err) => Guardada { estado: err.0, cuerpo: valor!({ "error": err.1 }) },
        }
    }).await?;
    Ok(json_con(guardada.estado, &guardada.cuerpo))
}

/// `GET /api/action/{clave}`: dice si esa sesión mandó esa clave y ya terminó.
async fn estado_orden(State(app): State<App>, ctx: Ctx, Path(clave): Path<String>) -> Response {
    let hecha = app.recordadas.hecha(&clave, ctx.sesion.as_ref().map(|s| s.id.as_str())).await;
    json(valor!({ "done": hecha }))
}

async fn foto(State(app): State<App>, ctx: Ctx) -> Response {
    json(app.estado.foto(ctx.sesion.as_ref(), ctx.ventana))
}

/// Arranca sin ventanas, con las variables de entorno de Manna web, y espera a que lo apaguen.
pub async fn arrancar() -> io::Result<()> {
    let carpetas = manna_datos::Carpetas::encontrar()?;
    if let candado::Copia::Otra(puerto) = candado::tomar(&carpetas.datos, activa("MANNA_REINICIO"))? {
        // Como Manna web: pulsar el icono con Manna abierto solo vuelve a mostrar su control.
        match puerto {
            Some(p) => {
                let control = match p { 80 => "http://127.0.0.1/control".to_string(), p => format!("http://127.0.0.1:{p}/control") };
                println!("Manna ya está abierto con estos datos. Se muestra el control: {control}");
                abrir_navegador(&control);
            }
            None => println!("Manna ya está abierto con estos datos."),
        }
        return Ok(());
    }
    // Con el candado ya nadie más usa estos datos; antes de abrir el puerto, para no borrar lo que suba la primera petición.
    vaciar_temporal(&carpetas.datos);
    fs::create_dir_all(carpetas.datos.join("tmp"))?;
    // shortcut: sin MANNA_WEB, la carpeta web/ de donde se abre; el instalador (E10) dirá dónde queda.
    let web = std::env::var_os("MANNA_WEB").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from("web"), PathBuf::from);
    let clave = std::env::var("MANNA_CLAVE_ARRANQUE").ok().filter(|c| !c.is_empty()).unwrap_or_else(|| azar_hex(16));
    let app = App::nuevo(carpetas.datos, carpetas.contenido, web, clave)?;
    let puerto = red::puerto_fijo(&app);
    let router = rutas(&app);
    tokio::join!(
        red::comprobar_al_arrancar(&app, puerto),
        app.programas.esperar_escaneo_inicial(),
    );
    let host = std::env::var("MANNA_HOST").ok().and_then(|h| h.parse().ok());
    let opciones = manna_borde::Opciones {
        puerto,
        host,
        certificado: (!activa("MANNA_SIN_HTTPS")).then(|| app.datos.join("certificado")),
    };
    let servidor = manna_borde::servir(router, opciones).await?;
    candado::anotar_puerto(&app.datos, servidor.puerto)?;
    let red = red::iniciar(&app, &servidor, host);
    // Con todos los tipos ya registrados (`listening` de Manna web).
    if !app.esta_bloqueado() {
        modulos::proyeccion::restaurar(&app);
    }
    // 127.0.0.1 y no localhost: en Windows localhost va primero a ::1, donde puede contestar otro programa.
    let control = match servidor.puerto { 80 => "http://127.0.0.1/control".to_string(), p => format!("http://127.0.0.1:{p}/control") };
    println!("Manna rust {VERSION}. En este equipo: {control}");
    // Tras un reinicio ya hay pestañas abiertas: se reconectan solas.
    if !activa("MANNA_REINICIO") || activa("MANNA_ABRIR") {
        abrir_navegador(&control);
    }
    let fin = esperar_fin(&app).await;
    println!("Manna se {}.", if fin == Fin::Reiniciar { "reinicia" } else { "apaga" });
    red.detener().await;
    app.tareas.cerrar();
    app.vaciar();
    servidor.cerrar();
    vaciar_temporal(&app.datos);
    if fin == Fin::Reiniciar {
        relanzar(&app);
    }
    std::process::exit(0)
}

async fn esperar_fin(app: &App) -> Fin {
    let mut fin = app.fin.subscribe();
    tokio::select! {
        _ = senal_de_cierre() => Fin::Apagar,
        Ok(f) = fin.wait_for(Option::is_some) => (*f).unwrap_or(Fin::Apagar),
    }
}

/// Ctrl+C y, fuera de Windows, también SIGTERM y SIGHUP, como Manna web.
async fn senal_de_cierre() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let (Ok(mut term), Ok(mut hup)) = (signal(SignalKind::terminate()), signal(SignalKind::hangup())) else { return ctrl_c.await };
        tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {}, _ = hup.recv() => {} }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}

/// La carpeta de archivos de paso se vacía al abrir y al cerrar.
fn vaciar_temporal(datos: &std::path::Path) {
    match fs::remove_dir_all(datos.join("tmp")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => eprintln!("No se pudo vaciar la carpeta temporal (se intenta la próxima vez): {e}"),
        _ => {}
    }
}

fn abrir_navegador(direccion: &str) {
    if activa("MANNA_NO_OPEN") {
        return;
    }
    let (programa, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(windows) {
        ("cmd", &["/c", "start", ""])
    } else {
        ("xdg-open", &[])
    };
    match Command::new(programa).args(args).arg(direccion).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        // Se espera aparte, para no dejar un proceso a medio cerrar.
        Ok(mut hijo) => {
            let _ = std::thread::spawn(move || hijo.wait());
        }
        Err(e) => eprintln!("No se pudo abrir el navegador: {e}"),
    }
}

/// Otra copia con el programa que haya ahora en disco y la misma clave del arranque: la ventana principal la conserva.
fn relanzar(app: &App) {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return eprintln!("No se pudo volver a abrir Manna: {e}"),
    };
    let mut orden = Command::new(exe);
    orden
        .args(std::env::args_os().skip(1))
        .env("MANNA_REINICIO", "1")
        .env("MANNA_ABRIR", "")
        .env("MANNA_CLAVE_ARRANQUE", &app.clave_arranque)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // La copia nueva sale del job de la app, que Windows cierra entero cuando la vieja termina (CREATE_BREAKAWAY_FROM_JOB).
        // Si quien lanzó a Manna no lo permite, se relanza como antes.
        orden.creation_flags(0x0800_0000 | 0x0100_0000); // CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB
        if orden.spawn().is_ok() {
            return;
        }
        orden.creation_flags(0x0800_0000);
    }
    if let Err(e) = orden.spawn() {
        eprintln!("No se pudo volver a abrir Manna: {e}");
    }
}

pub(crate) fn activa(variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|v| !v.is_empty())
}

/// Un candado que sigue sirviendo aunque otra petición fallara con él puesto.
pub fn bloquear<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn azar<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("el sistema no da números al azar");
    b
}

/// `crypto.randomBytes(n).toString('hex')`.
pub fn azar_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("el sistema no da números al azar");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `crypto.randomUUID()`.
pub fn uuid() -> String {
    let mut b: [u8; 16] = azar();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// `Date.now()`.
pub fn ahora_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Compara sin delatar por el tiempo dónde difieren.
pub fn iguales(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// `String(valor ?? '')` de JavaScript: lo que llega de la red puede no ser texto.
pub fn texto_js(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if !(n.is_i64() || n.is_u64()) && f.fract() == 0.0 && f.abs() < 1e21 => format!("{f:.0}"),
            _ => n.to_string(),
        },
        Value::Array(l) => l.iter().map(texto_js).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Si un valor es verdadero para JavaScript.
pub fn verdadero(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Un número entero (`Number.isInteger`), o `None`.
pub fn entero_js(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 9e15).map(|f| f as i64))
}

/// Los primeros `max` caracteres, contados en UTF-16 como `slice` de JavaScript.
pub fn recortar(texto: &str, max: usize) -> String {
    let mut largo = 0;
    texto.chars().take_while(|c| { largo += c.len_utf16(); largo <= max }).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn como_javascript() {
        assert_eq!(texto_js(&valor!(1234)), "1234");
        assert_eq!(texto_js(&valor!(1.5)), "1.5");
        assert_eq!(texto_js(&valor!(["12", null, 34])), "12,,34");
        assert_eq!(texto_js(&valor!({})), "[object Object]");
        assert!(!verdadero(&valor!(0)) && !verdadero(&valor!("")) && verdadero(&valor!([])));
        assert_eq!(recortar("ñandú", 3), "ñan");
        assert_eq!(recortar("a😀b", 2), "a");
        assert!(iguales(b"abc", b"abc") && !iguales(b"abc", b"abd") && !iguales(b"ab", b"abc"));
        assert_eq!(uuid().len(), 36);
    }
}
