//! Red local, anuncio `manna.local` y «un solo Manna a la vez» (`server/modules/system/index.js`).
use crate::{bloquear, verdadero, App, Fin};
use manna_borde::{
    mdns::{Anuncio, Red, Respondedor},
    nombre_red, puertos_candidatos,
    red::{interfaces_lan, origen, Interfaz},
    Servidor,
};
use serde_json::{json as valor, Value};
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::watch,
    task::{JoinHandle, JoinSet},
};

// Sin avisos del sistema: no hay una forma portable sin dependencias nuevas, y mirar cada segundo rehace el QR en un segundo.
const REFRESCO: Duration = Duration::from_secs(1);
const RIVAL_POR_DEFECTO_MS: u64 = 15_000;
const TIMEOUT_PING: Duration = Duration::from_millis(700);
const TOPE_PING: u64 = 64 * 1024;

#[derive(Clone, Copy)]
struct InfoServidor {
    puerto: u16,
    puerto_alterno: Option<u16>,
    puerto_seguro: Option<u16>,
    seguro: bool,
}

/// El anuncio mDNS y las tareas de red en marcha; al cerrar se abortan y se despide el nombre.
pub struct RedActiva {
    anuncio: Arc<Mutex<Option<Anuncio>>>,
    tareas: Vec<JoinHandle<()>>,
}

impl RedActiva {
    pub async fn detener(self) {
        for tarea in self.tareas {
            tarea.abort();
        }
        let anuncio = bloquear(&self.anuncio).take();
        if let Some(anuncio) = anuncio {
            anuncio.detener().await;
        }
    }
}

/// Evita que el reloj de 15 s y «Volver a comprobar» se pisen los sondeos.
#[derive(Default)]
pub struct Revisor {
    en_curso: Mutex<Option<watch::Receiver<Option<Value>>>>,
}

/// Puerto pedido por `PORT` o por `ajustes.json` (sin 0).
pub fn puerto_fijo(app: &App) -> Option<u16> {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|&p| p != 0)
        .or_else(|| app.ajustes.con(|v| v["port"].as_u64()).and_then(|p| u16::try_from(p).ok()).filter(|&p| p != 0))
}

/// Comprueba antes de abrir el puerto si ya funciona otro Manna con el mismo nombre.
pub async fn comprobar_al_arrancar(app: &App, fijo: Option<u16>) {
    let hallado = rival(app, fijo).await;
    app.poner_bloqueado(hallado.clone());
    if let Some(donde) = hallado.as_ref().and_then(|v| v["where"].as_str()) {
        println!("Ya hay otro Manna funcionando ({donde}): este espera a que se apague.");
    }
}

