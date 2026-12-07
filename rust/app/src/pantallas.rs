//! Las pantallas y la ventana de proyección (sección 7 de `docs/plan-escritorio-rust.md`; en Manna web,
//! `server/modules/projection/display.js` y `ventana.js`). La app publica en `projection.display` las pantallas
//! (`screens`), `hasSecond` y `open`, y abre o cierra `/proyeccion` en la segunda según `on`. Tauri no avisa de que
//! se conecte o se quite una pantalla: se mira cada 2 s, y al instante cuando cambia `on` (Encender y Apagar).
//! Si otro Manna (rust o web) del mismo equipo ya usa la pantalla externa, esta no la abre (`busy`) y lo reintenta en
//! cada vuelta hasta que el otro la suelte (`manna_servidor::pantalla_externa`).
use manna_servidor::{estado::Estado, pantalla_externa::PantallaExterna, App};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tokio::sync::broadcast::error::RecvError;

const VENTANA: &str = "proyeccion";

// Las pantallas de la última vuelta, para notar que cambiaron.
static ULTIMAS: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

fn bloquear<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Una pantalla en píxeles físicos, con cualquier escala (en Windows, 125 % o 150 %).
#[derive(Clone, Debug, PartialEq)]
struct Pantalla {
    id: String,
    x: i32,
    y: i32,
    ancho: u32,
    alto: u32,
    principal: bool,
    /// La de esta pantalla. En Mac, `x` e `y` vienen multiplicadas por ella (tao): con escalas distintas no se suman.
    escala: f64,
}

impl Pantalla {
    fn json(&self) -> Value {
        json!({ "id": self.id, "x": self.x, "y": self.y, "width": self.ancho, "height": self.alto, "primary": self.principal })
    }
}

/// El identificador no cambia al mover una pantalla de sitio: nombre y tamaño; si dos son iguales, el orden.
fn identificar(nombre: &str, ancho: u32, alto: u32, vistos: &mut Vec<String>) -> String {
    let base = format!("{nombre}@{ancho}x{alto}");
    let iguales = vistos.iter().filter(|v| **v == base).count();
    vistos.push(base.clone());
    if iguales == 0 { base } else { format!("{base}#{}", iguales + 1) }
}

fn listar(app: &AppHandle) -> tauri::Result<Vec<Pantalla>> {
    let principal = app.primary_monitor()?.map(|m| *m.position());
    let mut vistos = Vec::new();
    Ok(app
        .available_monitors()?
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let (p, t) = (m.position(), m.size());
            let id = identificar(m.name().map_or("", |n| n.as_str()), t.width, t.height, &mut vistos);
            // Sin pantalla principal conocida, la primera lo es: nunca se proyecta en la única que hay.
            Pantalla { id, x: p.x, y: p.y, ancho: t.width, alto: t.height, principal: principal.map_or(i == 0, |q| q == *p), escala: m.scale_factor() }
        })
        .collect())
}

/// La elegida en ajustes si existe y no es la principal; si no, la primera que no es la principal (como Manna web).
fn elegir<'a>(pantallas: &'a [Pantalla], preferida: Option<&str>) -> Option<&'a Pantalla> {
    let mut segundas = pantallas.iter().filter(|p| !p.principal);
    preferida.and_then(|id| segundas.clone().find(|p| p.id == id)).or_else(|| segundas.next())
}

enum Paso<'a> {
    Nada,
    Abrir(&'a Pantalla),
    Cerrar,
}

/// `objetivo`: donde debe estar abierta (nada si está apagada o no hay segunda pantalla); `abierta`: donde está.
/// Si cambia de pantalla se cierra y la vuelta siguiente la abre: Tauri puede tardar en soltar el nombre de la ventana.
fn decidir<'a>(objetivo: Option<&'a Pantalla>, abierta: Option<&str>) -> Paso<'a> {
    match (objetivo, abierta) {
        (Some(o), None) => Paso::Abrir(o),
        (None, Some(_)) => Paso::Cerrar,
        (Some(o), Some(a)) if o.id != a => Paso::Cerrar,
        _ => Paso::Nada,
    }
}

