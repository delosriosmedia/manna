//! La clave del arranque por la dirección de un solo uso (sección 4 del plan), con el servidor abierto de verdad.
use manna_servidor::ventana::arrancar;
use std::{
    io::{Read, Write},
    net::TcpStream,
    sync::mpsc,
    time::Duration,
};

/// Una petición `http` cruda: (estado, cabeceras, cuerpo).
fn pedir(puerto: u16, metodo: &str, ruta: &str, cabeceras: &str, cuerpo: &str) -> (u16, String, String) {
    let mut c = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
    let peticion = format!("{metodo} {ruta} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{cabeceras}\r\n{cuerpo}", cuerpo.len());
    c.write_all(peticion.as_bytes()).unwrap();
    let mut r = String::new();
    c.read_to_string(&mut r).unwrap();
    let (cab, cuerpo) = r.split_once("\r\n\r\n").unwrap();
    (cab[9..12].parse().unwrap(), cab.to_lowercase(), cuerpo.into())
}

#[test]
fn la_clave_solo_llega_por_la_direccion_de_un_solo_uso() {
    let datos = std::env::temp_dir().join(format!("manna-ventana-{}", manna_servidor::azar_hex(6)));
    let puerto = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    // Un proceso de prueba por archivo: tocar el entorno aquí no afecta a otras pruebas.
    std::env::set_var("MANNA_DATA", &datos);
    std::env::set_var("MANNA_SIN_HTTPS", "1");
    std::env::set_var("MANNA_NAME", "manna-prueba");
    std::env::set_var("MANNA_WEB", concat!(env!("CARGO_MANIFEST_DIR"), "/../../web"));
    std::env::set_var("PORT", puerto.to_string());
    let (fin, terminado) = mpsc::channel();
    let arranque = arrancar(|| {}, move |f| fin.send(f).unwrap()).unwrap();
    assert_eq!(arranque.puerto, puerto);
    let ruta = arranque.entrada.split_once(&format!(":{puerto}")).unwrap().1.to_string();

    // Sin la cookie, ni siquiera el equipo apaga; y no se obtiene de otra forma que por la dirección.
    let (estado, cab, _) = pedir(puerto, "POST", "/api/session", "", r#"{"role":"control"}"#);
    assert_eq!(estado, 200);
    let sid = cab.lines().find_map(|l| l.strip_prefix("set-cookie: ")).unwrap().split(';').next().unwrap().to_string();
    let apagar = |cookies: &str| pedir(puerto, "POST", "/api/action", &format!("Cookie: {cookies}\r\n"), r#"{"type":"system.shutdown"}"#);
    assert_eq!(apagar(&sid).0, 403);

    let (estado, cab, _) = pedir(puerto, "GET", &ruta, "", "");
    assert_eq!(estado, 303);
    assert!(cab.contains("location: /ventana"));
    // La ventana principal nueva se sirve, y la de antes sigue en /control.
    let (estado, _, cuerpo) = pedir(puerto, "GET", "/ventana", "", "");
    assert!(estado == 200 && cuerpo.contains("/ventana/ventana.js"));
    assert_eq!(pedir(puerto, "GET", "/control", "", "").0, 200);
    let cookie = cab.lines().find_map(|l| l.strip_prefix("set-cookie: ")).unwrap();
    assert!(cookie.starts_with("manna-arranque=") && cookie.contains("httponly") && cookie.contains("samesite=strict"));
    // Una segunda vez ya no sirve.
    assert_eq!(pedir(puerto, "GET", &ruta, "", "").0, 403);
    assert_eq!(pedir(puerto, "GET", "/arranque/otra", "", "").0, 403);

    // Con la cookie sí apaga, y el servidor termina y avisa.
    let clave = cookie.split(';').next().unwrap();
    assert_eq!(apagar(&format!("{sid}; {clave}")).0, 200);
    assert_eq!(terminado.recv_timeout(Duration::from_secs(10)).unwrap(), manna_servidor::Fin::Apagar);
    let _ = std::fs::remove_dir_all(datos);
}
