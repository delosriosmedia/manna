//! Nombre en la red local (`manna.local`) por mDNS, el mismo mecanismo que usan impresoras y televisores para
//! encontrarse sin configurar nada (`server/modules/system/mdns.js`). Sin dependencias de mDNS: los paquetes DNS se
//! construyen y leen a mano (RFC 6762).
use crate::red::{interfaces_lan, misma_subred};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    collections::{HashMap, HashSet},
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};
use tokio::{net::UdpSocket, task::JoinHandle, time::Instant};

const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PUERTO: u16 = 5353;
const TTL: u32 = 60; // segundos que un dispositivo recuerda la dirección
const A: u16 = 1;
const AAAA: u16 = 28;
const NSEC: u16 = 47;
const ANY: u16 = 255;
const IN: u16 = 1;
const FLUSH: u16 = 0x8000; // «olvida lo que tenías guardado para este nombre»
const SONDEO: Duration = Duration::from_millis(700);
const SALUD: Duration = Duration::from_millis(400);
const MAX_SUFIJO: usize = 5;
/// Cada cuánto se comprueba el nombre (`REFRESH_MS` de `server/modules/system/index.js`).
const REVISION: Duration = Duration::from_secs(10);

// ---------- Paquetes (funciones puras) ----------

pub fn codificar_nombre(nombre: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for etiqueta in nombre.split('.').filter(|e| !e.is_empty()) {
        let bytes = etiqueta.as_bytes();
        // Una etiqueta DNS pasa de 63 bytes solo si el nombre no es válido: se corta antes que desbordar el largo.
        let bytes = &bytes[..bytes.len().min(63)];
        v.push(bytes.len() as u8);
        v.extend_from_slice(bytes);
    }
    v.push(0);
    v
}

fn u16_en(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(pos)?, *b.get(pos + 1)?]))
}

