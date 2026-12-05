//! Las sesiones (`server/core/sessions.js`): una cookie por navegador con la función elegida y quién entró. Fuera del
//! equipo principal, una función con PIN pide el nombre y el PIN de esa persona, una vez; el equipo principal entra sin
//! PIN como el primer administrador. Cinco PIN equivocados bloquean esa IP un minuto y ese nombre 15.
use crate::{
    ahora_ms, almacen::Almacen, azar_hex, bloquear,
    funciones::{self, Funcion},
    http::{Ctx, HttpError},
    usuarios::{coincide, pin_valido, Usuario, Usuarios},
};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path, sync::Mutex};

const COOKIE: &str = "manna_sid";
const MAX_FALLOS: u32 = 5;
const BLOQUEO_IP_MS: u64 = 60_000;
const BLOQUEO_NOMBRE_MS: u64 = 15 * 60_000;
// Cada dispositivo que entra deja una sesión: al pasarse se olvidan las más viejas.
const MAX_SESIONES: usize = 500;
const PIN_MAL: &str = "PIN incorrecto.";

#[derive(Clone, Debug)]
pub struct Sesion {
    pub id: String,
    pub funcion: &'static Funcion,
    pub usuario: Option<Usuario>,
    pub admin: bool,
}

impl Sesion {
    pub fn puede(&self, permiso: &str) -> bool {
        funciones::puede(self.funcion.id, self.admin, permiso)
    }
}

struct Fallo {
    cuenta: u32,
    hasta: u64,
}

pub struct Sesiones {
    lista: Almacen,
    pub usuarios: Usuarios,
    fallos: Mutex<HashMap<String, Fallo>>,
    // Los PIN se comprueban de uno en uno, como en Manna web: si no, cien intentos a la vez se saltarían el bloqueo.
    turno_pin: tokio::sync::Mutex<()>,
}

/// Si esa persona puede usar esa función (la misma regla al entrar y en cada petición).
fn permitida(usuario: &Usuario, funcion: &str) -> bool {
    funcion == "proyeccion" || usuario.funciones.iter().any(|f| f == funcion)
}

fn lista(v: &mut Value) -> &mut Map<String, Value> {
    let l = &mut v["list"];
    if !l.is_object() {
        *l = json!({});
    }
    match l {
        Value::Object(l) => l,
        _ => unreachable!("se acaba de poner un objeto"),
    }
}

/// El valor de una cookie de la cabecera `Cookie`.
pub fn galleta<'a>(cabecera: &'a str, nombre: &str) -> Option<&'a str> {
    cabecera.split(';').find_map(|c| c.trim_start().strip_prefix(nombre)?.strip_prefix('='))
}

/// El identificador de sesión: las letras hexadecimales del comienzo de `manna_sid`, como la expresión de Manna web.
fn id_de(cabecera: &str) -> Option<&str> {
    cabecera.split(';').find_map(|c| {
        let v = c.trim_start().strip_prefix(COOKIE)?.strip_prefix('=')?;
        let largo = v.find(|c: char| !matches!(c, 'a'..='f' | '0'..='9')).unwrap_or(v.len());
        (largo > 0).then(|| &v[..largo])
    })
}

fn espera(ms: u64) -> String {
    if ms > 90_000 { format!("{} minutos", ms.div_ceil(60_000)) } else { format!("{} segundos", ms.div_ceil(1000)) }
}

impl Sesiones {
    pub fn abrir(datos: &Path) -> Sesiones {
        Sesiones {
            lista: Almacen::abrir(datos, "sesiones", json!({ "list": {} })),
            usuarios: Usuarios::abrir(datos),
            fallos: Mutex::default(),
            turno_pin: tokio::sync::Mutex::new(()),
        }
    }

    pub fn vaciar(&self) {
        self.lista.vaciar();
        self.usuarios.vaciar();
    }

    pub fn de_cookie(&self, cabecera: &str) -> Option<Sesion> {
        self.de_id(id_de(cabecera)?)
    }

    pub fn de_id(&self, id: &str) -> Option<Sesion> {
        let (funcion, usuario) = self.lista.con(|v| {
            let s = lista(v).get(id)?;
            Some((s["role"].as_str()?.to_owned(), s["user"].as_str().filter(|u| !u.is_empty()).map(String::from)))
        })?;
        // Una función que ya no existe (Control del orden): hay que entrar de nuevo.
        let funcion = funciones::buscar(&funcion)?;
        let usuario = match usuario {
            None => None,
            Some(uid) => match self.usuarios.obtener(&uid) {
                Some(u) if permitida(&u, funcion.id) => Some(u),
                // Un usuario que se quitó, o que ya no tiene esa función, ya no tiene sesión.
                otro => {
                    let por_que = otro.map_or("su usuario ya no está".into(), |u| format!("{} ya no tiene esa función", u.nombre));
                    println!("Se cerró una sesión de «{}»: {por_que}.", funcion.id);
                    let _ = self.lista.cambiar(|v| Ok::<_, HttpError>(lista(v).shift_remove(id)));
                    return None;
                }
            },
        };
        let admin = usuario.as_ref().is_some_and(|u| u.admin);
        Some(Sesion { id: id.into(), funcion, usuario, admin })
    }