/// Cambia solo lo que cambió: sin eso, cada vuelta avisaría a todos los dispositivos.
// shortcut: leer y escribir `display` no es atómico; una orden Encender en esos microsegundos se pierde, a lo sumo 2 s hasta repetirla, y se pide de nuevo.
fn publicar(estado: &Estado, cambios: Value) {
    let mut display = estado.leer("projection")["display"].clone();
    let antes = display.clone();
    if let (Some(d), Value::Object(c)) = (display.as_object_mut(), cambios) {
        d.extend(c);
    }
    if display != antes {
        estado.poner("projection", json!({ "display": display }));
    }
}

struct Abierta {
    id: String,
    candado: PantallaExterna,
    /// Lo pone la app antes de cerrarla: así se distingue de quien la cierra a mano.
    propia: Arc<AtomicBool>,
}

impl Abierta {
    fn cerrar(self, app: &AppHandle) {
        self.propia.store(true, Ordering::Relaxed);
        crate::navegador::soltar_proyeccion(app);
        // La ventana, no `get_webview_window`: con una pestaña compartida dentro Tauri ya no la da como «ventana con vista».
        if let Some(v) = app.get_window(VENTANA) {
            let _ = v.destroy();
        }
        self.candado.soltar();
    }
}

/// En Mac cada pantalla da su posición en su propia escala: con una Retina (×2) y un televisor (×1) los «físicos» se
/// pisan, y `set_fullscreen_on_monitor` elegía la del Mac (2026-12-06, con el televisor por AirPlay). Se lleva la ventana
/// en lógicos a esa pantalla y se llena la pantalla en la que quedó.
#[cfg(target_os = "macos")]
fn a_pantalla_completa(ventana: &tauri::WebviewWindow, p: &Pantalla) -> tauri::Result<()> {
    let (x, y) = (f64::from(p.x) / p.escala, f64::from(p.y) / p.escala);
    ventana.set_position(tauri::LogicalPosition::new(x + 40.0, y + 40.0))?;
    ventana.set_fullscreen(true)
}

#[cfg(not(target_os = "macos"))]
fn a_pantalla_completa(ventana: &tauri::WebviewWindow, p: &Pantalla) -> tauri::Result<()> {
    ventana.set_fullscreen_on_monitor(PhysicalPosition::new(f64::from(p.x), f64::from(p.y)))
}

/// Se crea y después se lleva a su pantalla: pedir la pantalla completa al crearla falla en Windows (issue 11307).
fn abrir(app: &AppHandle, estado: &Estado, candado: &PantallaExterna, p: &Pantalla) -> tauri::Result<Abierta> {
    let url = Url::parse(&format!("http://127.0.0.1:{}/proyeccion", candado.puerto())).expect("dirección válida");
    let ventana = WebviewWindowBuilder::new(app, VENTANA, WebviewUrl::External(url)).title("Proyección").decorations(false).focused(false).build()?;
    let abierta = Abierta { id: p.id.clone(), candado: candado.clone(), propia: Arc::new(AtomicBool::new(false)) };
    let (propia, estado, candado) = (abierta.propia.clone(), estado.clone(), candado.clone());
    ventana.on_window_event(move |e| {
        // Cerrada a mano (Alt+F4): Manna la da por apagada, solo en memoria como en Manna web. Guardarlo la dejaría
        // apagada el domingo siguiente, porque al apagar el equipo también se cierra (N2-1-6).
        if matches!(e, WindowEvent::Destroyed) && !propia.load(Ordering::Relaxed) {
            publicar(&estado, json!({ "on": false, "open": false }));
            // Con `propia` la suelta `cerrar`: soltar aquí, tarde, borraría el candado de la ventana que se abra después.
            candado.soltar();
        }
    });
    // Solo en la prueba sin segunda pantalla (ver `en_ventana_de_prueba`): una ventana de 1280 × 720 sobre la principal.
    let puesta = if p.principal {
        ventana.set_size(PhysicalSize::new(1280, 720)).and_then(|()| ventana.set_position(PhysicalPosition::new(p.x + 40, p.y + 40)))
    } else {
        a_pantalla_completa(&ventana, p)
    };
    if let Err(e) = puesta {
        abierta.cerrar(app);
        return Err(e);
    }
    Ok(abierta)
}

