#![allow(deprecated)] // `ring` sin criptografía poscuántica: es lo que se quiere en las pruebas
//! Pruebas del borde con un `Router` de prueba: puertos, `http` y `https` por el mismo puerto, certificado propio y
//! archivos por trozos. Los 206 y 416 se comparan con lo que da Manna web (`server/core/router.js`, `test/contrato/c1-borde.test.js`).
use axum::{
    extract::{ConnectInfo, Path},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use manna_borde::{archivos, certificado, puertos_candidatos, servir, Opciones};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerifier, ServerCertVerified},
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, SignatureScheme,
};
use std::{
    fs,
    net::{Ipv4Addr, SocketAddr},
    path::{Path as Ruta, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::TlsConnector;

// ---------- Lo común ----------

/// Carpeta de prueba propia, que se borra al soltarla.
struct Temporal(PathBuf);
impl Temporal {
    fn new(nombre: &str) -> Self {
        let d = std::env::temp_dir().join(format!("manna-borde-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// El archivo de prueba: bytes 0..100, con extensión conocida.
fn app(base: PathBuf) -> Router {
    let archivo = base.join("datos.png");
    Router::new()
        .route("/ping", get(|ConnectInfo(a): ConnectInfo<SocketAddr>| async move { a.ip().to_string() }))
        .route(
            "/archivo",
            get(move |m: Method, h: HeaderMap| {
                let archivo = archivo.clone();
                async move { archivos::servir_archivo(&m, &h, &archivo).await.unwrap_or_else(no_encontrado) }
            }),
        )
        .route(
            "/media/{*ruta}",
            get(move |m: Method, h: HeaderMap, Path(ruta): Path<String>| {
                let base = base.clone();
                async move { archivos::servir_carpeta(&m, &h, &base, &ruta).await.unwrap_or_else(no_encontrado) }
            }),
        )
}

fn no_encontrado() -> Response {
    (StatusCode::NOT_FOUND, "no").into_response()
}

#[derive(Debug)]
struct Respuesta {
    estado: u16,
    cabeceras: Vec<(String, String)>,
    cuerpo: Vec<u8>,
}
impl Respuesta {
    fn cab(&self, n: &str) -> Option<&str> {
        self.cabeceras.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }
}

fn analizar(crudo: &[u8]) -> Respuesta {
    let corte = crudo.windows(4).position(|w| w == b"\r\n\r\n").expect("respuesta sin cabeceras");
    let cabeza = String::from_utf8_lossy(&crudo[..corte]).into_owned();
    let mut lineas = cabeza.split("\r\n");
    let estado = lineas.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let cabeceras = lineas.filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_lowercase(), v.to_string())).collect();
    Respuesta { estado, cabeceras, cuerpo: crudo[corte + 4..].to_vec() }
}

fn peticion(metodo: &str, ruta: &str, extra: &[(&str, &str)]) -> String {
    let extra: String = extra.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    format!("{metodo} {ruta} HTTP/1.1\r\nHost: prueba\r\nConnection: close\r\n{extra}\r\n")
}

async fn leer_todo<S: AsyncReadExt + Unpin>(mut s: S) -> Vec<u8> {
    let mut v = Vec::new();
    // Un servidor que no cierra la conexión haría esperar para siempre: el tiempo límite lo vuelve un fallo.
    timeout(Duration::from_secs(5), s.read_to_end(&mut v)).await.expect("tiempo agotado leyendo").ok();
    v
}

async fn por_http(puerto: u16, metodo: &str, ruta: &str, extra: &[(&str, &str)]) -> Respuesta {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, puerto)).await.unwrap();
    s.write_all(peticion(metodo, ruta, extra).as_bytes()).await.unwrap();
    analizar(&leer_todo(s).await)
}

/// Acepta cualquier certificado: el de Manna es propio y ningún sistema lo conoce.
#[derive(Debug)]
struct Cualquiera;
impl ServerCertVerifier for Cualquiera {
    fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

/// Una petición por `https`; devuelve también el certificado que presentó el servidor.
async fn por_https(puerto: u16, ruta: &str) -> (Respuesta, CertificateDer<'static>) {
    let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Cualquiera))
        .with_no_client_auth();
    let tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, puerto)).await.unwrap();
    let mut s = TlsConnector::from(Arc::new(config)).connect(ServerName::try_from("localhost").unwrap(), tcp).await.expect("el saludo https falló");
    let cert = s.get_ref().1.peer_certificates().unwrap()[0].clone().into_owned();
    s.write_all(peticion("GET", ruta, &[]).as_bytes()).await.unwrap();
    (analizar(&leer_todo(s).await), cert)
}

