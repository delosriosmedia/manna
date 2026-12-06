//! El navegador integrado (E7, parte 1; sección 5 de `docs/plan-escritorio-rust.md`): cada pestaña es una vista web hija
//! de la ventana principal. El servidor lleva la lista y decide; la app (`rust/app`) pone el `Motor` al arrancar y avisa
//! de lo que pasa en cada vista. Sin app (`manna` solo, sin ventanas), las órdenes responden 409.
//! Todo es de la ventana principal: las órdenes la exigen y el espacio `navegador` solo le llega a ella.
use crate::{
    bloquear, entero_js,
    estado::Estado,
    http::{es_host_de_manna, HttpError},
    App,
};
use axum::Router;
use serde_json::{json, Value};
use std::{
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};
use tokio::sync::watch;
use url::{Host, Url};

const NS: &str = "navegador";
pub const SIN_APP: &str = "El navegador solo funciona en la app de Manna, con su ventana.";
const SOLO_VENTANA: &str = "El navegador solo funciona en la ventana principal de Manna.";
const DIRECCION_MALA: &str = "Esa dirección no es válida: escribe una como «ejemplo.org» o «https://ejemplo.org».";
const DE_MANNA: &str = "Las direcciones de Manna no se abren en el navegador.";
const PESTANA_MALA: &str = "Falta la pestaña: su número.";
const SIN_PESTANA: &str = "Esa pestaña ya no está.";
const HUECO_MALO: &str = "El hueco del navegador no es válido: x, y, ancho y alto en píxeles, sin negativos.";
const VISIBLE_MALO: &str = "Falta si el navegador se ve: verdadero o falso.";
const MAX_DIRECCION: usize = 8192;
const MAX_PIXELES: f64 = 100_000.0;

/// Dónde van las pestañas, en píxeles CSS de la ventana principal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hueco {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

/// Lo que la app hace con la vista `nav-<id>`.
#[derive(Debug, PartialEq)]
pub enum Paso {
    Abrir(Url),
    Ir(Url),
    Atras,
    Adelante,
    Recargar,
    Cerrar,
}

/// La parte nativa, que pone la app. Vuelve enseguida: la app lo hace en su hilo principal, en el orden en que llega.
pub trait Motor: Send + Sync {
    fn hacer(&self, id: u64, paso: Paso);
    /// Cambió lo que se ve: la app lee `Navegador::delante` y coloca (una ráfaga se junta en una sola vez).
    fn colocar(&self);
}

/// Una pestaña, como la ve la barra.
#[derive(Clone, Debug, PartialEq)]
pub struct Pestana {
    pub id: u64,
    pub url: String,
    pub titulo: String,
    pub cargando: bool,
    pub atras: bool,
    pub adelante: bool,
}

struct Interior {
    motor: Result<Arc<dyn Motor>, String>,
    lista: Vec<Pestana>,
    activa: Option<u64>,
    siguiente: u64,
    /// Sin área es como no tener hueco: las vistas, ocultas.
    hueco: Option<Hueco>,
    visible: bool,
}

impl Interior {
    fn json(&self) -> Value {
        let pestanas: Vec<Value> = self
            .lista
            .iter()
            .map(|p| json!({ "id": p.id, "url": p.url, "titulo": p.titulo, "cargando": p.cargando, "atras": p.atras, "adelante": p.adelante }))
            .collect();
        json!({ "disponible": self.motor.is_ok(), "visible": self.visible, "activa": self.activa, "pestanas": pestanas })
    }

    fn delante(&self) -> Option<(u64, Hueco)> {
        Some((self.activa.filter(|_| self.visible)?, self.hueco?))
    }

    fn existe(&self, id: u64) -> Result<(), HttpError> {
        if self.lista.iter().any(|p| p.id == id) { Ok(()) } else { Err(HttpError::new(404, SIN_PESTANA)) }
    }

    fn quitar(&mut self, id: u64) {
        let Some(n) = self.lista.iter().position(|p| p.id == id) else { return };
        self.lista.remove(n);
        if self.activa == Some(id) {
            // Queda delante la de al lado: la siguiente o, si era la última, la anterior.
            self.activa = self.lista.get(n).or(self.lista.last()).map(|p| p.id);
        }
    }
}

