//! El nombre en la red con anunciadores de verdad, como `test/nombre.test.js`, pero solo por la dirección de este mismo
//! equipo (127.0.0.1), para no mandar nada a la red. Cada uno anuncia una dirección inventada distinta: así se ven como
//! equipos distintos. Donde el sistema no entrega el multicast por ahí, esas pruebas se saltan diciéndolo.
use manna_borde::{
    mdns::{armar_consulta, armar_respuesta, codificar_nombre, leer_mensaje, leer_nombre, Anuncio, Red, Registro, Respondedor},
    red::{ordenar_interfaces, origen},
};
use std::{
    net::Ipv4Addr,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    time::Duration,
};

fn en(direccion: [u8; 4]) -> Vec<Red> {
    vec![Red { via: Ipv4Addr::LOCALHOST, direccion: direccion.into(), mascara: Some(Ipv4Addr::new(255, 0, 0, 0)) }]
}

/// Un nombre por prueba y por ejecución: las pruebas corren a la vez y comparten el puerto 5353.
fn base(prueba: &str) -> String {
    format!("manna-prueba-{prueba}-{}", std::process::id() % 1000)
}

/// ¿Entrega el sistema por 127.0.0.1 lo que se manda al grupo de mDNS?
async fn hay_multicast(base: &str) -> Option<Respondedor> {
    let r = Respondedor::new(base);
    if r.iniciar(&en([10, 99, 0, 1]), None).await.is_some() && r.sano().await {
        return Some(r);
    }
    eprintln!("SE SALTA: este sistema no entrega por 127.0.0.1 lo que se manda a mDNS");
    None
}

// ---------- Paquetes ----------

#[test]
fn los_paquetes_van_y_vienen() {
    let (nombre, ip) = ("manna.local", Ipv4Addr::new(192, 168, 1, 14));
    let m = leer_mensaje(&armar_consulta(nombre)).unwrap();
    assert!(!m.es_respuesta);
    assert_eq!(m.preguntas, [(nombre.to_string(), 255)]);

    let m = leer_mensaje(&armar_respuesta("Manna.LOCAL", ip, 60, None)).unwrap();
    assert!(m.es_respuesta);
    assert_eq!(m.respuestas[0], Registro { nombre: nombre.into(), tipo: 1, direccion: Some(ip) });
    assert_eq!(m.respuestas[1].tipo, 47, "NSEC: solo IPv4");

    // Al que no habla mDNS se le repite su pregunta y su identificador.
    let m = leer_mensaje(&armar_respuesta(nombre, ip, 60, Some((0xbeef, 1)))).unwrap();
    assert_eq!((m.id, m.preguntas.len(), m.respuestas[0].direccion), (0xbeef, 1, Some(ip)));

    // Con punteros de compresión.
    let mut p = codificar_nombre("a.local");
    p.extend([0xc0, 0x02]); // «local»
    assert_eq!(leer_nombre(&p, 0).unwrap(), ("a.local".to_string(), 9));
    assert_eq!(leer_nombre(&p, 9).unwrap().0, "local");
}

#[test]
fn lo_que_llega_mal_formado_no_hace_caer_nada() {
    // Un puntero que se apunta a sí mismo, y lo cortado o al azar, dan `None` y no un pánico.
    assert_eq!(leer_nombre(&[0xc0, 0x00], 0), None);
    let valido = armar_respuesta("manna.local", Ipv4Addr::LOCALHOST, 60, Some((1, 1)));
    for n in 0..valido.len() {
        let _ = leer_mensaje(&valido[..n]);
    }
    let mut semilla = 12345u32;
    for _ in 0..2000 {
        let paquete: Vec<u8> = (0..(semilla % 120) as usize + 12)
            .map(|_| {
                semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (semilla >> 24) as u8
            })
            .collect();
        let _ = leer_mensaje(&paquete);
    }
}

// ---------- Direcciones de la red ----------