fn opciones(certificado: Option<PathBuf>) -> Opciones {
    Opciones { puerto: Some(0), host: Some(Ipv4Addr::LOCALHOST.into()), certificado }
}

// ---------- http y https ----------

#[tokio::test]
async fn http_y_https_contestan_por_el_mismo_puerto() {
    let t = Temporal::new("mismo");
    let s = servir(app(t.0.clone()), opciones(Some(t.0.join("certificado")))).await.unwrap();
    assert!(s.seguro);
    assert!((s.puerto_alterno, s.puerto_seguro) == (None, None), "solo con el 80 se abren el 8000 y el 443");

    let http = por_http(s.puerto, "GET", "/ping", &[]).await;
    assert_eq!((http.estado, http.cuerpo.as_slice()), (200, b"127.0.0.1".as_slice()), "ConnectInfo llega al Router");
    let (https, _) = por_https(s.puerto, "/ping").await;
    assert_eq!((https.estado, https.cuerpo.as_slice()), (200, b"127.0.0.1".as_slice()));
    s.cerrar();
}

#[tokio::test]
async fn sin_carpeta_de_certificado_solo_http() {
    let t = Temporal::new("solo-http");
    let s = servir(app(t.0.clone()), opciones(None)).await.unwrap();
    assert!(!s.seguro);
    assert_eq!(por_http(s.puerto, "GET", "/ping", &[]).await.estado, 200);
    s.cerrar();
}

#[tokio::test]
async fn usa_el_certificado_de_manna_web_sin_tocarlo() {
    // Hecho con `createCertificate` de server/core/cert.js (RSA, valido hasta 2081).
    let t = Temporal::new("cert-web");
    let dir = t.0.join("certificado");
    fs::create_dir_all(&dir).unwrap();
    let origen = Ruta::new(env!("CARGO_MANIFEST_DIR")).join("tests/certificado_manna_web");
    for f in ["manna.key", "manna.crt"] {
        fs::copy(origen.join(f), dir.join(f)).unwrap();
    }
    let s = servir(app(t.0.clone()), opciones(Some(dir.clone()))).await.unwrap();
    let (r, presentado) = por_https(s.puerto, "/ping").await;
    assert_eq!(r.estado, 200);
    let pem = fs::read(origen.join("manna.crt")).unwrap();
    let esperado = rustls::pki_types::pem::PemObject::pem_slice_iter(&pem).next().unwrap().map(|c: CertificateDer<'static>| c).unwrap();
    assert_eq!(presentado, esperado, "es el mismo certificado que Manna web: los navegadores ya lo aceptaron");
    assert_eq!(fs::read(dir.join("manna.crt")).unwrap(), pem, "no se reescribe");
    s.cerrar();
}

#[test]
fn el_certificado_nuevo_no_se_rehace_al_cambiar_la_ip_y_si_esta_danado_si() {
    let t = Temporal::new("cert-nuevo");
    let nombres = ["localhost".to_string(), "manna.local".to_string()];
    let a = certificado::cargar(&t.0, &nombres, &[Ipv4Addr::new(192, 168, 1, 14)]).unwrap();
    assert!(a.creado);
    let crt = fs::read(t.0.join("manna.crt")).unwrap();
    let b = certificado::cargar(&t.0, &nombres, &[Ipv4Addr::new(10, 0, 0, 7)]).unwrap();
    assert!(!b.creado, "otra IP no invalida lo que cada navegador ya aceptó");
    assert_eq!(fs::read(t.0.join("manna.crt")).unwrap(), crt);
    assert_eq!(a.cadena, b.cadena);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(t.0.join("manna.key")).unwrap().permissions().mode() & 0o777, 0o600, "la clave es solo del dueño");
    }

    fs::write(t.0.join("manna.crt"), "no es un certificado").unwrap();
    assert!(certificado::cargar(&t.0, &nombres, &[]).unwrap().creado, "dañado: se hace uno nuevo");
    // La clave de otro certificado no sirve con este.
    let otro = Temporal::new("cert-otro");
    certificado::cargar(&otro.0, &nombres, &[]).unwrap();
    fs::copy(otro.0.join("manna.key"), t.0.join("manna.key")).unwrap();
    assert!(certificado::cargar(&t.0, &nombres, &[]).unwrap().creado, "la clave no es de ese certificado: se rehace");
}

// ---------- Puertos ----------

