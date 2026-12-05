//! Los usuarios (`server/core/users.js`): nombre, funciones, si es administrador y el PIN de 4 cifras guardado como
//! huella `scrypt` con su sal, nunca tal cual, en `usuarios.json`. Las fichas se escriben con el orden de campos de
//! Manna web: la huella de la lista que compara la nube depende de él.
use crate::{ahora_ms, almacen::Almacen, azar, azar_hex, http::HttpError, iguales, texto_js};
use serde_json::{json, Value};
use std::path::Path;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Las funciones que se le pueden dar a un usuario (`FUNCTIONS`).
pub const ASIGNABLES: [&str; 4] = ["control", "alabanza", "presentador", "orador-sencillo"];
const YA_NO_ESTA: &str = "Ese usuario ya no está.";
const PIN_MAL: &str = "El PIN debe tener 4 números.";
const UN_ADMIN: &str = "Tiene que quedar al menos un administrador.";

/// Lo que se ve de un usuario, sin el PIN.
#[derive(Clone, Debug)]
pub struct Usuario {
    pub id: String,
    pub nombre: String,
    pub admin: bool,
    pub funciones: Vec<String>,
}

impl Usuario {
    fn de(ficha: &Value) -> Option<Usuario> {
        let admin = ficha["admin"] == true;
        let funciones = if admin { todas() } else { textos(&ficha["functions"]) };
        Some(Usuario { id: ficha["id"].as_str()?.into(), nombre: ficha["name"].as_str().unwrap_or("").into(), admin, funciones })
    }

    /// Como en el espacio `users`: `{ id, name, admin, functions }`.
    pub fn vista(&self) -> Value {
        json!({ "id": self.id, "name": self.nombre, "admin": self.admin, "functions": self.funciones })
    }
}

pub struct Usuarios(Almacen);

impl Usuarios {
    pub fn abrir(datos: &Path) -> Usuarios {
        let almacen = Almacen::abrir(datos, "usuarios", json!({ "list": [] }));
        // Control del orden se quitó (decisión 69): quien solo la tenía queda sin función hasta que le den otra.
        almacen.con(|v| {
            for u in lista(v).iter_mut().filter(|u| u.is_object()) {
                u["functions"] = json!(textos(&u["functions"]).into_iter().filter(|f| ASIGNABLES.contains(&f.as_str())).collect::<Vec<_>>());
            }
        });
        if almacen.con(|v| lista(v).is_empty()) {
            let pin = format!("{:04}", u32::from_le_bytes(azar()) % 10_000);
            let ficha = json!({ "id": azar_hex(6), "name": "Administrador", "admin": true, "functions": todas(), "pin": sellar(&pin), "added": ahora_ms() });
            let _ = almacen.cambiar(|v| {
                lista(v).push(ficha);
                Ok::<_, HttpError>(())
            });
        }
        Usuarios(almacen)
    }

    pub fn vaciar(&self) {
        self.0.vaciar();
    }

    pub fn lista(&self) -> Vec<Usuario> {
        self.0.con(|v| lista(v).iter().filter_map(Usuario::de).collect())
    }

    pub fn obtener(&self, id: &str) -> Option<Usuario> {
        self.0.con(|v| buscar(lista(v), Some(id)).and_then(|i| Usuario::de(&lista(v)[i])))
    }

    /// El primero de los administradores: el que es el equipo principal, que entra sin PIN.
    pub fn primer_admin(&self) -> Option<Usuario> {
        self.lista().into_iter().find(|u| u.admin)
    }

    /// El sello del PIN (`{ salt, hash }`), para comprobarlo fuera del candado: `scrypt` tarda.
    pub fn sello(&self, id: &str) -> Option<Value> {
        self.0.con(|v| buscar(lista(v), Some(id)).map(|i| lista(v)[i]["pin"].clone()))
    }

    pub fn crear(&self, nombre: &Value, pin: &str, funciones: &Value, admin: bool) -> Result<Usuario, HttpError> {
        if !pin_valido(pin) {
            return Err(HttpError::new(400, PIN_MAL));
        }
        let sello = sellar(pin);
        self.0.cambiar(|v| {
            let l = lista(v);
            let nombre = nombre_libre(l, nombre, None)?;
            let funciones = if admin { todas() } else { elegidas(funciones)? };
            let ficha = json!({ "id": azar_hex(6), "name": nombre, "admin": admin, "functions": funciones, "pin": sello, "added": ahora_ms() });
            let usuario = Usuario::de(&ficha);
            l.push(ficha);
            usuario.ok_or_else(|| HttpError::interno("ficha de usuario sin id"))
        })
    }

