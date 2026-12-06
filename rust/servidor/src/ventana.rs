//! Lo que necesita la ventana de Manna rust (`rust/app`, sección 4 del plan): el servidor dentro del mismo proceso,
//! sin bloquear, y la dirección de un solo uso que le da a la ventana principal la clave del arranque.
//! Es el mismo arranque de `arrancar()`, partido para que quien tiene las ventanas sepa el puerto y pueda apagarlo.
use crate::{azar_hex, bloquear, esperar_fin, iguales, relanzar, rutas, vaciar_temporal, App, Fin, VERSION};
use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use crate::http::{Ctx, HttpError};
use std::{
    fs,
    io::{self, Read, Write},
    net::TcpStream,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

/// Un servidor abierto: dónde está y la dirección con la que la ventana principal entra a `/ventana`.
pub struct Arranque {
    pub puerto: u16,
    /// Una sola vez: deja la cookie `manna-arranque` y lleva a `/ventana`.
    pub entrada: String,
    app: App,
}

impl Arranque {
    /// El núcleo, para que la app publique las pantallas en `projection.display` y reaccione a su `on`.
    pub fn app(&self) -> App {
        self.app.clone()
    }

    /// Pide apagar; el hilo del servidor guarda lo pendiente, cierra y llama a `al_terminar`.
    pub fn apagar(&self) {
        self.app.fin.send_if_modified(|f| f.is_none() && f.replace(Fin::Apagar).is_none());
    }
}

/// Abre el servidor en su propio hilo y espera a que conteste. Al cerrar (por una orden de apagar o reiniciar de la
/// interfaz, por `apagar()` o por una señal del sistema), `soltar` corre antes de abrir la copia nueva de un reinicio, para
/// que quien tiene las ventanas suelte su motor (E7, parte 4), y `al_terminar`, cuando ya cerró todo.
pub fn arrancar(soltar: impl FnOnce() + Send + 'static, al_terminar: impl FnOnce(Fin) + Send + 'static) -> io::Result<Arranque> {
    let (aviso, listo) = mpsc::channel();
    std::thread::Builder::new().name("manna-servidor".into()).spawn(move || {
        match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
            Ok(rt) => rt.block_on(servir(aviso, soltar, al_terminar)),
            Err(e) => drop(aviso.send(Err(e))),
        }
    })?;
    let arranque = listo.recv().map_err(|_| io::Error::other("el servidor se detuvo al arrancar"))??;
    esperar_respuesta(arranque.puerto)?;
    Ok(arranque)
}

async fn servir(aviso: mpsc::Sender<io::Result<Arranque>>, soltar: impl FnOnce(), al_terminar: impl FnOnce(Fin)) {
    let (app, servidor, red, entrada) = match preparar().await {
        Ok(listo) => listo,
        Err(e) => return drop(aviso.send(Err(e))),
    };
    println!("Manna rust {VERSION}. En este equipo: http://127.0.0.1:{}", servidor.puerto);
    let _ = aviso.send(Ok(Arranque { puerto: servidor.puerto, entrada: format!("http://127.0.0.1:{}/arranque/{entrada}", servidor.puerto), app: app.clone() }));
    let fin = esperar_fin(&app).await;
    red.detener().await;
    app.tareas.cerrar();
    app.vaciar();
    servidor.cerrar();
    vaciar_temporal(&app.datos);
    soltar();
    if fin == Fin::Reiniciar {
        relanzar(&app);
    }
    al_terminar(fin);
}

