//! El borde de Manna rust (fase E3, parte 2): puertos, `http` y `https` por el mismo puerto con el certificado propio,
//! archivos por trozos y el nombre `manna.local`. El QR no está aquí: lo dibuja la interfaz (`web/modules/system/devices.js`,
//! con `web/vendor/qrcode.mjs`) a partir de `system.addresses`; el servidor solo da las direcciones (`red`).
//! La firma de `servir` no cambia sin avisar al encargo A, que la usa.
pub mod archivos;
pub mod certificado;
pub mod mdns;
pub mod red;

use axum::{extract::ConnectInfo, Extension, Router};
use hyper_util::{rt::{TokioExecutor, TokioIo}, server::conn::auto, service::TowerToHyperService};
use rustls::ServerConfig;
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
use tokio_rustls::TlsAcceptor;

/// Con el 80, también atiende en este (un navegador de televisor no abre una dirección sin puerto: se escribe a mano)…
const PUERTO_ALTERNO: u16 = 8000;
/// …y en este, al que va el navegador cuando convierte la dirección en `https` por su cuenta.
const PUERTO_SEGURO: u16 = 443;
/// Quien abre la conexión y no dice nada no se queda ocupando sitio.
const PRIMER_BYTE: Duration = Duration::from_secs(30);
/// El primer byte de un saludo TLS; una petición `http` empieza con una letra («GET …»).
const SALUDO_TLS: u8 = 0x16;

/// Cómo abrir los puertos. Lo que falte se decide como en Manna web (`server/core/app.js`, `portCandidates`).
#[derive(Debug, Default, Clone)]
pub struct Opciones {
    /// `PORT`; sin él, el 80 y, si no se puede, del 8000 en adelante. `Some(0)`: el que el sistema dé (para pruebas).
    pub puerto: Option<u16>,
    /// `MANNA_HOST`; sin él, todas las direcciones.
    pub host: Option<IpAddr>,
    /// La carpeta del certificado (`<datos>/certificado`); sin ella, solo `http`.
    pub certificado: Option<PathBuf>,
}

/// Lo abierto. Cada petición llega al `Router` con `ConnectInfo<SocketAddr>` (quién llama: el equipo o la red).
pub struct Servidor {
    pub puerto: u16,
    /// El 8000, si se abrió con el 80 (`altPort` de Manna web).
    pub puerto_alterno: Option<u16>,
    /// El 443, si se abrió con el 80 y hay certificado (`securePort`).
    pub puerto_seguro: Option<u16>,
    /// ¿Atiende también por `https`? (todos sus puertos sirven para las dos formas; `secure`)
    pub seguro: bool,
    tareas: Vec<JoinHandle<()>>,
}

impl Servidor {
    /// Cierra los puertos y corta las conexiones abiertas.
    pub fn cerrar(self) {
        for t in &self.tareas {
            t.abort(); // al caer la tarea de un puerto, caen las conexiones que tenía
        }
    }
}

/// Nombre con el que Manna se anuncia en la red («manna» → `manna.local`), de `MANNA_NAME` (`networkName`).
pub fn nombre_red() -> String {
    let n: String = std::env::var("MANNA_NAME").unwrap_or_default().to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if n.is_empty() { "manna".into() } else { n }
}

/// Puertos a intentar, en orden (`portCandidates`). Sin puerto fijado se prefiere el 80, que permite entrar sin escribir «:8000».
pub fn puertos_candidatos(fijo: Option<u16>) -> Vec<u16> {
    match fijo {
        Some(0) => vec![0],
        Some(p) => (0..=10).filter_map(|i| p.checked_add(i)).collect(),
        None => std::iter::once(80).chain(8000..=8010).collect(),
    }
}