    /// `POST /api/session`: devuelve la cookie y lo que ve la interfaz.
    pub async fn entrar(&self, ctx: &Ctx, cuerpo: &Value) -> Result<(String, Value), HttpError> {
        let funcion = cuerpo["role"].as_str().and_then(funciones::buscar).ok_or_else(|| {
            HttpError::new(400, "Manna no reconoce esa función. Si acabas de actualizarlo, ciérralo y vuelve a abrirlo.")
        })?;
        let usuario = if ctx.local {
            Some(self.usuarios.primer_admin().ok_or_else(|| HttpError::interno("no hay ningún administrador"))?)
        } else if funcion.requiere_pin || ctx.internet {
            let u = cuerpo["user"].as_str().and_then(|id| self.usuarios.obtener(id)).ok_or_else(|| HttpError::new(400, "Elige tu nombre en la lista."))?;
            if !permitida(&u, funcion.id) {
                return Err(HttpError::new(403, format!("{} no puede usar «{}». Se lo da el administrador, en Ajustes → Usuarios.", u.nombre, funcion.nombre)));
            }
            // Quien ya entró con su PIN cambia de función sin volver a escribirlo.
            if ctx.sesion.as_ref().and_then(|s| s.usuario.as_ref()).map(|s| &s.id) != Some(&u.id) {
                self.comprobar_pin(&u, cuerpo["pin"].as_str().unwrap_or(""), &ctx.ip, ctx.internet).await?;
            }
            Some(u)
        } else {
            None
        };
        let id = azar_hex(24);
        let _ = self.lista.cambiar(|v| {
            let l = lista(v);
            if let Some(s) = &ctx.sesion {
                l.shift_remove(&s.id);
            }
            l.insert(id.clone(), json!({ "role": funcion.id, "user": usuario.as_ref().map(|u| &u.id), "created": ahora_ms() }));
            if l.len() > MAX_SESIONES {
                // Primero se olvidan las que no tienen usuario: así nadie expulsa a quien entró con su PIN abriendo cientos.
                let mut ids: Vec<(bool, u64, String)> = l.iter().map(|(k, s)| (s["user"].as_str().is_some(), s["created"].as_u64().unwrap_or(0), k.clone())).collect();
                ids.sort_by_key(|(con_usuario, creada, _)| (*con_usuario, *creada));
                for (_, _, viejo) in ids.iter().take(ids.len() - MAX_SESIONES) {
                    l.shift_remove(viejo);
                }
            }
            Ok::<_, HttpError>(())
        });
        // Por https (un túnel o un proxy), la cookie solo viaja cifrada.
        let segura = if ctx.https { "; Secure" } else { "" };
        let cookie = format!("{COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000{segura}");
        let usuario = usuario.map(|u| json!({ "id": u.id, "name": u.nombre, "admin": u.admin }));
        Ok((cookie, json!({ "role": funcion.id, "permissions": funcion.permisos, "user": usuario })))
    }

    async fn comprobar_pin(&self, u: &Usuario, pin: &str, ip: &str, internet: bool) -> Result<(), HttpError> {
        let _turno = self.turno_pin.lock().await;
        // Los fallos desde internet se cuentan aparte: desde fuera no se puede dejar sin entrar a nadie de la iglesia.
        let clave = format!("u:{}{}", u.id, if internet { ":internet" } else { "" });
        let clave_ip = format!("ip:{ip}");
        self.bloqueado(&clave, true)?;
        self.bloqueado(&clave_ip, false)?;
        let (sello, pin) = (self.usuarios.sello(&u.id), pin.to_owned());
        // scrypt tarda: en un hilo aparte, para no frenar a las demás peticiones.
        let bien = tokio::task::spawn_blocking(move || pin_valido(&pin) && sello.is_some_and(|s| coincide(&pin, &s))).await.unwrap_or(false);
        if bien {
            let mut f = bloquear(&self.fallos);
            f.remove(&clave);
            f.remove(&clave_ip);
            return Ok(());
        }
        self.fallo(&clave_ip, BLOQUEO_IP_MS);
        let quedan = self.fallo(&clave, BLOQUEO_NOMBRE_MS);
        Err(HttpError::new(401, match quedan {
            0 => format!("{PIN_MAL} Este nombre quedó bloqueado 15 minutos: el administrador lo destraba cambiándole el PIN."),
            1 => format!("{PIN_MAL} Te queda 1 intento."),
            2 => format!("{PIN_MAL} Te quedan 2 intentos."),
            _ => PIN_MAL.into(),
        }))
    }