#[test]
fn direcciones_ordenadas_sin_las_que_el_equipo_se_pone_solo() {
    let i = |n: &str, d: [u8; 4]| (n.to_string(), Ipv4Addr::from(d), Ipv4Addr::new(255, 255, 255, 0));
    let crudas = [i("utun3", [100, 90, 1, 1]), i("en0", [192, 168, 1, 14]), i("en5", [169, 254, 7, 7]), i("en1", [10, 0, 0, 5])];
    let o = ordenar_interfaces(&crudas, Some(Ipv4Addr::new(192, 168, 1, 14)));
    let d: Vec<_> = o.iter().map(|x| x.direccion.to_string()).collect();
    assert_eq!(d, ["192.168.1.14", "10.0.0.5", "100.90.1.1"], "la de salida primero; la VPN, al final; sin 169.254…");
    assert!(o[2].es_virtual);
    // Si no hay otra, la 169.254… es lo que hay (dos equipos unidos por un cable).
    assert_eq!(ordenar_interfaces(&[i("en5", [169, 254, 7, 7])], None).len(), 1);
    assert_eq!((origen("manna.local", 80), origen("192.168.1.14", 8000)), ("http://manna.local".into(), "http://192.168.1.14:8000".into()));
}

// ---------- Anunciador ----------

// El 2026-11-14 un portátil con Manna se quedó con «manna.local» en la red de Nueva Vida; el equipo oficial, al
// reiniciarse, quedó como «manna-2.local» y el portátil, que buscaba al oficial solo por «manna.local», no lo veía.
#[tokio::test]
async fn sufijo_y_recuperar_el_nombre_base() {
    let b = base("sufijo");
    let Some(portatil) = hay_multicast(&b).await else { return };
    assert_eq!(portatil.nombre().as_deref(), Some(format!("{b}.local").as_str()));

    let oficial = Respondedor::new(&b);
    assert_eq!(oficial.iniciar(&en([10, 99, 0, 2]), None).await, Some(format!("{b}-2.local")), "el oficial encuentra el nombre ocupado y queda con -2");
    let buscador = Respondedor::new(&b);
    let hallados = buscador.sondear(&en([10, 99, 0, 3])).await;
    assert_eq!(hallados, [Ipv4Addr::new(10, 99, 0, 1), Ipv4Addr::new(10, 99, 0, 2)], "se ven los dos: el del nombre y el que quedó con -2");

    assert!(!oficial.libre(&format!("{b}.local")).await, "mientras el portátil lo tiene, no está libre");
    portatil.detener().await;
    assert!(oficial.libre(&format!("{b}.local")).await, "el portátil se apartó: está libre");
    let anterior = oficial.nombre();
    assert_eq!(oficial.iniciar(&en([10, 99, 0, 2]), anterior.as_deref()).await, Some(format!("{b}.local")), "lo recupera");
    assert!(oficial.sano().await);
    // Los dispositivos que entraron por «-2» siguen llegando: el oficial contesta también por ese nombre.
    let por_el_viejo = Respondedor::new(&format!("{b}-2")).sondear(&en([10, 99, 0, 4])).await;
    assert_eq!(por_el_viejo, [Ipv4Addr::new(10, 99, 0, 2)]);
    oficial.detener().await;
}

#[tokio::test]
async fn el_anuncio_se_rehace_solo_si_cambia_la_ip() {
    let b = base("ip");
    let Some(prueba) = hay_multicast(&format!("{b}-sonda")).await else { return };
    prueba.detener().await;

    let cual = Arc::new(AtomicU8::new(1));
    let c = cual.clone();
    let anuncio = Anuncio::iniciar_con(&b, Duration::from_millis(200), move || en([10, 99, 1, c.load(Ordering::Relaxed)]));
    let sondeo = Respondedor::new(&b);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(anuncio.nombre().as_deref(), Some(format!("{b}.local").as_str()));
    assert_eq!(sondeo.sondear(&en([10, 99, 1, 200])).await, [Ipv4Addr::new(10, 99, 1, 1)]);

    cual.store(2, Ordering::Relaxed); // el router se reinició y la IP cambió
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(anuncio.nombre().as_deref(), Some(format!("{b}.local").as_str()), "sigue con su nombre");
    assert_eq!(sondeo.sondear(&en([10, 99, 1, 200])).await, [Ipv4Addr::new(10, 99, 1, 2)], "ahora anuncia la nueva");
    anuncio.detener().await;
}