#[test]
fn candidatos_como_manna_web() {
    assert_eq!(puertos_candidatos(None), [vec![80], (8000..=8010).collect()].concat());
    assert_eq!(puertos_candidatos(Some(9000)), (9000..=9010).collect::<Vec<u16>>());
    assert_eq!(puertos_candidatos(Some(65535)), [65535], "sin salirse del rango");
}

#[tokio::test]
async fn con_el_puerto_ocupado_abre_el_siguiente() {
    let t = Temporal::new("ocupado");
    // Un puerto libre con margen arriba: Windows a veces da uno de los últimos, y no habría «siguiente» (2026-12-05).
    let ocupa = loop {
        let l = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        if l.local_addr().unwrap().port() < 65_000 {
            break l;
        }
    };
    let p = ocupa.local_addr().unwrap().port();
    let s = servir(app(t.0.clone()), Opciones { puerto: Some(p), host: Some(Ipv4Addr::LOCALHOST.into()), certificado: None }).await.unwrap();
    assert!((p + 1..=p + 10).contains(&s.puerto), "abrió {} y {p} estaba ocupado", s.puerto);
    assert_eq!(por_http(s.puerto, "GET", "/ping", &[]).await.estado, 200);
    s.cerrar();
}

#[tokio::test]
async fn cerrar_suelta_el_puerto_y_corta_las_conexiones() {
    let t = Temporal::new("cerrar");
    let s = servir(app(t.0.clone()), opciones(None)).await.unwrap();
    let puerto = s.puerto;
    // Una conexión que sigue abierta tras responder (sin `Connection: close`).
    let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, puerto)).await.unwrap();
    c.write_all(b"GET /ping HTTP/1.1\r\nHost: prueba\r\n\r\n").await.unwrap();
    let mut buf = [0u8; 512];
    assert!(c.read(&mut buf).await.unwrap() > 0);
    s.cerrar();
    assert_eq!(timeout(Duration::from_secs(5), c.read(&mut buf)).await.expect("la conexión sigue abierta").unwrap_or(0), 0);
    assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, puerto)).await.is_err(), "el puerto quedó libre");
}

// ---------- Archivos por trozos ----------

fn con_archivo(nombre: &str) -> (Temporal, Vec<u8>) {
    let t = Temporal::new(nombre);
    let bytes: Vec<u8> = (0..100).collect();
    fs::write(t.0.join("datos.png"), &bytes).unwrap();
    (t, bytes)
}

#[tokio::test]
async fn trozos_206_y_416_con_las_cabeceras_de_manna_web() {
    let (t, bytes) = con_archivo("trozos");
    let s = servir(app(t.0.clone()), opciones(None)).await.unwrap();
    let p = s.puerto;

    let entero = por_http(p, "GET", "/archivo", &[]).await;
    assert_eq!((entero.estado, entero.cuerpo.as_slice()), (200, bytes.as_slice()));
    assert_eq!(entero.cab("accept-ranges"), Some("bytes"));
    assert_eq!(entero.cab("content-type"), Some("image/png"));
    assert_eq!(entero.cab("cache-control"), Some("no-cache"));
    assert_eq!(entero.cab("x-content-type-options"), Some("nosniff"));
    assert_eq!(entero.cab("content-length"), Some("100"));
    let etag = entero.cab("etag").expect("lleva ETag").to_string();
    assert!(etag.starts_with("\"64-") && etag.ends_with('"'), "tamaño en hexadecimal, guion y fecha: {etag}");

    let parcial = por_http(p, "GET", "/archivo", &[("Range", "bytes=0-9")]).await;
    assert_eq!(parcial.estado, 206);
    assert_eq!(parcial.cab("content-range"), Some("bytes 0-9/100"));
    assert_eq!(parcial.cab("content-length"), Some("10"));
    assert_eq!(parcial.cab("accept-ranges"), Some("bytes"));
    assert_eq!(parcial.cab("content-type"), Some("image/png"));
    assert_eq!(parcial.cuerpo, bytes[..10]);

    for (pedido, rango, trozo) in [("bytes=95-", "bytes 95-99/100", 95..100), ("bytes=-5", "bytes 95-99/100", 95..100), ("bytes=90-5000", "bytes 90-99/100", 90..100), ("bytes=-500", "bytes 0-99/100", 0..100)] {
        let r = por_http(p, "GET", "/archivo", &[("Range", pedido)]).await;
        assert_eq!((r.estado, r.cab("content-range")), (206, Some(rango)), "{pedido}");
        assert_eq!(r.cuerpo, bytes[trozo], "{pedido}");
    }

    for pedido in ["bytes=9999-10000", "bytes=100-", "bytes=50-10", "bytes=-0"] {
        let r = por_http(p, "GET", "/archivo", &[("Range", pedido)]).await;
        assert_eq!((r.estado, r.cab("content-range")), (416, Some("bytes */100")), "{pedido}");
        assert!(r.cuerpo.is_empty());
    }
    // Lo que no es un rango válido se envía entero, como en Manna web.
    for pedido in ["bytes=a-b", "items=0-5", "bytes=0-5,10-20", "bytes=-"] {
        assert_eq!(por_http(p, "GET", "/archivo", &[("Range", pedido)]).await.estado, 200, "{pedido}");
    }

    // Un ETag que no es el de ahora: el archivo cambió, se envía entero.
    let cambiado = por_http(p, "GET", "/archivo", &[("Range", "bytes=0-9"), ("If-Range", "\"otro\"")]).await;
    assert_eq!((cambiado.estado, cambiado.cuerpo.len()), (200, 100));
    let igual = por_http(p, "GET", "/archivo", &[("Range", "bytes=0-9"), ("If-Range", &etag)]).await;
    assert_eq!(igual.estado, 206);

    let sin_cambios = por_http(p, "GET", "/archivo", &[("If-None-Match", &etag)]).await;
    assert_eq!((sin_cambios.estado, sin_cambios.cab("etag")), (304, Some(etag.as_str())));
    assert!(sin_cambios.cuerpo.is_empty());

    let cabeza = por_http(p, "HEAD", "/archivo", &[("Range", "bytes=0-9")]).await;
    assert_eq!((cabeza.estado, cabeza.cab("content-length"), cabeza.cuerpo.len()), (206, Some("10"), 0));
    s.cerrar();
}

