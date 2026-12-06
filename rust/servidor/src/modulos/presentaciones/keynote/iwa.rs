//! El formato de Keynote desde 2013 (`server/modules/slides/iwa.js`): un `.zip` con `Index/*.iwa`, cada uno con mensajes
//! protobuf comprimidos con Snappy en un marco propio. Se lee sin esquema: quien lee sabe qué número de campo quiere.
//!
//! Un mensaje anidado que no se puede leer no corta quien lo pide (como en JavaScript, donde lanza): anota el fallo y
//! da un mensaje nulo, y el traductor lo comprueba al terminar cada diapositiva. Igual el tiempo límite.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::Arc,
    time::Instant,
};

const MAX_BYTES: usize = 512 * 1024 * 1024;
// Un archivo trucado no puede pedir más memoria que esto en campos sueltos (un campo pesa unos 32 bytes).
const MAX_CAMPOS: usize = 16_000_000;

#[derive(Default)]
struct Estado {
    fallo: Option<String>,
    limite: Option<Instant>,
}

thread_local! {
    static ESTADO: RefCell<Estado> = RefCell::new(Estado::default());
}

/// Fija el tiempo límite y limpia el fallo de este hilo mientras vive.
pub struct Guardia;

impl Guardia {
    pub fn nueva(limite: Instant) -> Self {
        ESTADO.with(|e| *e.borrow_mut() = Estado { fallo: None, limite: Some(limite) });
        Guardia
    }
}

impl Drop for Guardia {
    fn drop(&mut self) {
        ESTADO.with(|e| *e.borrow_mut() = Estado::default());
    }
}

/// Anota el primer fallo; lo demás sigue sin romper nada y el traductor lo recoge al final.
pub fn fallar(motivo: &str) {
    ESTADO.with(|e| {
        let mut e = e.borrow_mut();
        if e.fallo.is_none() {
            e.fallo = Some(motivo.to_string());
        }
    });
}

/// `true` si ya hay un fallo anotado o se pasó la hora límite (que cuenta como fallo).
pub fn vencido() -> bool {
    ESTADO.with(|e| {
        let mut e = e.borrow_mut();
        if e.fallo.is_none() && e.limite.is_some_and(|l| Instant::now() >= l) {
            e.fallo = Some("Tardó demasiado.".into());
        }
        e.fallo.is_some()
    })
}

pub fn fallo() -> Option<String> {
    ESTADO.with(|e| e.borrow().fallo.clone())
}

fn byte(b: &[u8], i: usize) -> u32 {
    b.get(i).copied().map_or(0, u32::from)
}

/// Snappy (el bloque, sin sus marcos): literales y copias de lo ya escrito.
pub fn snappy(buf: &[u8]) -> Result<Vec<u8>, String> {
    let mut p = 0usize;
    let mut largo = 0u64;
    let mut desplazar = 0u32;
    loop {
        if desplazar > 28 {
            return Err("Snappy: largo imposible.".into());
        }
        let b = byte(buf, p);
        p += 1;
        largo += u64::from(b & 0x7f) << desplazar;
        if b & 0x80 == 0 {
            break;
        }
        desplazar += 7;
    }
    let largo = usize::try_from(largo).unwrap_or(usize::MAX);
    if largo > MAX_BYTES {
        return Err("Snappy: demasiado grande.".into());
    }
    // Crece con lo que de verdad se escribe: el largo que dice la cabecera puede mentir.
    let mut fuera: Vec<u8> = Vec::new();
    let mut vueltas = 0u32;
    while p < buf.len() {
        vueltas = vueltas.wrapping_add(1);
        if vueltas.is_multiple_of(65_536) && vencido() {
            return Err("Tardó demasiado.".into());
        }
        let etiqueta = u32::from(buf[p]);
        p += 1;
        if etiqueta & 3 == 0 {
            let mut n = (etiqueta >> 2) as usize;
            if n >= 60 {
                let bytes = n - 59;
                if p + bytes > buf.len() {
                    return Err("Snappy: cortado.".into());
                }
                n = 0;
                for i in 0..bytes {
                    n += usize::from(buf[p + i]) << (8 * i);
                }
                p += bytes;
            }
            n += 1;
            if fuera.len() + n > largo || p + n > buf.len() {
                return Err("Snappy: cortado.".into());
            }
            fuera.extend_from_slice(&buf[p..p + n]);
            p += n;
        } else {
            let (n, desfase) = match etiqueta & 3 {
                1 => {
                    let d = (((etiqueta >> 5) << 8) | byte(buf, p)) as usize;
                    p += 1;
                    (((etiqueta >> 2) & 7) as usize + 4, d)
                }
                2 => {
                    let d = (byte(buf, p) | (byte(buf, p + 1) << 8)) as usize;
                    p += 2;
                    ((etiqueta >> 2) as usize + 1, d)
                }
                _ => {
                    let Some(cuatro) = buf.get(p..p + 4) else {
                        return Err("Snappy: cortado.".into());
                    };
                    let d = u32::from_le_bytes([cuatro[0], cuatro[1], cuatro[2], cuatro[3]]) as usize;
                    p += 4;
                    ((etiqueta >> 2) as usize + 1, d)
                }
            };
            if desfase == 0 || desfase > fuera.len() || fuera.len() + n > largo {
                return Err("Snappy: copia imposible.".into());
            }
            for _ in 0..n {
                let b = fuera[fuera.len() - desfase];
                fuera.push(b);
            }
        }
    }
    Ok(fuera)
}