/// Abre el primero que se pueda: si otro programa usa el puerto, o el sistema no deja usarlo (el 80 sin permiso), el siguiente.
async fn abrir(host: IpAddr, candidatos: &[u16]) -> io::Result<TcpListener> {
    let mut ultimo = None;
    for p in candidatos {
        match TcpListener::bind((host, *p)).await {
            Ok(l) => return Ok(l),
            Err(e) if matches!(e.kind(), io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied) => ultimo = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(ultimo.unwrap_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no hay puertos que probar")))
}

/// El certificado se crea la primera vez y se guarda con los datos. Si no se puede, Manna sigue solo con `http`:
/// nada de esto debe impedir el arranque.
fn preparar_tls(dir: &std::path::Path) -> Option<TlsAcceptor> {
    if std::env::var_os("MANNA_SIN_HTTPS").is_some() {
        return None;
    }
    let nombres = ["localhost".to_string(), format!("{}.local", nombre_red())];
    let ips: Vec<Ipv4Addr> = red::interfaces_crudas(true).into_iter().map(|i| i.1).collect();
    let preparado = certificado::cargar(dir, &nombres, &ips).and_then(|c| {
        // Sin la criptografía poscuántica que aún no trae `ring`: los televisores y navegadores viejos tampoco la piden.
        #[allow(deprecated)]
        let proveedor = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = ServerConfig::builder_with_provider(proveedor)
            .with_safe_default_protocol_versions()
            .and_then(|b| b.with_no_client_auth().with_single_cert(c.cadena, c.clave))
            .map_err(io::Error::other)?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(TlsAcceptor::from(Arc::new(config)))
    });
    preparado.map_err(|e| eprintln!("No se pudo preparar la conexión segura (https): {e}")).ok()
}

/// Atiende `app` en el puerto elegido, y en el alterno y el seguro si es el 80.
pub async fn servir(app: Router, opciones: Opciones) -> io::Result<Servidor> {
    let host = opciones.host.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let tls = opciones.certificado.as_deref().and_then(preparar_tls);
    let escucha = abrir(host, &puertos_candidatos(opciones.puerto)).await?;
    let puerto = escucha.local_addr()?.port();
    let mut servidor = Servidor { puerto, puerto_alterno: None, puerto_seguro: None, seguro: tls.is_some(), tareas: vec![tokio::spawn(aceptar(escucha, app.clone(), tls.clone()))] };
    if puerto == 80 {
        // Si otro programa usa estos puertos, Manna sigue con el principal.
        if let Ok(l) = TcpListener::bind((host, PUERTO_ALTERNO)).await {
            servidor.puerto_alterno = Some(PUERTO_ALTERNO);
            servidor.tareas.push(tokio::spawn(aceptar(l, app.clone(), tls.clone())));
        }
        if tls.is_some() {
            if let Ok(l) = TcpListener::bind((host, PUERTO_SEGURO)).await {
                servidor.puerto_seguro = Some(PUERTO_SEGURO);
                servidor.tareas.push(tokio::spawn(aceptar(l, app, tls)));
            }
        }
    }
    Ok(servidor)
}

async fn aceptar(escucha: TcpListener, app: Router, tls: Option<TlsAcceptor>) {
    // Las conexiones viven en este conjunto: al caer la tarea, caen con ella.
    let mut conexiones = JoinSet::new();
    loop {
        tokio::select! {
            llegada = escucha.accept() => match llegada {
                Ok((tcp, quien)) => { conexiones.spawn(atender(tcp, quien, app.clone(), tls.clone())); }
                // Sin descriptores libres u otro fallo pasajero: se espera y se sigue, no se cierra Manna.
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            },
            Some(_) = conexiones.join_next(), if !conexiones.is_empty() => {}
        }
    }
}

/// Mira el primer byte sin consumirlo y entrega la conexión a `https` o a `http`. Así cualquier dirección de Manna
/// funciona de las dos formas, que es lo que necesitan los navegadores que convierten todo en `https` (televisores).
async fn atender(tcp: TcpStream, quien: SocketAddr, app: Router, tls: Option<TlsAcceptor>) {
    let Some(tls) = tls else { return conectar(tcp, quien, app).await };
    let mut primero = [0u8; 1];
    if !matches!(timeout(PRIMER_BYTE, tcp.peek(&mut primero)).await, Ok(Ok(1))) {
        return;
    }
    if primero[0] != SALUDO_TLS {
        return conectar(tcp, quien, app).await;
    }
    if let Ok(Ok(seguro)) = timeout(PRIMER_BYTE, tls.accept(tcp)).await {
        conectar(seguro, quien, app).await;
    }
}

async fn conectar<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(flujo: S, quien: SocketAddr, app: Router) {
    let servicio = TowerToHyperService::new(app.layer(Extension(ConnectInfo(quien))));
    // Una conexión que falla (el navegador la cortó) no es un error de Manna.
    let _ = auto::Builder::new(TokioExecutor::new()).http1_only().serve_connection_with_upgrades(TokioIo::new(flujo), servicio).await;
}
