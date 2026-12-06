//! El estado compartido, por espacios (`server/core/store.js`). Cada cambio se avisa al tiempo real, que lo manda a
//! todos los dispositivos. Un espacio personal (`registrar_personal`) no es igual para todos: su vista dice lo que
//! recibe cada sesión, en el tiempo real y en `GET /api/state`. Uno de la ventana (`registrar_de_ventana`) solo le llega
//! a la ventana principal (sección 4 del plan: lo del equipo no va a los celulares).
use crate::{bloquear, sesiones::Sesion};
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

pub type Vista = Arc<dyn Fn(&Value, Option<&Sesion>) -> Value + Send + Sync>;

/// Un espacio que cambió. `datos` es el `{ ns, state, rev }` ya escrito, salvo en un espacio personal.
pub struct Cambio {
    pub ns: String,
    pub rev: u64,
    pub estado: Value,
    pub datos: Option<String>,
    /// Solo para la ventana principal.
    pub de_ventana: bool,
}

#[derive(Clone)]
pub struct Estado(Arc<Interior>);

#[derive(Default)]
struct Datos {
    espacios: Map<String, Value>,
    revs: HashMap<String, u64>,
}

struct Interior {
    datos: Mutex<Datos>,
    vistas: Mutex<HashMap<String, Vista>>,
    de_ventana: Mutex<HashSet<String>>,
    cambios: broadcast::Sender<Arc<Cambio>>,
}

impl Default for Estado {
    fn default() -> Self {
        // Una conexión que se queda atrás más de esto recibe otra vez el estado entero (tiempo_real.rs).
        let (cambios, _) = broadcast::channel(256);
        Estado(Arc::new(Interior { datos: Mutex::default(), vistas: Mutex::default(), de_ventana: Mutex::default(), cambios }))
    }
}

impl Estado {
    pub fn registrar(&self, ns: &str, inicial: Value) {
        let mut datos = bloquear(&self.0.datos);
        datos.espacios.insert(ns.into(), inicial);
        datos.revs.entry(ns.into()).or_insert(0);
    }

    pub fn registrar_personal(&self, ns: &str, inicial: Value, vista: impl Fn(&Value, Option<&Sesion>) -> Value + Send + Sync + 'static) {
        bloquear(&self.0.vistas).insert(ns.into(), Arc::new(vista));
        self.registrar(ns, inicial);
    }

    pub fn registrar_de_ventana(&self, ns: &str, inicial: Value) {
        bloquear(&self.0.de_ventana).insert(ns.into());
        self.registrar(ns, inicial);
    }

    fn se_ve(&self, ns: &str, ventana: bool) -> bool {
        ventana || !bloquear(&self.0.de_ventana).contains(ns)
    }

    pub fn leer(&self, ns: &str) -> Value {
        bloquear(&self.0.datos).espacios.get(ns).cloned().unwrap_or(Value::Null)
    }

    /// `store.set(ns, patch)`: junta `parche` con lo que había (lo de primer nivel) y lo avisa.
    pub fn poner(&self, ns: &str, parche: Value) {
        let (personal, de_ventana) = (self.personal(ns), !self.se_ve(ns, false));
        // Se avisa con el candado puesto: así los cambios y sus revisiones llegan en el orden en que pasaron.
        let mut guard = bloquear(&self.0.datos);
        let actual = guard.espacios.entry(ns).or_insert_with(|| json!({}));
        match (&mut *actual, parche) {
            (Value::Object(a), Value::Object(p)) => a.extend(p),
            (otro, p) => *otro = p,
        }
        let estado = actual.clone();
        let rev = guard.revs.entry(ns.into()).or_insert(0);
        *rev += 1;
        let rev = *rev;
        let datos = (!personal).then(|| json!({ "ns": ns, "state": estado, "rev": rev }).to_string());
        let _ = self.0.cambios.send(Arc::new(Cambio { ns: ns.into(), rev, estado, datos, de_ventana }));
    }

    pub fn personal(&self, ns: &str) -> bool {
        bloquear(&self.0.vistas).contains_key(ns)
    }

    pub fn vista(&self, ns: &str, estado: &Value, sesion: Option<&Sesion>) -> Value {
        let vista = bloquear(&self.0.vistas).get(ns).cloned();
        vista.map_or_else(|| estado.clone(), |v| v(estado, sesion))
    }