// shortcut: repite el arranque de `arrancar()` (lib.rs) sin la espera ni el navegador; unirlos cuando lib.rs esté libre.
async fn preparar() -> io::Result<(App, manna_borde::Servidor, crate::red::RedActiva, String)> {
    let carpetas = manna_datos::Carpetas::encontrar()?;
    // shortcut: la segunda copia de la app solo avisa; con el plugin de una sola instancia de Tauri (E10) traerá al frente la abierta.
    if let crate::candado::Copia::Otra(_) = crate::candado::tomar(&carpetas.datos, std::env::var_os("MANNA_REINICIO").is_some())? {
        return Err(io::Error::other("Manna ya está abierto con estos datos."));
    }
    // Antes de abrir el puerto, como en `arrancar()`.
    vaciar_temporal(&carpetas.datos);
    fs::create_dir_all(carpetas.datos.join("tmp"))?;
    let web = std::env::var_os("MANNA_WEB").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from("web"), PathBuf::from);
    let clave = std::env::var("MANNA_CLAVE_ARRANQUE").ok().filter(|c| !c.is_empty()).unwrap_or_else(|| azar_hex(16));
    let app = App::nuevo(carpetas.datos, carpetas.contenido, web, clave)?;
    let puerto = crate::red::puerto_fijo(&app);
    let entrada = azar_hex(16);
    let router = rutas(&app).merge(ruta_de_entrada(&app, &entrada));
    crate::red::comprobar_al_arrancar(&app, puerto).await;
    let host = std::env::var("MANNA_HOST").ok().and_then(|h| h.parse().ok());
    let opciones = manna_borde::Opciones {
        puerto,
        host,
        certificado: std::env::var_os("MANNA_SIN_HTTPS").filter(|v| !v.is_empty()).is_none().then(|| app.datos.join("certificado")),
    };
    let servidor = manna_borde::servir(router, opciones).await?;
    crate::candado::anotar_puerto(&app.datos, servidor.puerto)?;
    let red = crate::red::iniciar(&app, &servidor, host);
    Ok((app, servidor, red, entrada))
}

/// `GET /arranque/<token>`: vale una vez y solo desde este equipo. La clave va en una cookie `HttpOnly`: la interfaz
/// no la ve y viaja sola en cada petición, también en las de lectura (una miniatura). Lleva a `/ventana`, la ventana
/// principal nueva (odd/tasks/ui-ventana.md); la de antes sigue en `/control` («Interfaz anterior», en sus Ajustes).
fn ruta_de_entrada(app: &App, entrada: &str) -> Router {
    let libre = Arc::new(Mutex::new(Some(entrada.to_string())));
    Router::new()
        .route("/arranque/{token}", get(move |State(app): State<App>, ctx: Ctx, Path(token): Path<String>| async move {
            let vale = ctx.local && {
                let mut libre = bloquear(&libre);
                libre.as_deref().is_some_and(|e| iguales(e.as_bytes(), token.as_bytes())) && libre.take().is_some()
            };
            if !vale {
                return HttpError::new(403, "Esta dirección ya no sirve.").into_response();
            }
            let cookie = format!("manna-arranque={}; Path=/; HttpOnly; SameSite=Strict", app.clave_arranque);
            Response::builder().status(StatusCode::SEE_OTHER).header(header::LOCATION, "/ventana").header(header::SET_COOKIE, cookie)
                .header(header::CACHE_CONTROL, "no-store").body(axum::body::Body::empty()).unwrap_or_default()
        }))
        .with_state(app.clone())
}

/// Un `GET /api/ping` de verdad: que el puerto esté abierto no basta para que la ventana cargue la página.
fn esperar_respuesta(puerto: u16) -> io::Result<()> {
    let limite = Instant::now() + Duration::from_secs(15);
    loop {
        let mut respuesta = String::new();
        let contesto = TcpStream::connect_timeout(&([127, 0, 0, 1], puerto).into(), Duration::from_millis(500)).and_then(|mut c| {
            c.set_read_timeout(Some(Duration::from_secs(2)))?;
            c.write_all(b"GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")?;
            c.read_to_string(&mut respuesta)
        });
        if contesto.is_ok() && respuesta.starts_with("HTTP/1.1 200") {
            return Ok(());
        }
        if Instant::now() > limite {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "Manna no contestó a tiempo"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