/// Publica las direcciones en `system`, enciende el anuncio mDNS si no está bloqueado y vigila cada segundo (y 15 s si bloqueado).
pub fn iniciar(app: &App, servidor: &Servidor, host: Option<IpAddr>) -> RedActiva {
    let info = InfoServidor {
        puerto: servidor.puerto,
        puerto_alterno: servidor.puerto_alterno,
        puerto_seguro: servidor.puerto_seguro,
        seguro: servidor.seguro,
    };
    let host_v4 = match host {
        Some(IpAddr::V4(ip)) => Some(ip),
        _ => None,
    };
    // Con otro Manna en la red, este no se anuncia: los dispositivos irían a dos sitios.
    let anuncio = Arc::new(Mutex::new((!app.esta_bloqueado()).then(|| Anuncio::iniciar(&nombre_red(), host_v4))));
    let iniciales = interfaces_lan();
    let mut reales_antes = direcciones_reales(&iniciales);
    refrescar(app, info, &anuncio, &iniciales);
    let (cortafuegos, tarea_cortafuegos) = crate::cortafuegos::iniciar(app);

    let mut tareas = Vec::new();
    tareas.extend(tarea_cortafuegos);
    let (app_red, anuncio_red) = (app.clone(), anuncio.clone());
    tareas.push(tokio::spawn(async move {
        let mut reloj = tokio::time::interval(REFRESCO);
        reloj.tick().await;
        let mut vueltas: u32 = 0;
        loop {
            reloj.tick().await;
            vueltas = vueltas.wrapping_add(1);
            // La red puede pasar a Pública sin cambiar de dirección: el cortafuegos se revisa también cada minuto.
            if vueltas.is_multiple_of(60) {
                cortafuegos.revisar();
            }
            let interfaces = interfaces_lan();
            let reales = direcciones_reales(&interfaces);
            if reales != reales_antes {
                reales_antes = reales;
                cortafuegos.revisar();
                if !app_red.esta_bloqueado() {
                    let anterior = bloquear(&anuncio_red).take();
                    if let Some(anterior) = anterior {
                        anterior.detener().await;
                    }
                    *bloquear(&anuncio_red) = Some(Anuncio::iniciar(&nombre_red(), host_v4));
                }
            }
            refrescar(&app_red, info, &anuncio_red, &interfaces);
        }
    }));

    if app.esta_bloqueado() {
        let cada_ms = std::env::var("MANNA_RIVAL_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&ms| ms > 0)
            .unwrap_or(RIVAL_POR_DEFECTO_MS);
        let app_rev = app.clone();
        tareas.push(tokio::spawn(async move {
            let mut reloj = tokio::time::interval(Duration::from_millis(cada_ms));
            reloj.tick().await;
            loop {
                reloj.tick().await;
                let _ = revisar(&app_rev).await;
            }
        }));
    }

    RedActiva { anuncio, tareas }
}

fn direcciones_reales(interfaces: &[Interfaz]) -> Vec<Ipv4Addr> {
    let mut reales: Vec<Ipv4Addr> = interfaces.iter().filter(|i| !i.es_virtual).map(|i| i.direccion).collect();
    reales.sort_unstable();
    reales
}

/// Arma `system.networks` a partir de las tarjetas de red y el puerto del servidor.
pub(crate) fn armar_redes(interfaces: &[Interfaz], puerto: u16) -> Vec<Value> {
    interfaces
        .iter()
        .map(|i| {
            valor!({
                "name": i.nombre,
                "url": origen(&i.direccion.to_string(), puerto),
                "virtual": i.es_virtual,
            })
        })
        .collect()
}

fn refrescar(app: &App, info: InfoServidor, anuncio: &Mutex<Option<Anuncio>>, interfaces: &[Interfaz]) {
    app.poner_ips_locales(interfaces.iter().map(|i| i.direccion).collect());
    let direcciones: Vec<String> = interfaces.iter().map(|i| origen(&i.direccion.to_string(), info.puerto)).collect();
    let redes = armar_redes(interfaces, info.puerto);
    let hostname = bloquear(anuncio).as_ref().and_then(Anuncio::nombre);
    let name_url = hostname.as_deref().map(|h| origen(h, info.puerto));
    // Sin puerto fijado, Manna prueba el 80; si abrió en otro, el 80 lo usa otro programa.
    let port_busy = puerto_fijo(app).is_none() && info.puerto != 80;
    let nuevo = valor!({
        "addresses": direcciones,
        "networks": redes,
        "port": info.puerto,
        "altPort": info.puerto_alterno,
        "portBusy": port_busy,
        "secure": info.seguro,
        "securePort": info.puerto_seguro,
        "hostname": hostname,
        "nameUrl": name_url,
    });
    let actual = app.estado.leer("system");
    let cambio = nuevo.as_object().is_some_and(|obj| obj.iter().any(|(k, v)| actual[k.as_str()] != *v));
    if cambio {
        app.estado.poner("system", nuevo);
    }
}

/// Una sola mirada a la vez: hacen falta dos seguidas sin rival, separadas 1–3 s al azar, para reiniciar.
pub async fn revisar(app: &App) -> Value {
    let revisor = app.servicio::<Revisor>().unwrap_or_else(|| Arc::new(Revisor::default()));
    let mut rx = {
        let mut guard = bloquear(&revisor.en_curso);
        if let Some(rx) = guard.as_ref() {
            rx.clone()
        } else {
            let (tx, rx) = watch::channel(None);
            *guard = Some(rx.clone());
            let (app, revisor) = (app.clone(), revisor.clone());
            tokio::spawn(async move {
                let resultado = ejecutar_revision(&app).await;
                *bloquear(&revisor.en_curso) = None;
                let _ = tx.send(Some(resultado));
            });
            rx
        }
    };
    let listo = rx.wait_for(Option::is_some).await.ok().and_then(|v| v.clone());
    listo.unwrap_or_else(|| valor!({ "blocked": app.esta_bloqueado() }))
}

async fn ejecutar_revision(app: &App) -> Value {
    let fijo = puerto_fijo(app);
    let mut hallado = rival(app, fijo).await;
    if hallado.is_none() {
        // Dos bloqueados que vean a la vez que el otro se apagó no deben arrancar juntos.
        let [a, b] = crate::azar::<2>();
        let espera = 1000 + u64::from(u16::from_le_bytes([a, b])) % 2001;
        tokio::time::sleep(Duration::from_millis(espera)).await;
        hallado = rival(app, fijo).await;
    }
    if let Some(otro) = hallado {
        app.poner_bloqueado(Some(otro));
        return valor!({ "blocked": true });
    }
    println!("El otro Manna ya no está: este se pone en marcha.");
    app.terminar(Fin::Reiniciar);
    valor!({ "blocked": false })
}

/// Busca otro Manna con el mismo nombre en este equipo (127.0.0.1) o en la red local (mDNS).
pub async fn rival(app: &App, fijo: Option<u16>) -> Option<Value> {
    let nombre = nombre_red();
    let puertos = puertos_candidatos(fijo);
    if let Some(aqui) = buscar_en(Ipv4Addr::LOCALHOST, true, &puertos, &app.id, &nombre).await {
        return Some(aqui);
    }
    let redes: Vec<Red> = interfaces_lan()
        .into_iter()
        .filter(|i| !i.es_virtual)
        .map(|i| Red { via: i.direccion, direccion: i.direccion, mascara: Some(i.mascara) })
        .collect();
    if redes.is_empty() {
        return None;
    }
    let otros = Respondedor::new(&nombre).sondear(&redes).await;
    for ip in otros {
        if let Some(alla) = buscar_en(ip, false, &puertos, &app.id, &nombre).await {
            return Some(alla);
        }
    }
    None
}

async fn buscar_en(ip: Ipv4Addr, aqui: bool, puertos: &[u16], mi_id: &str, mi_nombre: &str) -> Option<Value> {
    let mut tareas = JoinSet::new();
    let host = ip.to_string();
    for &puerto in puertos {
        let (host, mi_id, mi_nombre) = (host.clone(), mi_id.to_string(), mi_nombre.to_string());
        tareas.spawn(async move {
            let ping = pedir_ping(ip, puerto, TIMEOUT_PING).await?;
            evaluar_rival(&ping, &mi_id, &mi_nombre, &host, puerto, aqui).map(|v| (puerto, v))
        });
    }
    let mut hallados = Vec::new();
    // Se leen todas: la mayoría de los puertos no contesta, y eso no es el final de la búsqueda.
    while let Some(r) = tareas.join_next().await {
        if let Ok(Some(hallado)) = r {
            hallados.push(hallado);
        }
    }
    puertos.iter().find_map(|p| hallados.iter().find(|(hp, _)| hp == p).map(|(_, v)| v.clone()))
}

fn es_local_o_lan(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

pub(crate) async fn pedir_ping(ip: Ipv4Addr, puerto: u16, tope: Duration) -> Option<Value> {
    if !es_local_o_lan(ip) {
        return None;
    }
    let consulta = format!("GET /api/ping HTTP/1.1\r\nHost: {ip}\r\nConnection: close\r\n\r\n");
    let bytes = tokio::time::timeout(tope, async {
        let mut flujo = TcpStream::connect((ip, puerto)).await.ok()?;
        flujo.write_all(consulta.as_bytes()).await.ok()?;
        let mut buf = Vec::new();
        flujo.take(TOPE_PING).read_to_end(&mut buf).await.ok()?;
        Some(buf)
    })
    .await
    .ok()??;
    leer_ping(&bytes)
}

/// Separa cabeceras y cuerpo de una respuesta HTTP 200 a `GET /api/ping` y lee su JSON.
pub(crate) fn leer_ping(respuesta: &[u8]) -> Option<Value> {
    let corte = respuesta.windows(4).position(|w| w == b"\r\n\r\n")?;
    let cabeceras = std::str::from_utf8(&respuesta[..corte]).ok()?;
    let primera = cabeceras.lines().next()?;
    if !(primera.starts_with("HTTP/1.1 200") || primera.starts_with("HTTP/1.0 200")) {
        return None;
    }
    let cuerpo = &respuesta[corte + 4..];
    let troceado = cabeceras.lines().skip(1).any(|l| {
        let mut partes = l.splitn(2, ':');
        let clave = partes.next().unwrap_or("").trim();
        let val = partes.next().unwrap_or("").trim();
        clave.eq_ignore_ascii_case("transfer-encoding") && val.to_ascii_lowercase().contains("chunked")
    });
    if troceado {
        let plano = desfragmentar(cuerpo)?;
        serde_json::from_slice(&plano).ok()
    } else {
        serde_json::from_slice(cuerpo).ok()
    }
}

fn desfragmentar(mut resto: &[u8]) -> Option<Vec<u8>> {
    let mut salida = Vec::new();
    loop {
        let fin_linea = resto.windows(2).position(|w| w == b"\r\n")?;
        let linea = std::str::from_utf8(&resto[..fin_linea]).ok()?;
        let tam_str = linea.split(';').next()?.trim();
        let tam = usize::from_str_radix(tam_str, 16).ok()?;
        resto = &resto[fin_linea + 2..];
        if tam == 0 {
            return Some(salida);
        }
        salida.extend_from_slice(resto.get(..tam)?);
        resto = resto.get(tam + 2..)?;
    }
}

/// Decide si el JSON de `/api/ping` corresponde a otro Manna rival y arma el objeto de `system.blocked`.
pub(crate) fn evaluar_rival(ping: &Value, mi_id: &str, mi_nombre: &str, host: &str, puerto: u16, aqui: bool) -> Option<Value> {
    if ping["app"].as_str() != Some("manna") || verdadero(&ping["cloud"]) || ping["id"].as_str() == Some(mi_id) {
        return None;
    }
    // Los Manna anteriores a la 1.28 no dicen su nombre: se toman como «manna».
    let nombre = ping["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("manna");
    if nombre != mi_nombre {
        return None;
    }
    let mut datos = valor!({
        "here": aqui,
        "where": origen(host, puerto),
        "version": ping["version"].as_str().unwrap_or(""),
    });
    if verdadero(&ping["official"]) {
        datos["official"] = valor!(true);
    }
    Some(datos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_ping_plano_y_troceado() {
        let plano = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"app\":\"manna\",\"id\":\"abc\",\"version\":\"1.73.2\"}";
        let v = leer_ping(plano).unwrap();
        assert_eq!(v["app"], "manna");
        assert_eq!(v["id"], "abc");

        let cuerpo = r#"{"app":"manna","id":"xyz"}"#;
        let troceado = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{cuerpo}\r\n0\r\n\r\n", cuerpo.len());
        assert_eq!(leer_ping(troceado.as_bytes()).unwrap()["id"], "xyz");

        assert!(leer_ping(b"HTTP/1.1 404 Not Found\r\n\r\n{\"app\":\"manna\"}").is_none());
        assert!(leer_ping(b"HTTP/1.1 200 OK\r\n\r\nno es json").is_none());
        assert!(leer_ping(b"sin separador").is_none());
    }

    #[test]
    fn decide_si_es_rival() {
        let otro = valor!({ "app": "manna", "id": "otro", "name": "manna", "version": "1.73.2" });
        assert_eq!(
            evaluar_rival(&otro, "mio", "manna", "127.0.0.1", 8000, true),
            Some(valor!({ "here": true, "where": "http://127.0.0.1:8000", "version": "1.73.2" }))
        );
        // Puerto 80 sin ":80" y marca oficial cuando el otro la trae.
        let oficial = valor!({ "app": "manna", "id": "otro", "name": "manna", "version": "1.73.2", "official": true });
        assert_eq!(
            evaluar_rival(&oficial, "mio", "manna", "192.168.1.5", 80, false),
            Some(valor!({ "here": false, "where": "http://192.168.1.5", "version": "1.73.2", "official": true }))
        );
        // Mismo id: es este mismo Manna.
        assert!(evaluar_rival(&otro, "otro", "manna", "127.0.0.1", 8000, true).is_none());
        // Otro nombre de red: conviven.
        assert!(evaluar_rival(&otro, "mio", "jovenes", "127.0.0.1", 8000, true).is_none());
        // Nube: nunca es rival.
        let nube = valor!({ "app": "manna", "id": "otro", "name": "manna", "cloud": true });
        assert!(evaluar_rival(&nube, "mio", "manna", "127.0.0.1", 8000, true).is_none());
        // Otro programa.
        let ajeno = valor!({ "app": "otro", "id": "otro", "name": "manna" });
        assert!(evaluar_rival(&ajeno, "mio", "manna", "127.0.0.1", 8000, true).is_none());
        // Sin `name`: cuenta como «manna».
        let viejo = valor!({ "app": "manna", "id": "otro", "version": "1.20.0" });
        assert!(evaluar_rival(&viejo, "mio", "manna", "127.0.0.1", 8000, true).is_some());
        assert!(evaluar_rival(&viejo, "mio", "jovenes", "127.0.0.1", 8000, true).is_none());
    }

    #[test]
    fn arma_networks_desde_interfaces() {
        use manna_borde::red::ordenar_interfaces;

        let mascara = Ipv4Addr::new(255, 255, 255, 0);
        let crudas = [
            ("utun0".into(), Ipv4Addr::new(10, 8, 0, 2), mascara),
            ("Wi-Fi".into(), Ipv4Addr::new(192, 168, 1, 20), mascara),
            ("Ethernet".into(), Ipv4Addr::new(192, 168, 1, 10), mascara),
        ];
        // Ethernet es la salida: va primero, luego Wi-Fi y al final la VPN (virtual).
        let interfaces = ordenar_interfaces(&crudas, Some(Ipv4Addr::new(192, 168, 1, 10)));

        assert_eq!(
            armar_redes(&interfaces, 80),
            [
                valor!({ "name": "Ethernet", "url": "http://192.168.1.10", "virtual": false }),
                valor!({ "name": "Wi-Fi", "url": "http://192.168.1.20", "virtual": false }),
                valor!({ "name": "utun0", "url": "http://10.8.0.2", "virtual": true }),
            ]
        );
        assert_eq!(
            armar_redes(&interfaces, 8000)[0],
            valor!({ "name": "Ethernet", "url": "http://192.168.1.10:8000", "virtual": false })
        );
        assert!(armar_redes(&[], 80).is_empty());
        assert_eq!(
            direcciones_reales(&interfaces),
            [Ipv4Addr::new(192, 168, 1, 10), Ipv4Addr::new(192, 168, 1, 20)]
        );
    }
}
