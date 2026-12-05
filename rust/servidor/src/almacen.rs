//! El almacén: un JSON por módulo en la carpeta de datos (`app.storage` de Manna web, `server/core/storage.js`),
//! sobre `manna_datos::Archivo`. Se trabaja con el `Value` entero para no perder los campos que Manna rust no conoce.
use crate::bloquear;
use manna_datos::Archivo;
use serde_json::Value;
use std::{path::Path, sync::Mutex};

pub struct Almacen {
    nombre: String,
    archivo: Archivo,
    valor: Mutex<Value>,
}

impl Almacen {
    pub fn abrir(datos: &Path, nombre: &str, defecto: Value) -> Almacen {
        let archivo = Archivo::abrir(datos, nombre, defecto.clone());
        let valor = con_defecto(defecto, archivo.leer());
        Almacen { nombre: nombre.into(), archivo, valor: Mutex::new(valor) }
    }

    /// Lee o cambia sin guardar.
    pub fn con<R>(&self, f: impl FnOnce(&mut Value) -> R) -> R {
        f(&mut bloquear(&self.valor))
    }

    /// Cambia y guarda, solo si `f` no devuelve error.
    pub fn cambiar<R, E>(&self, f: impl FnOnce(&mut Value) -> Result<R, E>) -> Result<R, E> {
        let mut valor = bloquear(&self.valor);
        let r = f(&mut valor)?;
        // Como en Manna web, un disco que no deja escribir no tumba la orden: se apunta (el reintento es de Archivo).
        if let Err(e) = self.archivo.guardar(valor.clone()) {
            eprintln!("No se pudo guardar {}.json: {e}", self.nombre);
        }
        Ok(r)
    }

    pub fn vaciar(&self) {
        if let Err(e) = self.archivo.vaciar() {
            eprintln!("No se pudo guardar {}.json al cerrar: {e}", self.nombre);
        }
    }
}

/// `{ ...porDefecto, ...leído }` de Manna web: las claves por defecto van primero y lo leído las pisa en su sitio.
fn con_defecto(defecto: Value, leido: Value) -> Value {
    match (defecto, leido) {
        (Value::Object(mut d), Value::Object(l)) => {
            d.extend(l);
            Value::Object(d)
        }
        (Value::Object(d), _) => Value::Object(d),
        (_, l) => l,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn lo_leido_pisa_al_defecto_sin_cambiar_el_orden_de_node() {
        let v = con_defecto(json!({ "list": [], "a": 1 }), json!({ "b": 2, "list": [3] }));
        assert_eq!(v.to_string(), r#"{"list":[3],"a":1,"b":2}"#);
        assert_eq!(con_defecto(json!({ "list": {} }), json!([1])), json!({ "list": {} }));
    }
}