/// Solo para pruebas (`MANNA_PROYECCION_EN_VENTANA=1`): sin segunda pantalla, la proyección se abre en una ventana sobre la
/// principal, para medir sin proyector (pedido del dueño, 2026-12-05). En un culto nunca: la regla sigue siendo la segunda.
fn en_ventana_de_prueba() -> bool {
    std::env::var_os("MANNA_PROYECCION_EN_VENTANA").is_some_and(|v| !v.is_empty())
}

/// Una vuelta: mira las pantallas, abre o cierra la ventana y publica lo que ve. Devuelve el `on` que usó.
async fn reconciliar(app: &AppHandle, servidor: &App, candado: &PantallaExterna, abierta: &mut Option<Abierta>) -> tauri::Result<Option<bool>> {
    let pantallas = listar(app)?;
    // Cambió lo conectado o la resolución: en Mac la ventana principal no se reacomoda sola (quedaba corrida y más grande).
    let ahora: Vec<String> = pantallas.iter().map(|p| format!("{} {} {} {} {}", p.id, p.x, p.y, p.ancho, p.alto)).collect();
    if bloquear(&ULTIMAS).replace(ahora.clone()).is_some_and(|antes| antes != ahora) {
        crate::reajustar_principal(app);
    }
    let on = servidor.estado.leer("projection")["display"]["on"].as_bool();
    let bloqueado = !servidor.estado.leer("system")["blocked"].is_null();
    let preferida = servidor.ajustes.con(|v| v["projection"]["display"]["screen"].as_str().map(String::from));
    let segunda = elegir(&pantallas, preferida.as_deref()).or_else(|| pantallas.iter().find(|p| p.principal).filter(|_| en_ventana_de_prueba()));
    // Si alguien la cerró a mano, ya no hay ventana aunque aquí siga anotada.
    if app.get_window(VENTANA).is_none() {
        *abierta = None;
    }
    let objetivo = segunda.filter(|_| !bloqueado && on == Some(true));
    let mut busy = Value::Null;
    match decidir(objetivo, abierta.as_ref().map(|a| a.id.as_str())) {
        Paso::Abrir(p) => match candado.tomar().await {
            None => match abrir(app, &servidor.estado, candado, p) {
                Ok(a) => *abierta = Some(a),
                Err(e) => {
                    candado.soltar();
                    return Err(e);
                }
            },
            Some(otro) => busy = otro,
        },
        Paso::Cerrar => abierta.take().into_iter().for_each(|a| a.cerrar(app)),
        Paso::Nada => {}
    }
    publicar(&servidor.estado, json!({
        "screens": pantallas.iter().map(Pantalla::json).collect::<Vec<_>>(),
        "screen": segunda.map(|p| &p.id),
        "hasSecond": segunda.is_some(),
        "open": abierta.is_some(),
        "busy": busy,
    }));
    Ok(on)
}

fn sin_ventana() -> bool {
    std::env::var_os("MANNA_SIN_VENTANA").is_some_and(|v| !v.is_empty())
}

/// Al salir, y también antes de reiniciar: suelta el candado de la pantalla externa si es de este Manna.
pub fn soltar_candado(app: &AppHandle) {
    if let Some(candado) = app.try_state::<PantallaExterna>().filter(|_| !sin_ventana()) {
        candado.soltar();
    }
}