    /// Cada campo que llega (aunque sea `null`) se cambia; el que falta, no.
    pub fn actualizar(&self, id: Option<&str>, nombre: Option<&Value>, funciones: Option<&Value>, admin: Option<&Value>) -> Result<(), HttpError> {
        self.0.cambiar(|v| {
            let l = lista(v);
            let i = buscar(l, id).ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
            let era_admin = l[i]["admin"] == true;
            let sera_admin = admin.map_or(era_admin, |a| *a == true);
            // Más estricto que Manna web, que solo miraba `admin: false`: con `null` también se quedaba sin administrador.
            if era_admin && !sera_admin && l.iter().filter(|u| u["admin"] == true).count() == 1 {
                return Err(HttpError::new(409, UN_ADMIN));
            }
            let nombre = nombre.map(|n| nombre_libre(l, n, id)).transpose()?;
            let funciones = match (funciones, admin) {
                (None, None) => None,
                _ if sera_admin => Some(todas()),
                (Some(f), _) if !f.is_null() => Some(elegidas(f)?),
                _ => Some(elegidas(&l[i]["functions"])?),
            };
            let u = &mut l[i];
            if let Some(n) = nombre {
                u["name"] = json!(n);
            }
            if admin.is_some() {
                u["admin"] = json!(sera_admin);
            }
            if let Some(f) = funciones {
                u["functions"] = json!(f);
            }
            Ok(())
        })
    }

    pub fn cambiar_pin(&self, id: Option<&str>, pin: &str) -> Result<(), HttpError> {
        if self.0.con(|v| buscar(lista(v), id).is_none()) {
            return Err(HttpError::new(404, YA_NO_ESTA));
        }
        if !pin_valido(pin) {
            return Err(HttpError::new(400, PIN_MAL));
        }
        let sello = sellar(pin);
        self.0.cambiar(|v| {
            let l = lista(v);
            let i = buscar(l, id).ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
            l[i]["pin"] = sello;
            Ok(())
        })
    }

    pub fn quitar(&self, id: Option<&str>) -> Result<(), HttpError> {
        self.0.cambiar(|v| {
            let l = lista(v);
            let i = buscar(l, id).ok_or_else(|| HttpError::new(404, YA_NO_ESTA))?;
            if l[i]["admin"] == true && l.iter().filter(|u| u["admin"] == true).count() == 1 {
                return Err(HttpError::new(409, UN_ADMIN));
            }
            l.remove(i);
            Ok(())
        })
    }
}

fn lista(v: &mut Value) -> &mut Vec<Value> {
    let l = &mut v["list"];
    if !l.is_array() {
        *l = json!([]);
    }
    match l {
        Value::Array(l) => l,
        _ => unreachable!("se acaba de poner una lista"),
    }
}

fn buscar(lista: &[Value], id: Option<&str>) -> Option<usize> {
    let id = id?;
    lista.iter().position(|u| u["id"].as_str() == Some(id))
}

fn todas() -> Vec<String> {
    ASIGNABLES.map(String::from).to_vec()
}

fn textos(v: &Value) -> Vec<String> {
    v.as_array().map_or_else(Vec::new, |l| l.iter().filter_map(|f| f.as_str().map(String::from)).collect())
}

fn elegidas(v: &Value) -> Result<Vec<String>, HttpError> {
    let pedidas = textos(v);
    let l: Vec<String> = ASIGNABLES.iter().filter(|f| pedidas.iter().any(|p| p == *f)).map(|f| f.to_string()).collect();
    if l.is_empty() {
        return Err(HttpError::new(400, "Elige al menos una función para ese usuario."));
    }
    Ok(l)
}

fn nombre_libre(lista: &[Value], nombre: &Value, salvo: Option<&str>) -> Result<String, HttpError> {
    let limpio = limpiar_nombre(nombre, 80);
    if limpio.is_empty() {
        return Err(HttpError::new(400, "Escribe el nombre del usuario."));
    }
    if lista.iter().any(|u| u["id"].as_str() != salvo && clave(u["name"].as_str().unwrap_or("")) == clave(&limpio)) {
        return Err(HttpError::new(409, format!("Ya hay un usuario que se llama «{limpio}».")));
    }
    Ok(limpio)
}