/// Lee un nombre, siguiendo los punteros de compresión. Devuelve (nombre en minúsculas, dónde sigue el paquete).
pub fn leer_nombre(b: &[u8], desde: usize) -> Option<(String, usize)> {
    let mut etiquetas: Vec<String> = Vec::new();
    let (mut pos, mut fin) = (desde, None);
    for _ in 0..64 {
        let largo = *b.get(pos)? as usize;
        if largo == 0 {
            return Some((etiquetas.join(".").to_lowercase(), fin.unwrap_or(pos + 1)));
        }
        if largo & 0xc0 == 0xc0 {
            fin.get_or_insert(pos + 2);
            pos = ((largo & 0x3f) << 8) | *b.get(pos + 1)? as usize;
        } else {
            etiquetas.push(String::from_utf8_lossy(b.get(pos + 1..pos + 1 + largo)?).into_owned());
            pos += 1 + largo;
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registro {
    pub nombre: String,
    pub tipo: u16,
    pub direccion: Option<Ipv4Addr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mensaje {
    pub id: u16,
    pub es_respuesta: bool,
    pub preguntas: Vec<(String, u16)>,
    pub respuestas: Vec<Registro>,
}

/// `None` si no se entiende (nada de lo que llega por la red hace caer nada).
pub fn leer_mensaje(b: &[u8]) -> Option<Mensaje> {
    let mut m = Mensaje { id: u16_en(b, 0)?, es_respuesta: b.get(2)? & 0x80 != 0, preguntas: vec![], respuestas: vec![] };
    let preguntas = u16_en(b, 4)?;
    let registros = u16_en(b, 6)? as usize + u16_en(b, 8)? as usize + u16_en(b, 10)? as usize;
    let mut pos = 12;
    for _ in 0..preguntas {
        let (nombre, fin) = leer_nombre(b, pos)?;
        m.preguntas.push((nombre, u16_en(b, fin)?));
        pos = fin + 4;
    }
    for _ in 0..registros {
        let (nombre, fin) = leer_nombre(b, pos)?;
        let tipo = u16_en(b, fin)?;
        let largo = u16_en(b, fin + 8)? as usize;
        let datos = fin + 10;
        let direccion = (tipo == A && largo == 4).then(|| b.get(datos..datos + 4)).flatten().map(|x| Ipv4Addr::new(x[0], x[1], x[2], x[3]));
        m.respuestas.push(Registro { nombre, tipo, direccion });
        pos = datos + largo;
    }
    Some(m)
}

pub fn armar_consulta(nombre: &str) -> Vec<u8> {
    let mut v = vec![0u8; 12];
    v[5] = 1;
    v.extend(codificar_nombre(nombre));
    v.extend_from_slice(&ANY.to_be_bytes());
    v.extend_from_slice(&IN.to_be_bytes());
    v
}

/// Respuesta «`nombre` está en `direccion`». `ttl` 0 = despedida (el nombre deja de existir). `legado`: respuesta directa
/// a un programa que no habla mDNS (id y tipo de su pregunta, que se repite).
pub fn armar_respuesta(nombre: &str, direccion: Ipv4Addr, ttl: u32, legado: Option<(u16, u16)>) -> Vec<u8> {
    let q = codificar_nombre(nombre);
    let clase = if legado.is_some() { IN } else { IN | FLUSH };
    let mut v = vec![0u8; 12];
    v[..2].copy_from_slice(&legado.map_or(0, |l| l.0).to_be_bytes());
    v[2..4].copy_from_slice(&0x8400u16.to_be_bytes());
    v[4..6].copy_from_slice(&u16::from(legado.is_some()).to_be_bytes());
    v[6..8].copy_from_slice(&1u16.to_be_bytes());
    v[10..12].copy_from_slice(&1u16.to_be_bytes());
    if let Some((_, tipo)) = legado {
        v.extend(&q);
        v.extend_from_slice(&tipo.to_be_bytes());
        v.extend_from_slice(&IN.to_be_bytes());
    }
    let mut registro = |tipo: u16, datos: &[u8]| {
        v.extend(&q);
        v.extend_from_slice(&tipo.to_be_bytes());
        v.extend_from_slice(&clase.to_be_bytes());
        v.extend_from_slice(&(if legado.is_some() { ttl.min(10) } else { ttl }).to_be_bytes());
        v.extend_from_slice(&(datos.len() as u16).to_be_bytes());
        v.extend_from_slice(datos);
    };
    registro(A, &direccion.octets());
    // NSEC: «este nombre solo tiene dirección IPv4». Evita que los dispositivos esperen una IPv6 que no llegará.
    let mut nsec = q.clone();
    nsec.extend_from_slice(&[0, 1, 0x40]);
    registro(NSEC, &nsec);
    v
}

// ---------- Respondedor ----------

/// Una red por la que se anuncia: `via` es la dirección de la interfaz; `direccion`, la que se anuncia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Red {
    pub via: Ipv4Addr,
    pub direccion: Ipv4Addr,
    pub mascara: Option<Ipv4Addr>,
}

struct Enchufe {
    socket: UdpSocket,
    via: Ipv4Addr,
    direccion: Ipv4Addr,
    mascara: Option<Ipv4Addr>,
    /// Cuándo se oyó volver la propia respuesta (prueba de que esta red oye y habla; ver `sano`).
    oido: Mutex<Option<Instant>>,
    muerto: AtomicBool,
}

struct Entrada {
    datos: Arc<Enchufe>,
    tarea: JoinHandle<()>,
}

impl Drop for Entrada {
    fn drop(&mut self) {
        self.tarea.abort(); // la tarea tiene el enchufe: al caer, se cierra
    }
}

#[derive(Default)]
struct Estado {
    entradas: Vec<Entrada>, // una por red
    candidato: String,      // nombre que se está comprobando
    nombre: Option<String>, // nombre ya conseguido
    anterior: Option<String>, // el nombre de antes, que se sigue contestando tras recuperar el base (ver `iniciar`)
    conflicto: bool,
    // Nombre por el que se pregunta (sondeo, `libre`) → direcciones de otros equipos que contestaron.
    preguntados: HashMap<String, HashSet<Ipv4Addr>>,
}

type Compartido = Arc<Mutex<Estado>>;

fn cerrar(e: &Compartido) -> MutexGuard<'_, Estado> {
    e.lock().unwrap_or_else(|p| p.into_inner()) // un pánico ajeno no deja el nombre sin poder cerrarse
}

fn enviar(s: &Enchufe, paquete: &[u8], a: SocketAddrV4) {
    let _ = s.socket.try_send_to(paquete, SocketAddr::V4(a)); // red caída: se reintenta en el próximo anuncio
}

fn enviar_al_grupo(e: &Compartido, paquete: &[u8]) {
    for x in &cerrar(e).entradas {
        enviar(&x.datos, paquete, SocketAddrV4::new(GRUPO, PUERTO));
    }
}

fn al_recibir(e: &Compartido, s: &Enchufe, buf: &[u8], de: SocketAddrV4) {
    let Some(m) = leer_mensaje(buf) else { return };
    let mut est = cerrar(e);
    let nombre = format!("{}.local", est.nombre.as_deref().unwrap_or(&est.candidato));

    if m.es_respuesta {
        let mias: Vec<Ipv4Addr> = est.entradas.iter().map(|x| x.datos.direccion).collect();
        for (r, d) in m.respuestas.iter().filter(|r| r.tipo == A).filter_map(|r| Some((r, r.direccion?))) {
            if r.nombre == nombre {
                // Nuestra propia respuesta, que vuelve por la red.
                for x in est.entradas.iter().filter(|x| x.datos.direccion == d) {
                    *x.datos.oido.lock().unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
                }
            }
            if mias.contains(&d) {
                continue;
            }
            // Otro equipo responde por el nombre que queremos, o por uno que se está preguntando.
            if r.nombre == nombre {
                est.conflicto = true;
            }
            if let Some(otros) = est.preguntados.get_mut(&r.nombre) {
                otros.insert(d);
            }
        }
        return;
    }
    if est.nombre.is_none() {
        return; // todavía comprobando si el nombre está libre
    }
    let pregunta = m.preguntas.iter().find(|(n, t)| (*n == nombre || est.anterior.as_deref() == Some(n)) && [A, AAAA, ANY].contains(t));
    // Cada red contesta solo a los dispositivos de su propia red, con su propia dirección.
    let Some((nombre, tipo)) = pregunta else { return };
    if !misma_subred(*de.ip(), s.via, s.mascara) {
        return;
    }
    if de.port() == PUERTO {
        enviar(s, &armar_respuesta(nombre, s.direccion, TTL, None), SocketAddrV4::new(GRUPO, PUERTO));
    } else {
        enviar(s, &armar_respuesta(nombre, s.direccion, TTL, Some((m.id, *tipo))), de);
    }
}

fn abrir_socket(red: &Red) -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    // En Mac y Linux hace falta también esto para compartir el 5353 con el sistema y con otros Manna.
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PUERTO).into())?;
    s.join_multicast_v4(&GRUPO, &red.via)?;
    s.set_multicast_if_v4(&red.via)?;
    s.set_multicast_ttl_v4(255)?;
    s.set_nonblocking(true)?;
    UdpSocket::from_std(s.into())
}