/// El servicio (`app.servicio::<Navegador>()`): la app lo conecta y le avisa; las órdenes pasan por él.
pub struct Navegador {
    interior: Mutex<Interior>,
    estado: Estado,
    nombre_red: String,
    ips: watch::Receiver<Vec<Ipv4Addr>>,
}

type Orden = fn(&Navegador, &Value) -> Result<Value, HttpError>;

// Todas piden la ventana principal y un administrador; las que nombran una pestaña llevan su `id`.
const ORDENES: [(&str, Orden); 9] = [
    ("navegador.abrir", Navegador::abrir),
    ("navegador.cerrar", Navegador::cerrar),
    ("navegador.elegir", Navegador::elegir),
    ("navegador.ir", Navegador::ir),
    ("navegador.atras", |n, d| n.mover(d, Paso::Atras)),
    ("navegador.adelante", |n, d| n.mover(d, Paso::Adelante)),
    ("navegador.recargar", |n, d| n.mover(d, Paso::Recargar)),
    ("navegador.hueco", Navegador::hueco),
    ("navegador.mostrar", Navegador::mostrar),
];

pub fn registrar(app: &App) -> Router<App> {
    let nav = Navegador::nuevo(app.estado.clone(), app.nombre_red.clone(), app.ips_locales.subscribe());
    app.estado.registrar_de_ventana(NS, bloquear(&nav.interior).json());
    app.dar_servicio(Arc::new(nav));
    for (tipo, orden) in ORDENES {
        app.accion(tipo, Some("system.admin"), move |app, ctx, d| async move {
            if !ctx.ventana {
                return Err(HttpError::new(403, SOLO_VENTANA));
            }
            let nav = app.servicio::<Navegador>().ok_or_else(|| HttpError::interno("falta el servicio del navegador"))?;
            orden(&nav, &d)
        });
    }
    Router::new()
}

impl Navegador {
    pub fn nuevo(estado: Estado, nombre_red: String, ips: watch::Receiver<Vec<Ipv4Addr>>) -> Navegador {
        let interior = Interior { motor: Err(SIN_APP.into()), lista: Vec::new(), activa: None, siguiente: 0, hueco: None, visible: false };
        Navegador { interior: Mutex::new(interior), estado, nombre_red, ips }
    }

    /// La app con ventana pone su motor al arrancar.
    pub fn conectar(&self, motor: Arc<dyn Motor>) {
        self.cambiar(|i| i.motor = Ok(motor));
    }

    /// La app no puede ofrecerlo en este equipo; `motivo` es lo que responden las órdenes.
    pub fn no_disponible(&self, motivo: String) {
        self.cambiar(|i| i.motor = Err(motivo));
    }

    /// La pestaña que se ve y su hueco; `None` si no se ve ninguna.
    pub fn delante(&self) -> Option<(u64, Hueco)> {
        bloquear(&self.interior).delante()
    }

    /// Regla 3: una vista del navegador nunca carga Manna ni nada de este equipo.
    pub fn de_manna(&self, url: &Url) -> bool {
        de_manna(url, &self.nombre_red, &self.ips.borrow())
    }

    /// La app avisa de lo que pasó en una vista (dirección, título, si carga, atrás y adelante).
    pub fn pestana(&self, id: u64, f: impl FnOnce(&mut Pestana)) {
        self.cambiar(|i| i.lista.iter_mut().find(|p| p.id == id).map(f));
    }

    /// La vista no se pudo crear: la pestaña se quita.
    pub fn quitar(&self, id: u64) {
        self.cambiar(|i| i.quitar(id));
    }