/// Un .iwa: trozos de [0, largo en 3 bytes, Snappy].
fn desenmarcar(crudo: &[u8]) -> Result<Vec<u8>, String> {
    let mut todo: Vec<u8> = Vec::new();
    let mut p = 0usize;
    while p < crudo.len() {
        if crudo[p] != 0 {
            return Err("No es un .iwa.".into());
        }
        let n = (byte(crudo, p + 1) | (byte(crudo, p + 2) << 8) | (byte(crudo, p + 3) << 16)) as usize;
        let desde = (p + 4).min(crudo.len());
        let hasta = (p + 4 + n).min(crudo.len());
        todo.extend_from_slice(&snappy(&crudo[desde..hasta])?);
        if todo.len() > MAX_BYTES {
            return Err("Keynote: demasiado grande.".into());
        }
        p += 4 + n;
    }
    Ok(todo)
}

fn varint(b: &[u8], p: &mut usize, fin: usize) -> Result<u64, String> {
    let mut valor = 0u64;
    for desplazar in (0..70).step_by(7) {
        if *p >= fin {
            return Err("Protobuf: cortado.".into());
        }
        let x = b[*p];
        *p += 1;
        if desplazar < 64 {
            valor |= u64::from(x & 0x7f) << desplazar;
        }
        if x & 0x80 == 0 {
            return Ok(valor);
        }
    }
    Err("Protobuf: número imposible.".into())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Campo {
    Num(u64),
    Bytes(usize, usize),
}

/// Lo que dice un campo, sin su contenido: un número, o algo de largo o fijo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Valor {
    Num(u64),
    Bytes,
}

impl Valor {
    /// Lo que JavaScript toma por verdadero: un número que no es cero, o cualquier búfer (aunque esté vacío).
    pub fn verdadero(self) -> bool {
        !matches!(self, Valor::Num(0))
    }
}

struct Dentro {
    buf: Arc<Vec<u8>>,
    campos: Vec<(i32, Campo)>,
}

/// Un mensaje protobuf: la lista de sus campos en el orden en que vienen. «Nulo» (sin mensaje) responde como vacío.
#[derive(Clone)]
pub struct Mensaje(Option<Arc<Dentro>>);

fn leer_mensaje(buf: &Arc<Vec<u8>>, desde: usize, hasta: usize) -> Result<Mensaje, String> {
    let mut campos = Vec::new();
    let mut p = desde;
    while p < hasta {
        let clave = varint(buf, &mut p, hasta)?;
        // Como `key >> 3` y `key & 7` de JavaScript: sobre 32 bits con signo.
        let clave = clave as u32 as i32;
        let (campo, tipo) = (clave >> 3, clave & 7);
        match tipo {
            0 => campos.push((campo, Campo::Num(varint(buf, &mut p, hasta)?))),
            1 | 5 => {
                let n = if tipo == 1 { 8 } else { 4 };
                campos.push((campo, Campo::Bytes(p.min(hasta), (p + n).min(hasta))));
                p += n;
            }
            2 => {
                let n = usize::try_from(varint(buf, &mut p, hasta)?).unwrap_or(usize::MAX);
                campos.push((campo, Campo::Bytes(p.min(hasta), p.saturating_add(n).min(hasta))));
                p = p.saturating_add(n);
            }
            _ => return Err("Protobuf: tipo desconocido.".into()),
        }
    }
    Ok(Mensaje(Some(Arc::new(Dentro { buf: buf.clone(), campos }))))
}