/// `MANNA_SIN_VENTANA=1`: no se mira nada ni se abre nada; `hasSecond` queda falso y Encender da 409.
pub fn vigilar(app: AppHandle, servidor: App, puerto: u16) {
    if sin_ventana() {
        return;
    }
    let candado = PantallaExterna::del_sistema(&servidor.id, puerto);
    app.manage(candado.clone());
    tauri::async_runtime::spawn(async move {
        let mut cambios = servidor.estado.suscribir();
        let mut cada_2_s = tokio::time::interval(Duration::from_secs(2));
        let (mut abierta, mut ultimo_on) = (None, None);
        loop {
            tokio::select! {
                _ = cada_2_s.tick() => {}
                c = cambios.recv() => match c {
                    Err(RecvError::Closed) => return,
                    // Solo Encender y Apagar: el resto de lo que cambia en la proyección no pide mirar las pantallas.
                    Ok(c) if c.ns != "projection" || c.estado["display"]["on"].as_bool() == ultimo_on => continue,
                    _ => {}
                },
            }
            match reconciliar(&app, &servidor, &candado, &mut abierta).await {
                Ok(on) => ultimo_on = on,
                Err(e) => eprintln!("No se pudo revisar la pantalla de proyección: {e}"),
            }
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(id: &str, principal: bool) -> Pantalla {
        Pantalla { id: id.into(), x: 0, y: 0, ancho: 1920, alto: 1080, principal, escala: 1.0 }
    }

    #[test]
    fn la_segunda_es_la_primera_que_no_es_la_principal_salvo_que_ajustes_elija_otra() {
        let una = [p("portatil", true)];
        assert_eq!(elegir(&una, None), None);
        // Nunca la principal, ni aunque ajustes la pida.
        assert_eq!(elegir(&una, Some("portatil")), None);
        // Nueva Vida: el portátil, una BenQ y una LG.
        let tres = [p("portatil", true), p("benq", false), p("lg", false)];
        assert_eq!(elegir(&tres, None).map(|s| &*s.id), Some("benq"));
        assert_eq!(elegir(&tres, Some("lg")).map(|s| &*s.id), Some("lg"));
        // La elegida ya no está conectada: se vuelve a la primera.
        assert_eq!(elegir(&tres, Some("tv")).map(|s| &*s.id), Some("benq"));
        assert_eq!(elegir(&tres, Some("portatil")).map(|s| &*s.id), Some("benq"));
    }

    #[test]
    fn dos_pantallas_iguales_tienen_identificadores_distintos_y_estables() {
        let mut vistos = vec![];
        let ids: Vec<_> = (0..3).map(|_| identificar("LG", 1920, 1080, &mut vistos)).collect();
        assert_eq!(ids, ["LG@1920x1080", "LG@1920x1080#2", "LG@1920x1080#3"]);
    }

    #[test]
    fn la_ventana_sigue_a_on_y_a_la_pantalla() {
        let (benq, lg) = (p("benq", false), p("lg", false));
        assert!(matches!(decidir(Some(&benq), None), Paso::Abrir(a) if a.id == "benq"));
        assert!(matches!(decidir(Some(&benq), Some("benq")), Paso::Nada));
        // Apagar, o se desconectó la pantalla: no hay objetivo.
        assert!(matches!(decidir(None, Some("benq")), Paso::Cerrar));
        assert!(matches!(decidir(None, None), Paso::Nada));
        // Ajustes eligió otra pantalla con la proyección abierta.
        assert!(matches!(decidir(Some(&lg), Some("benq")), Paso::Cerrar));
    }

    #[test]
    fn publicar_junta_con_display_y_solo_avisa_si_algo_cambio() {
        let e = Estado::default();
        e.registrar("projection", json!({ "mode": "clear", "display": { "supported": true, "hasSecond": false, "on": true, "open": false } }));
        let mut rx = e.suscribir();
        publicar(&e, json!({ "hasSecond": true, "open": true }));
        assert_eq!(e.leer("projection")["display"], json!({ "supported": true, "hasSecond": true, "on": true, "open": true }));
        assert!(rx.try_recv().is_ok());
        publicar(&e, json!({ "hasSecond": true }));
        assert!(rx.try_recv().is_err());
        // Cerrada a mano: apagada, sin tocar el resto de `projection`.
        publicar(&e, json!({ "on": false, "open": false }));
        let p = e.leer("projection");
        assert_eq!((p["mode"].as_str(), p["display"]["on"].as_bool(), p["display"]["open"].as_bool()), (Some("clear"), Some(false), Some(false)));
    }
}