fn abrir_entrada(e: &Compartido, red: &Red) -> Option<Entrada> {
    let datos = Arc::new(Enchufe { socket: abrir_socket(red).ok()?, via: red.via, direccion: red.direccion, mascara: red.mascara, oido: Mutex::new(None), muerto: AtomicBool::new(false) });
    let (estado, mio) = (e.clone(), datos.clone());
    let tarea = tokio::spawn(async move {
        let mut buf = vec![0u8; 9000];
        loop {
            match mio.socket.recv_from(&mut buf).await {
                Ok((n, SocketAddr::V4(de))) => al_recibir(&estado, &mio, &buf[..n], de),
                Ok(_) => {}
                // Windows avisa así de un envío que nadie recibió: no es que la red haya fallado.
                Err(err) if err.kind() == io::ErrorKind::ConnectionReset => {}
                Err(_) => {
                    mio.muerto.store(true, Ordering::Relaxed);
                    break;
                }
            }
        }
    });
    Some(Entrada { datos, tarea })
}

fn anunciar(e: &Compartido, ttl: u32) {
    let est = cerrar(e);
    let Some(nombre) = &est.nombre else { return };
    for x in &est.entradas {
        enviar(&x.datos, &armar_respuesta(&format!("{nombre}.local"), x.datos.direccion, ttl, None), SocketAddrV4::new(GRUPO, PUERTO));
    }
}

/// El anunciador. `base`: nombre deseado sin «.local» (p. ej. «manna»). Si otro equipo de la red ya lo usa se toma
/// «manna-2», «manna-3»… hasta «manna-5», para que dos instalaciones no se pisen.
pub struct Respondedor {
    base: String,
    estado: Compartido,
}

impl Drop for Respondedor {
    fn drop(&mut self) {
        cerrar(&self.estado).entradas.clear(); // las tareas de lectura tienen el estado: si no, no se soltaría nunca
    }
}

impl Respondedor {
    pub fn new(base: &str) -> Self {
        Self { base: base.to_string(), estado: Arc::default() }
    }

    /// El nombre conseguido («manna.local»), o `None`.
    pub fn nombre(&self) -> Option<String> {
        cerrar(&self.estado).nombre.as_ref().map(|n| format!("{n}.local"))
    }

    fn abrir_todas(&self, redes: &[Red]) -> bool {
        let entradas: Vec<Entrada> = redes.iter().filter_map(|r| abrir_entrada(&self.estado, r)).collect();
        let hay = !entradas.is_empty();
        cerrar(&self.estado).entradas = entradas;
        hay
    }