/// `cleanName` de Manna web: sin espacios de más y con un largo razonable (en unidades UTF-16, como `slice`).
pub fn limpiar_nombre(v: &Value, max: usize) -> String {
    let espacio = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    let unido = texto_js(v).split(espacio).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let mut largo = 0;
    unido.chars().take_while(|c| { largo += c.len_utf16(); largo <= max }).collect()
}

/// Dos nombres son el mismo sin contar tildes ni mayúsculas.
fn clave(nombre: &str) -> String {
    nombre.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

pub fn pin_valido(pin: &str) -> bool {
    pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit())
}

/// `{ salt, hash }`: la sal son 16 bytes al azar en hexadecimal y entra en `scrypt` como texto, igual que en Node.
pub fn sellar(pin: &str) -> Value {
    let sal = azar_hex(16);
    json!({ "salt": sal, "hash": huella(pin, &sal) })
}

pub fn huella(texto: &str, sal: &str) -> String {
    // Los valores por defecto de `crypto.scryptSync` de Node: N = 16384, r = 8, p = 1, 32 bytes.
    let parametros = scrypt::Params::new(14, 8, 1, 32).expect("parámetros fijos y válidos");
    let mut salida = [0u8; 32];
    scrypt::scrypt(texto.as_bytes(), sal.as_bytes(), &parametros, &mut salida).expect("32 bytes es un largo válido");
    salida.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn coincide(texto: &str, sello: &Value) -> bool {
    match (sello["salt"].as_str(), sello["hash"].as_str()) {
        (Some(sal), Some(hash)) => iguales(huella(texto, sal).as_bytes(), hash.to_ascii_lowercase().as_bytes()),
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_sello_del_pin_es_el_de_manna_web() {
        // crypto.scryptSync('1357', '00112233445566778899aabbccddeeff', 32).toString('hex'), calculado con Node.
        let de_node = "1884a015eab85ea4b6e6182f42f39ca225ed3445b89e512d4f43babc69e47b0b";
        assert_eq!(huella("1357", "00112233445566778899aabbccddeeff"), de_node);
        let sello = json!({ "salt": "00112233445566778899aabbccddeeff", "hash": de_node });
        assert!(coincide("1357", &sello));
        assert!(!coincide("1358", &sello));
        assert!(coincide("1357", &sellar("1357")));
    }

    #[test]
    fn nombres_y_pin_como_en_manna_web() {
        assert_eq!(limpiar_nombre(&json!("  Ana \t  María\u{feff} "), 80), "Ana María");
        assert_eq!(limpiar_nombre(&json!(null), 80), "");
        assert_eq!(limpiar_nombre(&json!(42), 80), "42");
        assert_eq!(limpiar_nombre(&json!("x".repeat(100)), 80).len(), 80);
        assert_eq!(clave("Lucía"), clave("lucia"));
        assert_ne!(clave("Lucía"), clave("Lucas"));
        assert!(pin_valido("0123") && !pin_valido("12a4") && !pin_valido("99") && !pin_valido("١٢٣٤"));
    }

    #[test]
    fn ficha_con_el_orden_de_campos_de_node() {
        let dir = std::env::temp_dir().join(format!("manna-usuarios-{}", azar_hex(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let usuarios = Usuarios::abrir(&dir);
        let admin = usuarios.primer_admin().unwrap();
        assert_eq!(admin.nombre, "Administrador");
        let u = usuarios.crear(&json!("Elena"), "2468", &json!(["alabanza", "otra"]), false).unwrap();
        assert_eq!(u.funciones, ["alabanza"]);
        usuarios.vaciar(); // el almacén agrupa las escrituras: se espera a que estén en disco
        let disco: Value = serde_json::from_slice(&std::fs::read(dir.join("usuarios.json")).unwrap()).unwrap();
        let claves: Vec<_> = disco["list"][1].as_object().unwrap().keys().cloned().collect();
        assert_eq!(claves, ["id", "name", "admin", "functions", "pin", "added"]);
        assert_eq!(disco["list"][1]["pin"].as_object().unwrap().keys().collect::<Vec<_>>(), ["salt", "hash"]);
        let sello = usuarios.sello(&u.id).unwrap();
        assert!(coincide("2468", &sello) && !coincide("2469", &sello));
        assert_eq!(usuarios.actualizar(Some(&admin.id), None, None, Some(&json!(null))).unwrap_err().1, UN_ADMIN);
        assert_eq!(usuarios.quitar(Some(&admin.id)).unwrap_err().1, UN_ADMIN);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
