//! El tiempo real (`server/core/realtime.js`): Server-Sent Events en `GET /api/events?rol=<rol>`. Eventos `hello`
//! (quién es esta conexión), `state` (todo, al conectar), `patch` (un espacio que cambió), `ping` (latido con la hora
//! del servidor), `signal` (un aviso para esa conexión sola) y `expired` (su sesión ya no existe: la página se recarga).
use crate::{
    ahora_ms, bloquear,
    estado::{Cambio, Estado},
    http::{json, Ctx, Cuerpo},
    recortar, verdadero, App,
};
use axum::{
    body::Body,
    extract::State,
    http::{header, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use percent_encoding::percent_decode_str;
use serde_json::{json as valor, Map, Value};
use std::{
    convert::Infallible,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    sync::{broadcast, mpsc},
    time::{interval_at, sleep, Instant},
};
use tokio_stream::{wrappers::ReceiverStream, StreamExt};

// Sección 8, puntos 3 y 4 del plan: latido cada 5 s (la página da la conexión por muerta a los 11 s) y, si a una conexión
// no se le puede entregar nada en 10 s (una wifi dormida que no cierra), se suelta y deja de contar como conectada.
const LATIDO: Duration = Duration::from_secs(5);
#[cfg(not(test))]
const SIN_AVANCE: Duration = Duration::from_secs(10);
#[cfg(test)]
const SIN_AVANCE: Duration = Duration::from_millis(100);

struct Cliente {
    id: String,
    rol: String,
    local: bool,
    /// La ventana principal: lleva la cookie de la clave del arranque.
    ventana: bool,
    puede_sonar: bool,
    ip: String,
    senales: mpsc::UnboundedSender<Value>,
}

#[derive(Default)]
pub struct TiempoReal {
    clientes: Mutex<Vec<Cliente>>,
    serie: AtomicU64,
    contando: AtomicBool,
}

impl TiempoReal {
    pub fn nuevo(estado: &Estado) -> TiempoReal {
        estado.registrar("conexiones", valor!({}));
        TiempoReal::default()
    }

    /// Un aviso solo para esa conexión (`realtime.tell`). Dice si la conexión sigue.
    pub fn avisar(&self, id: &str, datos: Value) -> bool {
        bloquear(&self.clientes).iter().find(|c| c.id == id).is_some_and(|c| c.senales.send(datos).is_ok())
    }

    /// Un aviso solo para las conexiones de la ventana principal.
    pub fn avisar_ventana(&self, datos: Value) {
        for c in bloquear(&self.clientes).iter().filter(|c| c.ventana) {
            let _ = c.senales.send(datos.clone());
        }
    }

    /// Suena una sola pantalla, siempre del equipo principal: su primera pantalla de proyección y, si no hay, su control.
    fn sonido(&self) -> Option<String> {
        let clientes = bloquear(&self.clientes);
        let pueden = || clientes.iter().filter(|c| c.local && c.puede_sonar);
        pueden().find(|c| c.rol == "proyeccion").or_else(|| pueden().find(|c| c.rol == "control" || c.rol == "alabanza")).map(|c| c.id.clone())
    }
}

pub fn rutas() -> Router<App> {
    Router::new().route("/api/events", get(eventos)).route("/api/events/sound", post(sonar))
}

fn evento(nombre: &str, datos: &str) -> String {
    format!("event: {nombre}\ndata: {datos}\n\n")
}

fn ping() -> String {
    evento("ping", &valor!({ "t": ahora_ms() }).to_string())
}

async fn eventos(State(app): State<App>, ctx: Ctx, uri: Uri) -> Response {
    let rol = parametro(uri.query(), "rol").filter(|r| !r.is_empty()).unwrap_or_else(|| "otro".into());
    let id = format!("c{}", app.tiempo_real.serie.fetch_add(1, SeqCst) + 1);
    let (senales_tx, senales) = mpsc::unbounded_channel();
    bloquear(&app.tiempo_real.clientes).push(Cliente { id: id.clone(), rol: recortar(&rol, 20), local: ctx.local, ventana: ctx.ventana, puede_sonar: true, ip: ctx.ip.clone(), senales: senales_tx });
    // Suscrito antes de leer el estado: así no se pierde un cambio que llegue en medio.
    let cambios = app.estado.suscribir();
    let (tx, rx) = mpsc::channel(16);
    let hola = valor!({ "id": id, "local": ctx.local }).to_string();
    let todo = app.estado.foto_con_revs(ctx.sesion.as_ref(), ctx.ventana).to_string();
    let _ = tx.try_send(format!("retry: 1500\n\n{}{}{}", evento("hello", &hola), evento("state", &todo), ping()));
    publicar_conteo(&app);
    tokio::spawn(atender(app, id, ctx.sesion.map(|s| s.id), ctx.ventana, cambios, senales, tx));
    let cabeceras = [
        (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONNECTION, "keep-alive"),
        (header::HeaderName::from_static("x-accel-buffering"), "no"),
    ];
    (cabeceras, Body::from_stream(ReceiverStream::new(rx).map(Ok::<_, Infallible>))).into_response()
}

async fn atender(app: App, id: String, sid: Option<String>, ventana: bool, mut cambios: broadcast::Receiver<Arc<Cambio>>, mut senales: mpsc::UnboundedReceiver<Value>, tx: mpsc::Sender<String>) {
    let mut latido = interval_at(Instant::now() + LATIDO, LATIDO);
    loop {
        let texto = tokio::select! {
            _ = tx.closed() => break,
            c = cambios.recv() => match c {
                Ok(c) => match para(&app, &c, sid.as_deref(), ventana) {
                    Some(texto) => texto,
                    None => continue,
                },
                // Se quedó atrás (una wifi lenta): recibe todo otra vez, como al reconectar.
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let sesion = sid.as_deref().and_then(|s| app.sesiones.de_id(s));
                    evento("state", &app.estado.foto_con_revs(sesion.as_ref(), ventana).to_string())
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            Some(s) = senales.recv() => evento("signal", &s.to_string()),
            _ = latido.tick() => ping(),
        };
        if !matches!(tokio::time::timeout(SIN_AVANCE, tx.send(texto)).await, Ok(Ok(()))) {
            break;
        }
    }
    bloquear(&app.tiempo_real.clientes).retain(|c| c.id != id);
    publicar_conteo(&app);
}

/// Lo de cada persona se mira en cada envío: así vale también si le cambian las funciones o cierra su sesión. Lo de la
/// ventana principal no le llega a nadie más (`None`).
fn para(app: &App, c: &Cambio, sid: Option<&str>, ventana: bool) -> Option<String> {
    if c.de_ventana && !ventana {
        return None;
    }
    if let Some(datos) = &c.datos {
        return Some(evento("patch", datos));
    }
    let sesion = sid.and_then(|s| app.sesiones.de_id(s));
    if sid.is_some() && sesion.is_none() {
        return Some(evento("expired", "{}"));
    }
    Some(evento("patch", &valor!({ "ns": c.ns, "state": app.estado.vista(&c.ns, &c.estado, sesion.as_ref()), "rev": c.rev }).to_string()))
}

/// El recuento se agrupa (uno cada 100 ms como mucho): con miles de conexiones a la vez, cada una lo reenviaba a todas.
fn publicar_conteo(app: &App) {
    if app.tiempo_real.contando.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    tokio::spawn(async move {
        sleep(Duration::from_millis(100)).await;
        app.tiempo_real.contando.store(false, SeqCst);
        let mut por_rol = Map::new();
        for c in bloquear(&app.tiempo_real.clientes).iter() {
            let n = por_rol.entry(c.rol.clone()).or_insert(valor!(0));
            *n = valor!(n.as_u64().unwrap_or(0) + 1);
        }
        app.estado.poner("conexiones", valor!({ "porRol": por_rol, "sonido": app.tiempo_real.sonido() }));
    });
}

/// Una pantalla dice si puede sonar o no; solo vale para su propia conexión.
async fn sonar(State(app): State<App>, ctx: Ctx, Cuerpo(cuerpo): Cuerpo) -> Response {
    let puede = verdadero(&cuerpo["able"]);
    let cambio = bloquear(&app.tiempo_real.clientes)
        .iter_mut()
        .find(|c| cuerpo["id"].as_str() == Some(c.id.as_str()) && c.ip == ctx.ip)
        .is_some_and(|c| std::mem::replace(&mut c.puede_sonar, puede) != puede);
    if cambio {
        publicar_conteo(&app);
    }
    json(valor!({ "sonido": app.tiempo_real.sonido() }))
}

/// `URLSearchParams.get`.
pub(crate) fn parametro(consulta: Option<&str>, nombre: &str) -> Option<String> {
    let leer = |t: &str| percent_decode_str(&t.replace('+', " ")).decode_utf8_lossy().into_owned();
    consulta?.split('&').find_map(|par| {
        let (k, v) = par.split_once('=').unwrap_or((par, ""));
        (leer(k) == nombre).then(|| leer(v))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_rol_de_la_direccion() {
        assert_eq!(parametro(Some("x=1&rol=orador%20sencillo"), "rol").as_deref(), Some("orador sencillo"));
        assert_eq!(parametro(Some("rol=a+b"), "rol").as_deref(), Some("a b"));
        assert_eq!(parametro(None, "rol"), None);
    }

    #[tokio::test]
    async fn un_espacio_personal_y_la_sesion_que_ya_no_existe() {
        let dir = std::env::temp_dir().join(format!("manna-tiempo-real-{}", crate::azar_hex(6)));
        let app = App::nuevo(dir.clone(), dir.join("Contenido"), dir.join("web"), "clave".into()).unwrap();
        app.estado.registrar_personal("orders", valor!({ "list": [1] }), |v, s| valor!({ "list": v["list"], "de": s.map(|s| s.funcion.id) }));
        let equipo = Ctx { local: true, internet: false, ip: "127.0.0.1".into(), sesion: None, ventana: false, https: false };
        let (cookie, _) = app.sesiones.entrar(&equipo, &valor!({ "role": "control" })).await.unwrap();
        let sid = app.sesiones.de_cookie(&cookie).unwrap().id;
        let mut cambios = app.estado.suscribir();
        app.estado.poner("orders", valor!({ "list": [2] }));
        let c = cambios.try_recv().unwrap();
        assert_eq!(para(&app, &c, Some(&sid), false), Some(evento("patch", r#"{"ns":"orders","state":{"list":[2],"de":"control"},"rev":1}"#)));
        assert_eq!(para(&app, &c, None, false), Some(evento("patch", r#"{"ns":"orders","state":{"list":[2],"de":null},"rev":1}"#)));
        // El navegador solo le llega a la ventana principal.
        app.estado.registrar_de_ventana("navegador", valor!({}));
        app.estado.poner("navegador", valor!({ "visible": true }));
        let n = cambios.try_recv().unwrap();
        assert_eq!(para(&app, &n, Some(&sid), false), None);
        assert!(para(&app, &n, Some(&sid), true).is_some_and(|t| t.contains(r#""ns":"navegador""#)));
        let admin = app.sesiones.usuarios.primer_admin().unwrap();
        app.sesiones.cerrar_usuario(&admin.id, None);
        assert_eq!(para(&app, &c, Some(&sid), false), Some(evento("expired", "{}")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn suelta_la_conexion_que_no_avanza() {
        let dir = std::env::temp_dir().join(format!("manna-tiempo-real-{}", crate::azar_hex(6)));
        let app = App::nuevo(dir.clone(), dir.join("Contenido"), dir.join("web"), "clave".into()).unwrap();
        app.estado.registrar("prueba", valor!({ "n": 0 }));
        // Un celular con la wifi dormida: su conexión sigue abierta, pero no se lleva nada (nadie lee `_pantalla`).
        let (tx, _pantalla) = mpsc::channel(1);
        let (senales_tx, senales) = mpsc::unbounded_channel();
        bloquear(&app.tiempo_real.clientes).push(Cliente { id: "c1".into(), rol: "control".into(), local: false, ventana: false, puede_sonar: true, ip: "10.0.0.2".into(), senales: senales_tx });
        tokio::spawn(atender(app.clone(), "c1".into(), None, false, app.estado.suscribir(), senales, tx));
        for n in 1..5 {
            app.estado.poner("prueba", valor!({ "n": n }));
        }
        let sigue = || bloquear(&app.tiempo_real.clientes).iter().any(|c| c.id == "c1");
        for _ in 0..40 {
            if !sigue() {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        assert!(!sigue(), "la conexión que no avanza sigue contando como conectada");
        // En Windows el almacén puede seguir escribiendo un instante: la carpeta temporal se borra si se puede.
        let _ = std::fs::remove_dir_all(dir);
    }
}