    /// Todo, como lo ve esa sesión (`snapshotFor`); lo de la ventana, solo si es ella.
    pub fn foto(&self, sesion: Option<&Sesion>, ventana: bool) -> Value {
        let espacios = bloquear(&self.0.datos).espacios.clone();
        Value::Object(espacios.into_iter().filter(|(ns, _)| self.se_ve(ns, ventana)).map(|(ns, v)| { let visto = self.vista(&ns, &v, sesion); (ns, visto) }).collect())
    }

    /// Igual que `foto`, más `_revs` con la revisión de cada espacio tomada en el mismo instante.
    pub fn foto_con_revs(&self, sesion: Option<&Sesion>, ventana: bool) -> Value {
        let (espacios, revs) = {
            let guard = bloquear(&self.0.datos);
            (guard.espacios.clone(), guard.revs.clone())
        };
        let mut objeto: Map<String, Value> = espacios
            .into_iter()
            .filter(|(ns, _)| self.se_ve(ns, ventana))
            .map(|(ns, v)| { let visto = self.vista(&ns, &v, sesion); (ns, visto) })
            .collect();
        let revs: Map<String, Value> = objeto
            .keys()
            .map(|ns| (ns.clone(), json!(revs.get(ns).copied().unwrap_or(0))))
            .collect();
        objeto.insert("_revs".into(), Value::Object(revs));
        Value::Object(objeto)
    }

    pub fn suscribir(&self) -> broadcast::Receiver<Arc<Cambio>> {
        self.0.cambios.subscribe()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn poner_junta_y_avisa_en_orden() {
        let e = Estado::default();
        e.registrar("texts", json!({ "list": [], "a": 1 }));
        e.registrar_personal("orders", json!({ "list": [1, 2] }), |v, s| json!({ "list": v["list"], "mia": s.is_some() }));
        let mut rx = e.suscribir();
        e.poner("texts", json!({ "b": 2, "list": [3] }));
        e.poner("orders", json!({ "list": [] }));
        let c = rx.try_recv().unwrap();
        assert_eq!(c.rev, 1);
        assert_eq!(c.datos.as_deref(), Some(r#"{"ns":"texts","state":{"list":[3],"a":1,"b":2},"rev":1}"#));
        let c = rx.try_recv().unwrap();
        assert_eq!(c.rev, 1);
        assert!(c.datos.is_none());
        assert_eq!(e.foto(None, false), json!({ "texts": { "list": [3], "a": 1, "b": 2 }, "orders": { "list": [], "mia": false } }));
    }

    #[test]
    fn lo_de_la_ventana_solo_lo_ve_ella() {
        let e = Estado::default();
        e.registrar("texts", json!({ "a": 1 }));
        e.registrar_de_ventana("navegador", json!({ "pestanas": [] }));
        let mut rx = e.suscribir();
        e.poner("navegador", json!({ "visible": true }));
        let c = rx.try_recv().unwrap();
        assert!(c.de_ventana && c.datos.is_some());
        assert_eq!(e.foto(None, false), json!({ "texts": { "a": 1 } }));
        assert_eq!(e.foto_con_revs(None, false)["_revs"], json!({ "texts": 0 }));
        assert_eq!(e.foto(None, true)["navegador"], json!({ "pestanas": [], "visible": true }));
    }

    #[test]
    fn revision_sube_y_viaja_en_foto_con_revs() {
        let e = Estado::default();
        e.registrar("a", json!({ "n": 0 }));
        e.registrar("b", json!({ "n": 0 }));
        assert_eq!(e.foto_con_revs(None, false)["_revs"], json!({ "a": 0, "b": 0 }));
        assert!(e.foto(None, false).get("_revs").is_none());
        let mut rx = e.suscribir();
        e.poner("a", json!({ "n": 1 }));
        e.poner("a", json!({ "n": 2 }));
        let c1 = rx.try_recv().unwrap();
        let c2 = rx.try_recv().unwrap();
        assert_eq!(c1.rev, 1);
        assert_eq!(c1.datos.as_deref(), Some(r#"{"ns":"a","state":{"n":1},"rev":1}"#));
        assert_eq!(c2.rev, 2);
        assert_eq!(c2.datos.as_deref(), Some(r#"{"ns":"a","state":{"n":2},"rev":2}"#));
        assert_eq!(e.foto_con_revs(None, false), json!({ "a": { "n": 2 }, "b": { "n": 0 }, "_revs": { "a": 2, "b": 0 } }));
    }
}