#[tokio::test]
async fn archivo_vacio_o_ausente() {
    let (t, _) = con_archivo("vacio");
    fs::write(t.0.join("vacio.txt"), "").unwrap();
    let s = servir(app(t.0.clone()), opciones(None)).await.unwrap();
    let r = por_http(s.puerto, "GET", "/media/vacio.txt", &[]).await;
    assert_eq!((r.estado, r.cab("content-length"), r.cab("content-type")), (200, Some("0"), Some("text/plain; charset=utf-8")));
    assert_eq!(por_http(s.puerto, "GET", "/media/vacio.txt", &[("Range", "bytes=0-0")]).await.estado, 416);
    assert_eq!(por_http(s.puerto, "GET", "/media/no-existe.png", &[]).await.estado, 404);
    assert_eq!(por_http(s.puerto, "GET", "/media/", &[]).await.estado, 404, "la carpeta misma no se sirve");
    s.cerrar();
}

#[cfg(unix)]
#[tokio::test]
async fn un_enlace_que_sale_de_la_carpeta_no_se_sigue() {
    use std::os::unix::fs::symlink;
    let t = Temporal::new("enlace");
    let base = t.0.join("contenido");
    let fuera = t.0.join("fuera");
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::create_dir_all(&fuera).unwrap();
    fs::write(base.join("dentro.txt"), "dentro").unwrap();
    fs::write(base.join("sub/otro.txt"), "otro").unwrap();
    fs::write(fuera.join("secreto.txt"), "secreto").unwrap();
    symlink(fuera.join("secreto.txt"), base.join("enlace.txt")).unwrap();
    symlink(&fuera, base.join("carpeta")).unwrap();
    symlink(base.join("sub/otro.txt"), base.join("interno.txt")).unwrap();
    let s = servir(app(base.clone()), opciones(None)).await.unwrap();

    let leer = |ruta: &'static str| {
        let p = s.puerto;
        async move { por_http(p, "GET", ruta, &[]).await }
    };
    assert_eq!(leer("/media/dentro.txt").await.cuerpo, b"dentro");
    assert_eq!(leer("/media/interno.txt").await.cuerpo, b"otro", "un enlace que se queda dentro sí se sigue");
    for fuera in ["/media/enlace.txt", "/media/carpeta/secreto.txt", "/media/..%2Ffuera%2Fsecreto.txt", "/media/sub/..%2F..%2Ffuera%2Fsecreto.txt"] {
        let r = leer(fuera).await;
        assert!((r.estado, r.cuerpo.as_slice()) == (404, b"no".as_slice()), "{fuera} salió de la carpeta: {r:?}");
    }
    s.cerrar();
}