    /// Cambia con el candado puesto y publica si cambió; si cambió lo que se ve, avisa al motor ya sin candado (en el
    /// hilo principal, `colocar` corre en el momento y vuelve a leer `delante`).
    fn cambiar<T>(&self, f: impl FnOnce(&mut Interior) -> T) -> T {
        let (r, colocar) = {
            let mut i = bloquear(&self.interior);
            let (antes, delante) = (i.json(), i.delante());
            let r = f(&mut i);
            let ahora = i.json();
            if ahora != antes {
                self.estado.poner(NS, ahora);
            }
            (r, i.motor.clone().ok().filter(|_| i.delante() != delante))
        };
        if let Some(m) = colocar {
            m.colocar();
        }
        r
    }

    /// Una orden: sin app, 409. `hacer` va con el candado puesto para que el motor reciba los pasos en orden; las
    /// órdenes nunca corren en el hilo principal de la app, así que no espera.
    fn ordenar<T>(&self, f: impl FnOnce(&mut Interior, &dyn Motor) -> Result<T, HttpError>) -> Result<T, HttpError> {
        self.cambiar(|i| {
            let motor = i.motor.clone().map_err(|e| HttpError::new(409, e))?;
            f(i, &*motor)
        })
    }

    fn abrir(&self, d: &Value) -> Result<Value, HttpError> {
        let url = self.direccion(&d["url"])?;
        let id = self.ordenar(|i, m| {
            i.siguiente += 1;
            let id = i.siguiente;
            i.lista.push(Pestana { id, url: url.to_string(), titulo: String::new(), cargando: true, atras: false, adelante: false });
            i.activa = Some(id);
            m.hacer(id, Paso::Abrir(url));
            Ok(id)
        })?;
        Ok(json!({ "id": id }))
    }

    fn cerrar(&self, d: &Value) -> Result<Value, HttpError> {
        let id = id(d)?;
        self.ordenar(|i, m| {
            i.existe(id)?;
            i.quitar(id);
            m.hacer(id, Paso::Cerrar);
            Ok(Value::Null)
        })
    }

    fn elegir(&self, d: &Value) -> Result<Value, HttpError> {
        let id = id(d)?;
        self.ordenar(|i, _| {
            i.existe(id)?;
            i.activa = Some(id);
            Ok(Value::Null)
        })
    }

    fn ir(&self, d: &Value) -> Result<Value, HttpError> {
        let (id, url) = (id(d)?, self.direccion(&d["url"])?);
        self.ordenar(|i, m| {
            i.existe(id)?;
            m.hacer(id, Paso::Ir(url));
            Ok(Value::Null)
        })
    }

    fn mover(&self, d: &Value, paso: Paso) -> Result<Value, HttpError> {
        let id = id(d)?;
        self.ordenar(|i, m| {
            i.existe(id)?;
            m.hacer(id, paso);
            Ok(Value::Null)
        })
    }

    /// Llega muchas veces seguidas al arrastrar el borde de la ventana: si no cambió, no hace nada.
    fn hueco(&self, d: &Value) -> Result<Value, HttpError> {
        let hueco = hueco(d)?;
        self.ordenar(|i, _| {
            i.hueco = hueco;
            Ok(Value::Null)
        })
    }

    fn mostrar(&self, d: &Value) -> Result<Value, HttpError> {
        let visible = d["visible"].as_bool().ok_or_else(|| HttpError::new(400, VISIBLE_MALO))?;
        self.ordenar(|i, _| {
            i.visible = visible;
            Ok(Value::Null)
        })
    }

    /// Lo que escribe la persona: sin `http://` ni `https://` se le pone `https://`; solo esas dos y nunca Manna.
    fn direccion(&self, v: &Value) -> Result<Url, HttpError> {
        let mala = || HttpError::new(400, DIRECCION_MALA);
        let texto = v.as_str().map(str::trim).filter(|t| !t.is_empty() && t.len() <= MAX_DIRECCION).ok_or_else(mala)?;
        let web = |u: &Url| matches!(u.scheme(), "http" | "https") && u.host().is_some();
        let url = match Url::parse(texto) {
            Ok(u) if web(&u) => u,
            _ if texto.contains("://") => return Err(mala()),
            _ => Url::parse(&format!("https://{texto}")).ok().filter(web).ok_or_else(mala)?,
        };
        if self.de_manna(&url) {
            return Err(HttpError::new(400, DE_MANNA));
        }
        Ok(url)
    }
}