    async fn reclamar(&self) {
        cerrar(&self.estado).nombre = None;
        for n in 1..=MAX_SUFIJO {
            let candidato = if n == 1 { self.base.clone() } else { format!("{}-{n}", self.base) };
            {
                let mut e = cerrar(&self.estado);
                e.candidato = candidato.clone();
                e.conflicto = false;
            }
            // Se pregunta dos veces si alguien ya tiene el nombre; `al_recibir` anota si otro equipo responde.
            for _ in 0..2 {
                enviar_al_grupo(&self.estado, &armar_consulta(&format!("{candidato}.local")));
                tokio::time::sleep(SONDEO / 2).await;
            }
            let mut e = cerrar(&self.estado);
            if !e.conflicto {
                e.nombre = Some(candidato);
                return;
            }
        }
    }

    /// Anuncia el nombre en `redes`. `conservar`: el nombre que tenía (al recuperar el base), que se sigue contestando
    /// para no dejar colgados a los dispositivos que entraron por él. Devuelve el nombre conseguido o `None`.
    pub async fn iniciar(&self, redes: &[Red], conservar: Option<&str>) -> Option<String> {
        {
            let mut e = cerrar(&self.estado);
            e.anterior = conservar.map(str::to_string);
            e.entradas.clear();
        }
        if !self.abrir_todas(redes) {
            cerrar(&self.estado).nombre = None;
            return None;
        }
        self.reclamar().await;
        anunciar(&self.estado, TTL);
        let e = self.estado.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            anunciar(&e, TTL);
        });
        self.nombre()
    }

    /// ¿Sigue funcionando el nombre de verdad? Se pregunta a sí mismo por la red y espera oír su propia respuesta.
    /// Tras dormir el equipo, o si la wifi se cae y vuelve, el sistema puede dejar el socket abierto pero sordo o
    /// mudo sin avisar: entonces `false`, y quien llama debe volver a `iniciar`.
    pub async fn sano(&self) -> bool {
        let nombre = {
            let e = cerrar(&self.estado);
            if e.entradas.is_empty() || e.entradas.iter().any(|x| x.datos.muerto.load(Ordering::Relaxed)) {
                return false;
            }
            let Some(n) = &e.nombre else { return false };
            format!("{n}.local")
        };
        let desde = Instant::now();
        enviar_al_grupo(&self.estado, &armar_consulta(&nombre));
        tokio::time::sleep(SALUD).await;
        cerrar(&self.estado).entradas.iter().all(|x| x.datos.oido.lock().unwrap_or_else(|p| p.into_inner()).is_some_and(|t| t >= desde))
    }

    /// Quién más contesta por el nombre, sin anunciarse ni quedárselo: las direcciones de otros equipos (las del propio,
    /// como otro Manna en otro puerto, no cuentan). También por los nombres con sufijo: quien lo encontró ocupado al
    /// arrancar quedó como «manna-2», y puede ser el equipo oficial.
    pub async fn sondear(&self, redes: &[Red]) -> Vec<Ipv4Addr> {
        self.abrir_todas(redes);
        let nombres: Vec<String> = (1..=MAX_SUFIJO).map(|i| if i == 1 { format!("{}.local", self.base) } else { format!("{}-{i}.local", self.base) }).collect();
        {
            let mut e = cerrar(&self.estado);
            e.nombre = None;
            e.candidato = self.base.clone();
            e.preguntados = nombres.iter().map(|n| (n.clone(), HashSet::new())).collect();
        }
        for _ in 0..3 {
            for n in &nombres {
                enviar_al_grupo(&self.estado, &armar_consulta(n));
            }
            tokio::time::sleep(SONDEO / 2).await;
        }
        let mut e = cerrar(&self.estado);
        e.entradas.clear();
        let mut halladas: Vec<Ipv4Addr> = e.preguntados.drain().flat_map(|(_, d)| d).collect::<HashSet<_>>().into_iter().collect();
        halladas.sort();
        halladas
    }

    /// ¿Nadie más contesta por este nombre? Se pregunta por las redes ya abiertas, sin soltar el nombre propio.
    pub async fn libre(&self, nombre: &str) -> bool {
        cerrar(&self.estado).preguntados.insert(nombre.to_string(), HashSet::new());
        for _ in 0..2 {
            enviar_al_grupo(&self.estado, &armar_consulta(nombre));
            tokio::time::sleep(SONDEO / 2).await;
        }
        let mut e = cerrar(&self.estado);
        // Un `sondear` a la vez lo habría borrado: entonces no se sabe, y no se da por libre.
        let otros = e.preguntados.remove(nombre);
        !e.entradas.is_empty() && otros.is_some_and(|o| o.is_empty())
    }

    /// Se despide (TTL 0) y suelta las redes.
    pub async fn detener(&self) {
        anunciar(&self.estado, 0);
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut e = cerrar(&self.estado);
        e.entradas.clear();
        e.nombre = None;
        e.anterior = None;
    }
}