impl Mensaje {
    pub fn nulo() -> Self {
        Mensaje(None)
    }

    /// Para JavaScript, un mensaje, aunque esté vacío, es verdadero; la ausencia, no.
    pub fn existe(&self) -> bool {
        self.0.is_some()
    }

    fn campos(&self) -> &[(i32, Campo)] {
        self.0.as_ref().map_or(&[][..], |d| &d.campos[..])
    }

    fn primero(&self, campo: i32) -> Option<Campo> {
        self.campos().iter().find(|(c, _)| *c == campo).map(|(_, v)| *v)
    }

    fn crudo(&self, c: Campo) -> &[u8] {
        match (c, &self.0) {
            (Campo::Bytes(a, b), Some(d)) => d.buf.get(a..b).unwrap_or(&[]),
            _ => &[],
        }
    }

    /// Los bytes de cada valor de largo o fijo del campo (los números se saltan).
    fn bytes_de(&self, campo: i32) -> Vec<&[u8]> {
        self.campos()
            .iter()
            .filter(|(c, v)| *c == campo && matches!(v, Campo::Bytes(..)))
            .map(|(_, v)| self.crudo(*v))
            .collect()
    }

    pub fn val(&self, campo: i32) -> Option<Valor> {
        self.primero(campo).map(|v| match v {
            Campo::Num(n) => Valor::Num(n),
            Campo::Bytes(..) => Valor::Bytes,
        })
    }

    /// El número del campo, si su primer valor lo es.
    pub fn num(&self, campo: i32) -> Option<u64> {
        match self.primero(campo) {
            Some(Campo::Num(n)) => Some(n),
            _ => None,
        }
    }

    fn analizar(&self, v: Campo) -> Mensaje {
        let Some(d) = &self.0 else { return Mensaje::nulo() };
        let Campo::Bytes(a, b) = v else { return Mensaje::nulo() };
        leer_mensaje(&d.buf, a, b).unwrap_or_else(|e| {
            fallar(&e);
            Mensaje::nulo()
        })
    }

    pub fn msg(&self, campo: i32) -> Mensaje {
        match self.primero(campo) {
            Some(v @ Campo::Bytes(..)) => self.analizar(v),
            _ => Mensaje::nulo(),
        }
    }

    pub fn msgs(&self, campo: i32) -> Vec<Mensaje> {
        self.campos()
            .iter()
            .filter(|(c, v)| *c == campo && matches!(v, Campo::Bytes(..)))
            .map(|(_, v)| self.analizar(*v))
            .collect()
    }

    /// Una referencia a otro objeto es un mensaje con su identificador en el campo 1.
    pub fn referencia(&self, campo: i32) -> Option<u64> {
        self.msg(campo).num(1)
    }

    pub fn referencias(&self, campo: i32) -> Vec<Option<u64>> {
        self.msgs(campo).iter().map(|r| r.num(1)).collect()
    }