fn id(d: &Value) -> Result<u64, HttpError> {
    entero_js(&d["id"]).filter(|n| *n > 0).map(|n| n as u64).ok_or_else(|| HttpError::new(400, PESTANA_MALA))
}

/// `{ x, y, ancho, alto }` en píxeles CSS; con ancho o alto en 0, sin hueco.
fn hueco(d: &Value) -> Result<Option<Hueco>, HttpError> {
    let n = |k: &str| d[k].as_f64().filter(|v| (0.0..=MAX_PIXELES).contains(v)).ok_or_else(|| HttpError::new(400, HUECO_MALO));
    let h = Hueco { x: n("x")?, y: n("y")?, ancho: n("ancho")?, alto: n("alto")? };
    Ok(Some(h).filter(|h| h.ancho > 0.0 && h.alto > 0.0))
}

/// Las direcciones de este equipo: cualquier `127.x`, `0.0.0.0`, `[::1]`, `localhost` y sus subdominios, el nombre
/// de Manna en la red (`<nombre>.local` y sus sufijos) y las IPv4 del equipo, con cualquier puerto.
pub fn de_manna(url: &Url, nombre_red: &str, ips: &[Ipv4Addr]) -> bool {
    let v4 = |ip: Ipv4Addr| ip.is_loopback() || ip.is_unspecified() || ips.contains(&ip);
    match url.host() {
        Some(Host::Ipv4(ip)) => v4(ip),
        Some(Host::Ipv6(ip)) => ip.is_loopback() || ip.is_unspecified() || ip.to_ipv4_mapped().is_some_and(v4),
        Some(Host::Domain(d)) => {
            let d = d.strip_suffix('.').unwrap_or(d).to_ascii_lowercase();
            d == "localhost" || d.ends_with(".localhost") || es_host_de_manna(&d, nombre_red, ips)
        }
        None => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    const IPS: [Ipv4Addr; 1] = [Ipv4Addr::new(192, 168, 1, 10)];

    #[derive(Default)]
    struct Falso {
        pasos: Mutex<Vec<(u64, Paso)>>,
        colocadas: AtomicUsize,
    }

    impl Motor for Falso {
        fn hacer(&self, id: u64, paso: Paso) {
            bloquear(&self.pasos).push((id, paso));
        }
        fn colocar(&self) {
            self.colocadas.fetch_add(1, SeqCst);
        }
    }

    fn navegador() -> (Navegador, Estado) {
        let estado = Estado::default();
        estado.registrar_de_ventana(NS, json!({}));
        (Navegador::nuevo(estado.clone(), "manna".into(), watch::Sender::new(IPS.to_vec()).subscribe()), estado)
    }

    fn con_motor() -> (Navegador, Estado, Arc<Falso>) {
        let (nav, estado) = navegador();
        let motor = Arc::new(Falso::default());
        nav.conectar(motor.clone());
        (nav, estado, motor)
    }

    fn url(u: &str) -> Url {
        Url::parse(u).unwrap()
    }

    #[test]
    fn las_direcciones_de_manna_y_del_equipo_no_se_abren() {
        for u in [
            "http://localhost:8172/control",
            "http://LOCALHOST./",
            "http://app.localhost",
            "http://127.0.0.1",
            "https://127.0.0.2:443/",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://0.0.0.0:8000/",
            "http://[::1]:8000/",
            "http://[::]/",
            "http://[::ffff:127.0.0.1]/",
            "http://manna.local/control",
            "http://MANNA-2.local.:8000/",
            "http://192.168.1.10/",
            "http://192.168.1.10:8443/",
        ] {
            assert!(de_manna(&url(u), "manna", &IPS), "debía rechazar {u}");
        }
        for u in ["https://example.org/", "http://192.168.1.99/", "http://impresora.local/", "https://manna.local.ejemplo.org/", "https://localtest.me/"] {
            assert!(!de_manna(&url(u), "manna", &IPS), "debía aceptar {u}");
        }
    }

    #[test]
    fn la_direccion_que_llega_se_completa_y_se_revisa() {
        let (nav, _) = navegador();
        let ok = |v: Value| nav.direccion(&v).map(|u| u.to_string());
        assert_eq!(ok(json!("example.org")).unwrap(), "https://example.org/");
        assert_eq!(ok(json!("  http://example.org/a?b=1 ")).unwrap(), "http://example.org/a?b=1");
        assert_eq!(ok(json!("example.org:8080/x")).unwrap(), "https://example.org:8080/x");
        for malo in [json!(""), json!("   "), json!(42), json!(null), json!("ftp://example.org"), json!("file:///etc/passwd"), json!("javascript:alert(1)"), json!("about:blank"), json!("http://"), json!("x".repeat(9000))] {
            assert_eq!(nav.direccion(&malo).unwrap_err().1, DIRECCION_MALA, "debía rechazar {malo}");
        }
        for manna in ["localhost:8172", "http://127.0.0.1:8172/control", "manna.local", "192.168.1.10"] {
            assert_eq!(nav.direccion(&json!(manna)).unwrap_err().1, DE_MANNA, "debía rechazar {manna}");
        }
    }

    #[test]
    fn el_hueco_se_revisa() {
        assert_eq!(hueco(&json!({ "x": 0, "y": 48.5, "ancho": 1280, "alto": 720 })).unwrap(), Some(Hueco { x: 0.0, y: 48.5, ancho: 1280.0, alto: 720.0 }));
        assert_eq!(hueco(&json!({ "x": 10, "y": 10, "ancho": 0, "alto": 720 })).unwrap(), None);
        for malo in [json!({}), json!({ "x": -1, "y": 0, "ancho": 10, "alto": 10 }), json!({ "x": "0", "y": 0, "ancho": 10, "alto": 10 }), json!({ "x": 0, "y": 0, "ancho": 1e9, "alto": 10 })] {
            assert_eq!(hueco(&malo).unwrap_err().1, HUECO_MALO, "debía rechazar {malo}");
        }
        assert_eq!(id(&json!({ "id": 0 })).unwrap_err().1, PESTANA_MALA);
        assert_eq!(id(&json!({ "id": "3" })).unwrap_err().1, PESTANA_MALA);
        assert_eq!(id(&json!({ "id": 3.0 })).unwrap(), 3);
    }

    #[test]
    fn sin_app_responde_409_pero_revisa_antes_lo_que_llega() {
        let (nav, estado) = navegador();
        assert_eq!(estado.leer(NS), json!({}));
        let e = nav.abrir(&json!({ "url": "https://example.org" })).unwrap_err();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (409, SIN_APP));
        assert_eq!(nav.cerrar(&json!({ "id": 1 })).unwrap_err().0.as_u16(), 409);
        assert_eq!(nav.hueco(&json!({ "x": 0, "y": 0, "ancho": 10, "alto": 10 })).unwrap_err().0.as_u16(), 409);
        assert_eq!(nav.abrir(&json!({ "url": "ftp://x" })).unwrap_err().0.as_u16(), 400);
        assert_eq!(nav.mostrar(&json!({ "visible": "si" })).unwrap_err().0.as_u16(), 400);
        nav.no_disponible("Necesita macOS 14.".into());
        assert_eq!(nav.abrir(&json!({ "url": "https://example.org" })).unwrap_err().1, "Necesita macOS 14.");
    }

    #[test]
    fn abrir_elegir_cerrar_y_lo_que_se_ve() {
        let (nav, estado, motor) = con_motor();
        assert_eq!(estado.leer(NS), json!({ "disponible": true, "visible": false, "activa": null, "pestanas": [] }));
        assert_eq!(nav.abrir(&json!({ "url": "https://example.org" })).unwrap(), json!({ "id": 1 }));
        assert_eq!(nav.abrir(&json!({ "url": "example.com" })).unwrap(), json!({ "id": 2 }));
        let e = estado.leer(NS);
        assert_eq!((e["activa"].as_u64(), e["pestanas"][1]["url"].as_str(), e["pestanas"][1]["cargando"].as_bool()), (Some(2), Some("https://example.com/"), Some(true)));
        // Sin hueco ni visible no se ve ninguna: el motor no tiene nada que colocar.
        assert_eq!((nav.delante(), motor.colocadas.load(SeqCst)), (None, 0));
        let h = json!({ "x": 0, "y": 40, "ancho": 1280, "alto": 720 });
        nav.hueco(&h).unwrap();
        nav.mostrar(&json!({ "visible": true })).unwrap();
        assert_eq!(nav.delante(), Some((2, Hueco { x: 0.0, y: 40.0, ancho: 1280.0, alto: 720.0 })));
        // La ráfaga del mismo hueco no vuelve a colocar ni a publicar.
        let (colocadas, rev) = (motor.colocadas.load(SeqCst), estado.foto_con_revs(None, true)["_revs"][NS].clone());
        for _ in 0..50 {
            nav.hueco(&h).unwrap();
        }
        assert_eq!((motor.colocadas.load(SeqCst), estado.foto_con_revs(None, true)["_revs"][NS].clone()), (colocadas, rev));
        nav.elegir(&json!({ "id": 1 })).unwrap();
        assert_eq!(nav.delante().map(|d| d.0), Some(1));
        assert_eq!(motor.colocadas.load(SeqCst), colocadas + 1);
        assert_eq!(nav.elegir(&json!({ "id": 9 })).unwrap_err().0.as_u16(), 404);
        nav.ir(&json!({ "id": 1, "url": "https://example.net/" })).unwrap();
        nav.mover(&json!({ "id": 1 }), Paso::Atras).unwrap();
        // Cerrar la de delante deja delante la de al lado.
        nav.cerrar(&json!({ "id": 1 })).unwrap();
        assert_eq!(nav.delante().map(|d| d.0), Some(2));
        nav.cerrar(&json!({ "id": 2 })).unwrap();
        assert_eq!((nav.delante(), estado.leer(NS)["activa"].clone()), (None, Value::Null));
        let pasos: Vec<(u64, Paso)> = std::mem::take(&mut *bloquear(&motor.pasos));
        assert_eq!(pasos, [
            (1, Paso::Abrir(url("https://example.org/"))),
            (2, Paso::Abrir(url("https://example.com/"))),
            (1, Paso::Ir(url("https://example.net/"))),
            (1, Paso::Atras),
            (1, Paso::Cerrar),
            (2, Paso::Cerrar),
        ]);
        // Un hueco sin área, o el navegador oculto: no se ve nada.
        nav.abrir(&json!({ "url": "https://example.org" })).unwrap();
        assert!(nav.delante().is_some());
        nav.mostrar(&json!({ "visible": false })).unwrap();
        assert_eq!(nav.delante(), None);
        nav.mostrar(&json!({ "visible": true })).unwrap();
        nav.hueco(&json!({ "x": 0, "y": 0, "ancho": 0, "alto": 0 })).unwrap();
        assert_eq!(nav.delante(), None);
    }

    #[test]
    fn la_app_pone_al_dia_cada_pestana_y_solo_se_publica_lo_que_cambia() {
        let (nav, estado, _) = con_motor();
        nav.abrir(&json!({ "url": "https://example.org" })).unwrap();
        let mut cambios = estado.suscribir();
        nav.pestana(1, |p| {
            p.titulo = "Example Domain".into();
            p.cargando = false;
            p.atras = true;
        });
        let c = cambios.try_recv().unwrap();
        assert!(c.de_ventana);
        assert_eq!(c.estado["pestanas"][0], json!({ "id": 1, "url": "https://example.org/", "titulo": "Example Domain", "cargando": false, "atras": true, "adelante": false }));
        nav.pestana(1, |p| p.titulo = "Example Domain".into());
        nav.pestana(7, |p| p.titulo = "otra".into());
        assert!(cambios.try_recv().is_err());
        nav.quitar(1);
        assert_eq!(estado.leer(NS)["pestanas"], json!([]));
    }
}