// ---------- Anuncio: lo que hace Manna con el respondedor ----------

fn redes_de(host: Option<Ipv4Addr>) -> Vec<Red> {
    let todas = interfaces_lan();
    // El nombre se anuncia en las redes reales. Si el servidor escucha en una sola dirección (MANNA_HOST), es esa la que se anuncia.
    let reales: Vec<_> = todas.iter().filter(|i| !i.es_virtual).collect();
    let elegidas = if reales.is_empty() { todas.iter().collect() } else { reales };
    elegidas.into_iter().map(|i| Red { via: i.direccion, direccion: host.unwrap_or(i.direccion), mascara: Some(i.mascara) }).collect()
}

async fn vuelta(r: &Respondedor, redes: &[Red], anunciado: &mut Option<String>, fallos: &mut u32, dicho: &mut String) {
    let firma = redes.iter().map(|n| format!("{}>{}", n.via, n.direccion)).collect::<Vec<_>>().join(",");
    // Si la comprobación falla tres veces seguidas incluso recién rehecho, es que este sistema no permite hacerla: se
    // deja de comprobar para no reiniciar el nombre sin parar.
    let comprobar = *fallos < 3;
    let sano = comprobar && r.sano().await;
    let roto = comprobar && !sano;
    *fallos = if roto { *fallos + 1 } else { 0 };
    // Con sufijo («manna-2»: al arrancar, otro equipo tenía el nombre), en cuanto el nombre queda libre se recupera.
    let base = format!("{}.local", r.base);
    let anterior = r.nombre();
    let recuperar = sano && anterior.as_deref() != Some(&base) && r.libre(&base).await;
    if anunciado.as_deref() == Some(&firma) && !roto && !recuperar {
        return;
    }
    let motivo = match anunciado {
        None => "",
        Some(f) if *f != firma => "cambió la red; ",
        _ if recuperar => "el nombre base quedó libre; ",
        _ => "el nombre dejó de contestar; ",
    };
    *anunciado = Some(firma);
    r.iniciar(redes, if recuperar { anterior.as_deref() } else { None }).await;
    let resultado = match r.nombre() {
        None => format!("no se pudo anunciar {base}"),
        Some(n) if n == base => format!("anunciado como {base}"),
        Some(n) => format!("otro equipo de la red ya contesta por {base}: este queda como {n}"),
    };
    let linea = format!("Red: {motivo}{resultado} ({}).", redes.iter().map(|n| n.direccion.to_string()).collect::<Vec<_>>().join(", "));
    // Una vez cada cosa: donde la comprobación no funciona, se vuelve a anunciar cada 10 s.
    if linea != *dicho {
        println!("{linea}");
        *dicho = linea;
    }
}

/// El nombre de Manna en la red, vigilado: se comprueba cada 10 s y se rehace si cambia la IP o deja de funcionar.
pub struct Anuncio {
    respondedor: Arc<Respondedor>,
    tarea: JoinHandle<()>,
}

impl Anuncio {
    /// `base`: el nombre sin «.local» (ver `nombre_red`). `host`: `MANNA_HOST`, si lo hay, que es lo que se anuncia.
    pub fn iniciar(base: &str, host: Option<Ipv4Addr>) -> Self {
        Self::iniciar_con(base, REVISION, move || redes_de(host))
    }

    /// Como `iniciar`, con las redes y el intervalo a elección (las pruebas anuncian solo por 127.0.0.1).
    pub fn iniciar_con(base: &str, intervalo: Duration, redes: impl Fn() -> Vec<Red> + Send + 'static) -> Self {
        let respondedor = Arc::new(Respondedor::new(base));
        let r = respondedor.clone();
        let tarea = tokio::spawn(async move {
            let (mut anunciado, mut fallos, mut dicho) = (None, 0, String::new());
            loop {
                vuelta(&r, &redes(), &mut anunciado, &mut fallos, &mut dicho).await;
                tokio::time::sleep(intervalo).await;
            }
        });
        Self { respondedor, tarea }
    }

    /// El nombre conseguido («manna.local» o con sufijo), o `None`.
    pub fn nombre(&self) -> Option<String> {
        self.respondedor.nombre()
    }

    pub async fn detener(self) {
        self.tarea.abort();
        self.respondedor.detener().await;
    }
}