    fn bloqueado(&self, clave: &str, nombre: bool) -> Result<(), HttpError> {
        let ahora = ahora_ms();
        match bloquear(&self.fallos).get(clave) {
            Some(f) if f.hasta > ahora => Err(HttpError::new(429, if nombre {
                format!("Este nombre quedó bloqueado por demasiados intentos: espera {} o pídele al administrador que te cambie el PIN.", espera(f.hasta - ahora))
            } else {
                format!("Demasiados intentos. Espera {}.", espera(f.hasta - ahora))
            })),
            _ => Ok(()),
        }
    }

    /// Apunta un fallo y dice cuántos intentos quedan (0: acaba de bloquearse).
    fn fallo(&self, clave: &str, ms: u64) -> u32 {
        let mut f = bloquear(&self.fallos);
        let cuenta = f.get(clave).map_or(0, |x| x.cuenta) + 1;
        let bloquea = cuenta >= MAX_FALLOS;
        f.insert(clave.into(), Fallo { cuenta: if bloquea { 0 } else { cuenta }, hasta: if bloquea { ahora_ms() + ms } else { 0 } });
        MAX_FALLOS.saturating_sub(cuenta)
    }

    /// Cierra las sesiones de alguien, menos la de quien lo pide (`conservar`).
    pub fn cerrar_usuario(&self, id: &str, conservar: Option<&str>) {
        let _ = self.lista.cambiar(|v| {
            lista(v).retain(|sid, s| s["user"].as_str() != Some(id) || Some(sid.as_str()) == conservar);
            Ok::<_, HttpError>(())
        });
    }

    /// Cambiarle el PIN a alguien lo destraba.
    pub fn destrabar(&self, id: &str) {
        let mut f = bloquear(&self.fallos);
        f.remove(&format!("u:{id}"));
        f.remove(&format!("u:{id}:internet"));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ctx_de_la_red(ip: &str) -> Ctx {
        Ctx { local: false, internet: false, ip: ip.into(), sesion: None, ventana: false, https: false }
    }

    #[test]
    fn cookies() {
        assert_eq!(id_de("a=1; manna_sid=ab12zz; manna-arranque=x"), Some("ab12"));
        assert_eq!(id_de("manna_sid=; manna_sid=ff"), Some("ff"));
        assert_eq!(id_de("otra_manna_sid=ab"), None);
        assert_eq!(galleta("manna_sid=ab;  manna-arranque=clave", "manna-arranque"), Some("clave"));
        assert_eq!(espera(60_000), "60 segundos");
        assert_eq!(espera(15 * 60_000), "15 minutos");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cinco_pin_equivocados_bloquean_el_nombre_y_la_ip() {
        let dir = std::env::temp_dir().join(format!("manna-sesiones-{}", azar_hex(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let s = Sesiones::abrir(&dir);
        let u = s.usuarios.crear(&json!("Mateo"), "5678", &json!(["alabanza"]), false).unwrap();
        let cuerpo = |pin: &str| json!({ "role": "alabanza", "user": u.id, "pin": pin });
        let red = ctx_de_la_red("192.168.1.20");
        let mut avisos = vec![];
        for _ in 0..5 {
            let e = s.entrar(&red, &cuerpo("0000")).await.unwrap_err();
            assert_eq!(e.0, 401);
            avisos.push(e.1);
        }
        assert_eq!(avisos, [
            "PIN incorrecto.",
            "PIN incorrecto.",
            "PIN incorrecto. Te quedan 2 intentos.",
            "PIN incorrecto. Te queda 1 intento.",
            "PIN incorrecto. Este nombre quedó bloqueado 15 minutos: el administrador lo destraba cambiándole el PIN.",
        ]);
        // Bloqueado, ni con el PIN bueno ni desde otra IP.
        let e = s.entrar(&ctx_de_la_red("192.168.1.21"), &cuerpo("5678")).await.unwrap_err();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (429, "Este nombre quedó bloqueado por demasiados intentos: espera 15 minutos o pídele al administrador que te cambie el PIN."));
        // Destrabado, la IP de los fallos sigue un minuto bloqueada; otra IP entra.
        s.destrabar(&u.id);
        let e = s.entrar(&red, &cuerpo("5678")).await.unwrap_err();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (429, "Demasiados intentos. Espera 60 segundos."));
        let (cookie, cuerpo_ok) = s.entrar(&ctx_de_la_red("192.168.1.21"), &cuerpo("5678")).await.unwrap();
        assert_eq!(cuerpo_ok["user"]["id"], json!(u.id));
        let sesion = s.de_cookie(&cookie).unwrap();
        assert!(sesion.puede("order.edit") && !sesion.puede("users.manage"));
        // Cambiarle el PIN cierra sus sesiones.
        s.cerrar_usuario(&u.id, None);
        assert!(s.de_cookie(&cookie).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
