//! El estado compartido, por espacios (`server/core/store.js`). Cada cambio se avisa al tiempo real, que lo manda a
//! todos los dispositivos. Un espacio personal (`registrar_personal`) no es igual para todos: su vista dice lo que
//! recibe cada sesión, en el tiempo real y en `GET /api/state`.
use crate::{bloquear, sesiones::Sesion};
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;

pub type Vista = Arc<dyn Fn(&Value, Option<&Sesion>) -> Value + Send + Sync>;

/// Un espacio que cambió. `datos` es el `{ ns, state }` ya escrito, salvo en un espacio personal.
pub struct Cambio {
    pub ns: String,
    pub estado: Value,
    pub datos: Option<String>,
}

#[derive(Clone)]
pub struct Estado(Arc<Interior>);

struct Interior {
    espacios: Mutex<Map<String, Value>>,
    vistas: Mutex<HashMap<String, Vista>>,
    cambios: broadcast::Sender<Arc<Cambio>>,
}

impl Default for Estado {
    fn default() -> Self {
        // Una conexión que se queda atrás más de esto recibe otra vez el estado entero (tiempo_real.rs).
        let (cambios, _) = broadcast::channel(256);
        Estado(Arc::new(Interior { espacios: Mutex::default(), vistas: Mutex::default(), cambios }))
    }
}

impl Estado {
    pub fn registrar(&self, ns: &str, inicial: Value) {
        bloquear(&self.0.espacios).insert(ns.into(), inicial);
    }

    pub fn registrar_personal(&self, ns: &str, inicial: Value, vista: impl Fn(&Value, Option<&Sesion>) -> Value + Send + Sync + 'static) {
        bloquear(&self.0.vistas).insert(ns.into(), Arc::new(vista));
        self.registrar(ns, inicial);
    }

    pub fn leer(&self, ns: &str) -> Value {
        bloquear(&self.0.espacios).get(ns).cloned().unwrap_or(Value::Null)
    }

    /// `store.set(ns, patch)`: junta `parche` con lo que había (lo de primer nivel) y lo avisa.
    pub fn poner(&self, ns: &str, parche: Value) {
        let personal = self.personal(ns);
        // Se avisa con el candado puesto: así los cambios llegan a cada conexión en el orden en que pasaron.
        let mut espacios = bloquear(&self.0.espacios);
        let actual = espacios.entry(ns).or_insert_with(|| json!({}));
        match (&mut *actual, parche) {
            (Value::Object(a), Value::Object(p)) => a.extend(p),
            (otro, p) => *otro = p,
        }
        let estado = actual.clone();
        let datos = (!personal).then(|| json!({ "ns": ns, "state": estado }).to_string());
        let _ = self.0.cambios.send(Arc::new(Cambio { ns: ns.into(), estado, datos }));
    }

    pub fn personal(&self, ns: &str) -> bool {
        bloquear(&self.0.vistas).contains_key(ns)
    }

    pub fn vista(&self, ns: &str, estado: &Value, sesion: Option<&Sesion>) -> Value {
        let vista = bloquear(&self.0.vistas).get(ns).cloned();
        vista.map_or_else(|| estado.clone(), |v| v(estado, sesion))
    }

    /// Todo, como lo ve esa sesión (`snapshotFor`).
    pub fn foto(&self, sesion: Option<&Sesion>) -> Value {
        let espacios = bloquear(&self.0.espacios).clone();
        Value::Object(espacios.into_iter().map(|(ns, v)| { let visto = self.vista(&ns, &v, sesion); (ns, visto) }).collect())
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
        assert_eq!(c.datos.as_deref(), Some(r#"{"ns":"texts","state":{"list":[3],"a":1,"b":2}}"#));
        let c = rx.try_recv().unwrap();
        assert!(c.datos.is_none());
        assert_eq!(e.foto(None), json!({ "texts": { "list": [3], "a": 1, "b": 2 }, "orders": { "list": [], "mia": false } }));
    }
}