    pub fn float(&self, campo: i32) -> Option<f64> {
        let v = self.primero(campo)?;
        let b = self.crudo(v);
        if matches!(v, Campo::Bytes(..)) && b.len() == 4 {
            Some(f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
        } else {
            None
        }
    }

    pub fn double(&self, campo: i32) -> Option<f64> {
        let v = self.primero(campo)?;
        let b = self.crudo(v);
        if matches!(v, Campo::Bytes(..)) && b.len() == 8 {
            Some(f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
        } else {
            None
        }
    }

    pub fn floats(&self, campo: i32) -> Vec<f64> {
        self.bytes_de(campo)
            .into_iter()
            .flat_map(|b| b.as_chunks::<4>().0.iter().map(|c| f64::from(f32::from_le_bytes(*c))))
            .collect()
    }

    pub fn ints(&self, campo: i32) -> Vec<u64> {
        self.campos()
            .iter()
            .filter(|(c, _)| *c == campo)
            .flat_map(|(_, v)| match v {
                Campo::Num(n) => vec![*n],
                Campo::Bytes(..) => self.crudo(*v).iter().map(|b| u64::from(*b)).collect(),
            })
            .collect()
    }

    pub fn bool(&self, campo: i32) -> Option<bool> {
        self.val(campo).map(Valor::verdadero)
    }

    pub fn texto(&self, campo: i32) -> Option<String> {
        match self.primero(campo) {
            Some(v @ Campo::Bytes(..)) => Some(String::from_utf8_lossy(self.crudo(v)).into_owned()),
            _ => None,
        }
    }

    /// Cada valor del campo como texto (en JavaScript, un número ahí lanza).
    pub fn textos(&self, campo: i32) -> Vec<String> {
        self.campos()
            .iter()
            .filter(|(c, _)| *c == campo)
            .map(|(_, v)| {
                if matches!(v, Campo::Num(_)) {
                    fallar("Un texto no podía ser un número.");
                }
                String::from_utf8_lossy(self.crudo(*v)).into_owned()
            })
            .collect()
    }
}

#[derive(Clone)]
pub struct Objeto {
    pub id: u64,
    pub tipo: Option<u64>,
    pub datos: Mensaje,
}

/// Todos los objetos de la presentación, en el orden en que aparecen (uno repetido queda donde estaba, con lo último).
pub struct Objetos {
    lista: Vec<Objeto>,
    indice: HashMap<u64, usize>,
}

impl Objetos {
    pub fn get(&self, id: Option<u64>) -> Option<&Objeto> {
        self.lista.get(*self.indice.get(&id?)?)
    }

    pub fn lista(&self) -> &[Objeto] {
        &self.lista
    }
}

// `^Index\/.*\.iwa$`: el punto de JavaScript no cubre los saltos de línea.
fn es_iwa(nombre: &str) -> bool {
    nombre
        .strip_prefix("Index/")
        .and_then(|r| r.strip_suffix(".iwa"))
        .is_some_and(|medio| !medio.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
}

/// Todos los objetos de la presentación: identificador -> { id, tipo, datos }. Lo que sigue a cada cabecera son sus
/// mensajes; el primero es el objeto (los demás, si los hay, solo se saltan).
pub fn leer_objetos(partes: &[(String, Vec<u8>)]) -> Result<Objetos, String> {
    let mut objetos = Objetos { lista: Vec::new(), indice: HashMap::new() };
    let mut total = 0usize;
    let mut campos = 0usize;
    for (nombre, crudo) in partes {
        if !es_iwa(nombre) {
            continue;
        }
        let b = Arc::new(desenmarcar(crudo)?);
        total += b.len();
        if total > MAX_BYTES {
            return Err("Keynote: demasiado grande.".into());
        }
        let mut p = 0usize;
        while p < b.len() {
            if vencido() {
                return Err(fallo().unwrap_or_default());
            }
            let mut en = p;
            let n = usize::try_from(varint(&b, &mut en, b.len())?).unwrap_or(usize::MAX);
            let info = leer_mensaje(&b, en.min(b.len()), en.saturating_add(n).min(b.len()))?;
            p = en.saturating_add(n);
            let id = info.num(1);
            for (i, m) in info.msgs(2).iter().enumerate() {
                let largo = usize::try_from(m.num(3).unwrap_or(0)).unwrap_or(usize::MAX);
                if i == 0 {
                    let datos = leer_mensaje(&b, p.min(b.len()), p.saturating_add(largo).min(b.len()))?;
                    campos += datos.campos().len();
                    if campos > MAX_CAMPOS {
                        return Err("Keynote: demasiado grande.".into());
                    }
                    if let Some(id) = id {
                        let objeto = Objeto { id, tipo: m.num(1), datos };
                        match objetos.indice.get(&id) {
                            Some(&donde) => objetos.lista[donde] = objeto,
                            None => {
                                objetos.indice.insert(id, objetos.lista.len());
                                objetos.lista.push(objeto);
                            }
                        }
                    }
                }
                p = p.saturating_add(largo);
            }
            if let Some(e) = fallo() {
                return Err(e);
            }
        }
    }
    Ok(objetos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn snappy_literales_copias_que_se_pisan_y_datos_rotos() {
        // Una copia de cuatro desde dos atrás: «abab» sobre «ab».
        assert_eq!(snappy(&[6, 1 << 2, 0x61, 0x62, 0b01, 2]).unwrap(), b"ababab");
        // Una copia de lo que aún no existe.
        assert!(snappy(&[2, 0b01, 9]).unwrap_err().starts_with("Snappy"));
        // Más datos de los que dijo.
        assert!(snappy(&[1, 4 << 2, 0x61, 0x62, 0x63]).unwrap_err().starts_with("Snappy"));
        // Un largo imposible (más de cinco bytes de cabecera) y uno demasiado grande.
        assert!(snappy(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]).unwrap_err().starts_with("Snappy"));
        assert!(snappy(&[0xff, 0xff, 0xff, 0xff, 0x0f]).unwrap_err().starts_with("Snappy"));
        // Un largo que miente (dice 100, trae 2) no reserva nada y devuelve lo escrito.
        assert_eq!(snappy(&[100, 1 << 2, 0x61, 0x62]).unwrap(), b"ab");
    }

    // Un .iwa con `n` objetos vacíos: cabecera (id, tipo, largo 0) y Snappy de un solo literal, en su marco.
    fn iwa_con_objetos(n: u8) -> Vec<u8> {
        let mut datos = Vec::new();
        for id in 1..=n {
            let info = [0x08, id, 0x12, 4, 0x08, 7, 0x18, 0];
            datos.push(info.len() as u8);
            datos.extend_from_slice(&info);
        }
        let l = datos.len() - 1;
        let mut snappy = vec![(datos.len() & 0x7f) as u8 | 0x80, (datos.len() >> 7) as u8, 63 << 2, l as u8, (l >> 8) as u8, 0, 0];
        snappy.extend_from_slice(&datos);
        let mut marco = vec![0, snappy.len() as u8, (snappy.len() >> 8) as u8, 0];
        marco.extend_from_slice(&snappy);
        marco
    }

    #[test]
    fn lee_los_objetos_en_orden_y_se_rinde_si_se_pasa_la_hora() {
        let partes = vec![("Index/Document.iwa".to_string(), iwa_con_objetos(100)), ("Otra/cosa.iwa".to_string(), vec![9, 9])];
        let _g = Guardia::nueva(Instant::now() + std::time::Duration::from_secs(60));
        let objetos = leer_objetos(&partes).unwrap();
        assert_eq!(objetos.lista().len(), 100);
        assert_eq!(objetos.lista()[0].id, 1);
        assert_eq!(objetos.get(Some(100)).and_then(|o| o.tipo), Some(7));
        assert!(objetos.get(Some(101)).is_none() && objetos.get(None).is_none());
        drop(_g);
        let _g = Guardia::nueva(Instant::now());
        assert_eq!(leer_objetos(&partes).err().as_deref(), Some("Tardó demasiado."));
    }

    #[test]
    fn la_hora_limite_corta_un_snappy_largo() {
        let _g = Guardia::nueva(Instant::now());
        // Cien mil literales de un byte: pasan de las 65 536 vueltas a las que mira el reloj.
        let mut datos = vec![0xa0, 0x8d, 0x06]; // largo 100 000
        for _ in 0..100_000 {
            datos.extend_from_slice(&[0, 0x61]);
        }
        assert_eq!(snappy(&datos).unwrap_err(), "Tardó demasiado.");
        assert_eq!(fallo().as_deref(), Some("Tardó demasiado."));
    }

    #[test]
    fn protobuf_roto_se_dice_y_lo_anidado_no_lanza() {
        let buf = Arc::new(vec![0x0a, 0x05, 1]); // un campo de largo 5 con un solo byte
        let m = leer_mensaje(&buf, 0, 3).unwrap();
        assert!(m.msg(1).existe(), "el largo se recorta, como subarray");
        assert!(leer_mensaje(&Arc::new(vec![0x0b]), 0, 1).is_err(), "tipo de grupo");
        assert!(leer_mensaje(&Arc::new(vec![0x80]), 0, 1).is_err(), "varint cortado");
        let _g = Guardia::nueva(Instant::now() + std::time::Duration::from_secs(60));
        let hijo = leer_mensaje(&Arc::new(vec![0x0a, 0x01, 0x0b]), 0, 3).unwrap();
        assert!(!hijo.msg(1).existe());
        assert!(fallo().is_some());
    }
}
