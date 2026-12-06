//! Keynote a PowerPoint (`server/modules/slides/keynote.js`): lee un `.key` y escribe un `.pptx` con lo mismo en el mismo
//! sitio (formas, textos, imágenes, grupos y fondos), con el mismo texto XML que Manna web, byte a byte. Lo demás de Manna
//! (DeckCraft, las letras que faltan) lo recibe como un PowerPoint más. Los números de campo son los del formato (iwa.rs).
//!
//! Los gráficos sencillos se dibujan con formas (grafico.rs). Lo que no se traduce (otro gráfico, una tabla, un video sin
//! imagen) sale de la miniatura que Keynote guarda de cada diapositiva, y se avisa (`soft`, los números de esas
//! diapositivas). Una animación pasa a aparecer o irse con un fundido, en su mismo clic; las transiciones no se conservan.
//!
//! Todo lo que viene del archivo es hostil: nada se indexa sin comprobar, y los bucles miran la hora límite (`vencido`).
//! Donde JavaScript escribe un número, aquí también como él (`num`, `redondear`, `minimo`, `maximo`).

mod grafico;
mod iwa;

use super::pptx::{
    diseno, escribir_zip, leer_zip_en_orden, patron, rels, tema, tipos_de_contenido, Relacion, HEAD, NS, TREE,
};
use grafico::{
    disponer_grafico, series_de, tipo_grafico, Alinear, Especificacion, Leyenda, Marca, Rol, Serie,
};
use iwa::{fallar, fallo, leer_objetos, vencido, Guardia, Mensaje, Objeto, Objetos, Valor};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

const T_CHART: u64 = 5021;
const T_SHOW: u64 = 2;
const T_PLACEHOLDER: u64 = 7;
const T_STORAGE: u64 = 2001;
const T_SHAPE_INFO: u64 = 2011;
const T_TEXT_SHAPE_STYLE: u64 = 2025;
const T_NUMBER: u64 = 2043;
const T_SHAPE: u64 = 3004;
const T_IMAGE: u64 = 3005;
const T_MASK: u64 = 3006;
const T_MOVIE: u64 = 3007;
const T_GROUP: u64 = 3008;
const T_LINE: u64 = 3009;
const T_PACKAGE: u64 = 11006;

/// Lo que tarda como mucho una traducción (`LIMIT_MS` de Manna web).
pub const LIMITE: Duration = Duration::from_secs(3 * 60);

const NO_FILL: &str = "<a:noFill/>";
const NO_LINE: &str = "<a:ln><a:noFill/></a:ln>";
const RECT: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
const EMPTY_BODY: &str = r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="es-CO"/></a:p></p:txBody>"#;

// ---- Los números como los escribe JavaScript ----

/// `Math.round`: al más cercano, y a +∞ en la mitad (`f64::round` iría a ∓∞ con los negativos).
pub(crate) fn redondear(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 {
        r + 1.0
    } else {
        r
    }
}

/// `Math.min` y `Math.max`: un `NaN` en cualquiera da `NaN`.
pub(crate) fn minimo(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

pub(crate) fn maximo(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `x || y`: cero y `NaN` son falsos.
fn o(x: f64, y: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        y
    } else {
        x
    }
}

fn verdad(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// `Number.prototype.toString`: la representación más corta, sin `.0` y con exponente solo fuera de 1e-6 … 1e21.
pub(crate) fn num(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let (signo, a) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let e = format!("{a:e}");
    let Some((mantisa, exp)) = e.split_once('e') else { return format!("{signo}{e}") };
    let exp: i32 = exp.parse().unwrap_or(0);
    let digitos: String = mantisa.chars().filter(|c| *c != '.').collect();
    let k = digitos.len() as i32;
    let n = exp + 1;
    let cuerpo = if k <= n && n <= 21 {
        format!("{digitos}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digitos[..n as usize], &digitos[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digitos}", "0".repeat((-n) as usize))
    } else {
        let signo_exp = if n - 1 < 0 { "-" } else { "+" };
        if k == 1 {
            format!("{digitos}e{signo_exp}{}", (n - 1).abs())
        } else {
            format!("{}.{}e{signo_exp}{}", &digitos[..1], &digitos[1..], (n - 1).abs())
        }
    };
    format!("{signo}{cuerpo}")
}

/// `Math.round((pt || 0) * 12700)`
fn emuf(pt: f64) -> f64 {
    redondear(o(pt, 0.0) * 12700.0)
}

fn emu(pt: f64) -> String {
    num(emuf(pt))
}

/// `emu(val(…))`: un campo que viene como búfer, en JavaScript, es un número de texto: casi siempre `NaN` (vacío, cero).
fn emu_valor(v: Option<Valor>, por_defecto: f64) -> String {
    match v {
        None => emu(por_defecto),
        Some(Valor::Num(n)) => emu(n as f64),
        Some(Valor::Bytes) => num(redondear(f64::NAN)),
    }
}

fn percent(x: f64) -> f64 {
    redondear(x * 100_000.0)
}

fn pct(x: f64) -> String {
    num(percent(x))
}

fn hex(x: f64) -> String {
    let v = maximo(0.0, minimo(255.0, redondear(x * 255.0)));
    if v.is_nan() {
        "NAN".into()
    } else {
        format!("{:02X}", v as u32)
    }
}

fn escapar(s: &str) -> String {
    let mut fuera = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => fuera.push_str("&amp;"),
            '<' => fuera.push_str("&lt;"),
            '>' => fuera.push_str("&gt;"),
            '"' => fuera.push_str("&quot;"),
            '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' => {}
            c => fuera.push(c),
        }
    }
    fuera
}

fn opt(m: Mensaje) -> Option<Mensaje> {
    m.existe().then_some(m)
}

fn contiene_ci(texto: &str, buscado: &str) -> bool {
    texto.to_ascii_lowercase().contains(buscado)
}

/// Los blancos de `\s` y de `trim` de JavaScript.
fn es_blanco(u: u16) -> bool {
    matches!(u, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

// ---- Letras, colores, líneas ----

#[derive(Debug, PartialEq)]
pub struct Letra {
    pub familia: String,
    pub negrita: bool,
    pub cursiva: bool,
}

/// «MulishRoman-Bold» -> { familia: 'Mulish', negrita: true, cursiva: false }: Keynote guarda el nombre PostScript de la letra.
pub fn letra_de(nombre: Option<&str>) -> Option<Letra> {
    let nombre = nombre.filter(|n| !n.is_empty() && !n.starts_with('.'))?; // la letra del sistema de Apple
    let corte = nombre.rfind('-').filter(|c| *c > 0);
    let (base, estilo) = match corte {
        Some(c) => (&nombre[..c], &nombre[c + 1..]),
        None => (nombre, ""),
    };
    // `(PS)?MT$|PS$`
    let base = base.strip_suffix("PSMT").or_else(|| base.strip_suffix("MT")).or_else(|| base.strip_suffix("PS")).unwrap_or(base);
    let estilo = estilo.strip_suffix("MT").unwrap_or(estilo);
    // `([a-z])([A-Z])` -> `$1 $2`
    let mut familia = String::new();
    let mut anterior: Option<char> = None;
    for c in base.chars() {
        if anterior.is_some_and(|a| a.is_ascii_lowercase()) && c.is_ascii_uppercase() {
            familia.push(' ');
        }
        familia.push(c);
        anterior = Some(c);
    }
    // `(?<!New) Roman$`
    if let Some(antes) = familia.strip_suffix(" Roman") {
        if !antes.ends_with("New") {
            familia = antes.to_string();
        }
    }
    // `Italic|Oblique` sin mayúsculas, la primera vez
    let bajo = estilo.to_ascii_lowercase();
    let plano = match (bajo.find("italic").map(|i| (i, 6)), bajo.find("oblique").map(|i| (i, 7))) {
        (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
        (a, b) => a.or(b),
    }
    .map_or(estilo.to_string(), |(i, n)| format!("{}{}", &estilo[..i], &estilo[i + n..]));
    let plano_bajo = plano.to_ascii_lowercase();
    let negrita = plano_bajo == "bold";
    let peso = if negrita || plano.is_empty() || ["regular", "roman", "normal"].contains(&plano_bajo.as_str()) { "" } else { plano.as_str() };
    Some(Letra {
        familia: if peso.is_empty() { familia } else { format!("{familia} {peso}") },
        negrita,
        cursiva: bajo.contains("italic") || bajo.contains("oblique"),
    })
}

fn color_xml(c: &Mensaje, opacidad: f64) -> String {
    if !c.existe() {
        return r#"<a:srgbClr val="000000"/>"#.into();
    }
    let (r, g, b) = match c.val(1) {
        Some(Valor::Num(3)) => {
            let v = c.float(11).unwrap_or(0.0);
            (v, v, v)
        }
        Some(Valor::Num(2)) => {
            let k = c.float(10).unwrap_or(0.0);
            let f = |i: i32| (1.0 - c.float(i).unwrap_or(0.0)) * (1.0 - k);
            (f(7), f(8), f(9))
        }
        _ => (c.float(3).unwrap_or(0.0), c.float(4).unwrap_or(0.0), c.float(5).unwrap_or(0.0)),
    };
    let alfa = c.float(6).unwrap_or(1.0) * opacidad;
    let alfa_xml = if alfa < 0.999 { format!(r#"<a:alpha val="{}"/>"#, pct(alfa)) } else { String::new() };
    format!(r#"<a:srgbClr val="{}{}{}">{alfa_xml}</a:srgbClr>"#, hex(r), hex(g), hex(b))
}

fn extremo_linea(etiqueta: &str, fin: &Mensaje) -> String {
    let id = fin.texto(5).unwrap_or_default();
    if !fin.existe() || contiene_ci(&id, "none") || (id.is_empty() && !fin.msg(1).existe()) {
        return String::new();
    }
    let tipo = if contiene_ci(&id, "circle") {
        "oval"
    } else if contiene_ci(&id, "square") || contiene_ci(&id, "diamond") {
        "diamond"
    } else {
        "triangle"
    };
    format!(r#"<a:{etiqueta} type="{tipo}"/>"#)
}

fn linea_xml(trazo: &Mensaje, opacidad: f64, cabeza: &Mensaje, cola: &Mensaje) -> String {
    let ancho = trazo.float(2).unwrap_or(0.0);
    let patron = trazo.msg(6);
    let color = trazo.msg(1);
    if !trazo.existe() || !verdad(ancho) || !color.existe() || patron.val(1) == Some(Valor::Num(2)) {
        return NO_LINE.into();
    }
    let guion = if patron.val(1) == Some(Valor::Num(0)) && patron.num(3).unwrap_or(0) > 0 { r#"<a:prstDash val="dash"/>"# } else { "" };
    let tapa = if trazo.val(3) == Some(Valor::Num(1)) { r#" cap="rnd""# } else { "" };
    format!(
        r#"<a:ln w="{}"{tapa}><a:solidFill>{}</a:solidFill>{guion}{}{}</a:ln>"#,
        emu(ancho),
        color_xml(&color, opacidad),
        extremo_linea("headEnd", cabeza),
        extremo_linea("tailEnd", cola)
    )
}

fn sombra_xml(sombra: &Mensaje) -> String {
    let color = sombra.msg(1);
    if !color.existe() || sombra.bool(6) == Some(false) {
        return String::new(); // un mensaje vacío quiere decir «sin sombra»
    }
    let dir = (((-sombra.float(2).unwrap_or(315.0)) % 360.0) + 360.0) % 360.0;
    format!(
        r#"<a:effectLst><a:outerShdw blurRad="{}" dist="{}" dir="{}" algn="ctr" rotWithShape="0">{}</a:outerShdw></a:effectLst>"#,
        emu_valor(sombra.val(4), 1.0),
        emu(maximo(0.0, sombra.float(3).unwrap_or(5.0))),
        num(redondear(dir * 60000.0)),
        color_xml(&color, sombra.float(5).unwrap_or(1.0))
    )
}

// ---- Geometría ----

fn punto_xml(p: &Mensaje) -> String {
    format!(r#"<a:pt x="{}" y="{}"/>"#, emu(p.float(1).unwrap_or(0.0)), emu(p.float(2).unwrap_or(0.0)))
}

fn camino_xml(elementos: &[Mensaje]) -> String {
    let mut s = String::new();
    for e in elementos {
        let tipo = e.num(1);
        if tipo == Some(5) {
            s.push_str("<a:close/>");
            continue;
        }
        let etiqueta = match tipo {
            Some(1) => "moveTo",
            Some(2) => "lnTo",
            Some(3) => "quadBezTo",
            Some(4) => "cubicBezTo",
            _ => continue,
        };
        s.push_str(&format!("<a:{etiqueta}>{}</a:{etiqueta}>", e.msgs(2).iter().map(punto_xml).collect::<String>()));
    }
    s
}

fn personalizada(w: f64, h: f64, camino: &str) -> String {
    format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{}" h="{}">{camino}</a:path></a:pathLst></a:custGeom>"#,
        emu(w),
        emu(h)
    )
}

// Más lados que esto no es un polígono de verdad, sino un dato trucado.
const MAX_LADOS: f64 = 100_000.0;

/// La forma, por su fuente de trazado: en su espacio natural, que el .pptx escala igual que Keynote.
fn geom_xml(fuente: &Mensaje, w: f64, h: f64) -> String {
    let escalar = fuente.msg(4);
    if escalar.existe() {
        let tipo = escalar.num(1).unwrap_or(0);
        let valor = escalar.float(2).unwrap_or(0.0);
        if tipo == 2 {
            return r#"<a:prstGeom prst="chevron"><a:avLst/></a:prstGeom>"#.into();
        }
        if tipo == 0 {
            if valor <= 0.0 {
                return RECT.into();
            }
            let adj = minimo(50000.0, percent(valor / o(minimo(w, h), 1.0)));
            return format!(r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {}"/></a:avLst></a:prstGeom>"#, num(adj));
        }
        let lados = maximo(3.0, redondear(valor));
        if lados > MAX_LADOS {
            fallar("Una forma con demasiados lados.");
            return String::new();
        }
        let esquina = |i: f64| {
            let angulo = -std::f64::consts::FRAC_PI_2 + i * 2.0 * std::f64::consts::PI / lados;
            format!(r#"<a:pt x="{}" y="{}"/>"#, emu(w / 2.0 * (1.0 + angulo.cos())), emu(h / 2.0 * (1.0 + angulo.sin())))
        };
        let mas = if lados.is_nan() { 0 } else { lados as usize - 1 };
        let mut camino = format!("<a:moveTo>{}</a:moveTo>", esquina(0.0));
        for i in 0..mas {
            camino.push_str(&format!("<a:lnTo>{}</a:lnTo>", esquina((i + 1) as f64)));
        }
        camino.push_str("<a:close/>");
        return personalizada(w, h, &camino);
    }
    let punto = fuente.msg(3);
    if punto.existe() {
        let prst = match punto.num(1).unwrap_or(0) {
            0 => "leftArrow",
            1 => "rightArrow",
            10 => "leftRightArrow",
            100 => "star5",
            200 => "mathPlus",
            _ => "rect",
        };
        return format!(r#"<a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom>"#);
    }
    let bezier = {
        let b = fuente.msg(5);
        if b.existe() {
            b
        } else {
            fuente.msg(7).msg(1)
        }
    };
    if bezier.msg(3).existe() {
        let natural = bezier.msg(2);
        return personalizada(
            o(natural.float(1).unwrap_or(0.0), o(w, 1.0)),
            o(natural.float(2).unwrap_or(0.0), o(h, 1.0)),
            &camino_xml(&bezier.msg(3).msgs(1)),
        );
    }
    let editable = fuente.msg(8);
    if editable.existe() {
        let natural = editable.msg(2);
        let curva = |a: &Mensaje, b: &Mensaje| format!("<a:cubicBezTo>{}{}{}</a:cubicBezTo>", punto_xml(&a.msg(3)), punto_xml(&b.msg(1)), punto_xml(&b.msg(2)));
        let mut caminos = String::new();
        for sub in editable.msgs(1) {
            let nodos = sub.msgs(1);
            let Some(primero) = nodos.first() else { continue };
            let mut abierto = format!("<a:moveTo>{}</a:moveTo>", punto_xml(&primero.msg(2)));
            for (i, n) in nodos.iter().skip(1).enumerate() {
                abierto.push_str(&curva(&nodos[i], n));
            }
            if sub.bool(2).unwrap_or(false) {
                abierto.push_str(&curva(&nodos[nodos.len() - 1], primero));
                abierto.push_str("<a:close/>");
            }
            caminos.push_str(&abierto);
        }
        return personalizada(o(natural.float(1).unwrap_or(0.0), o(w, 1.0)), o(natural.float(2).unwrap_or(0.0), o(h, 1.0)), &caminos);
    }
    RECT.into()
}

#[derive(Clone, Copy, Debug)]
struct Geo {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    flags: u64,
    angulo: f64,
}

fn geometria(dibujable: &Mensaje) -> Geo {
    let g = dibujable.msg(1);
    let (posicion, tamano) = (g.msg(1), g.msg(2));
    Geo {
        x: posicion.float(1).unwrap_or(0.0),
        y: posicion.float(2).unwrap_or(0.0),
        w: tamano.float(1).unwrap_or(0.0),
        h: tamano.float(2).unwrap_or(0.0),
        flags: g.num(3).unwrap_or(3),
        angulo: g.float(4).unwrap_or(0.0),
    }
}

/// Los bits de la geometría: 1, el ancho vale; 2, el alto vale; 4 y 8, volteada. Keynote gira al revés que PowerPoint.
fn xfrm(g: &Geo, extra: &str) -> String {
    let rotacion = (((-g.angulo) % 360.0) + 360.0) % 360.0;
    format!(
        r#"<a:xfrm{}{}{}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>{extra}</a:xfrm>"#,
        if rotacion > 0.001 { format!(r#" rot="{}""#, num(redondear(rotacion * 60000.0))) } else { String::new() },
        if g.flags & 4 != 0 { r#" flipH="1""# } else { "" },
        if g.flags & 8 != 0 { r#" flipV="1""# } else { "" },
        emu(g.x),
        emu(g.y),
        emu(g.w),
        emu(g.h)
    )
}

// ---- Animaciones ----

struct Efecto {
    spid: u32,
    fuera: bool,
    parrafo: Option<usize>,
}

fn es_salida(nombre: &str) -> bool {
    // `/out\b/i`
    let bajo = nombre.to_ascii_lowercase();
    let b = bajo.as_bytes();
    bajo.match_indices("out").any(|(i, _)| b.get(i + 3).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_')))
}

/// Las animaciones: cada clic, con lo que aparece o se va en él. Un trozo automático va con el clic de antes; al principio
/// de la diapositiva, ese objeto ya está a la vista. Un movimiento o un giro no se traduce: el objeto sigue donde está.
fn clics_de(doc: &Doc, lamina: &Mensaje, spids: &HashMap<u64, u32>, parrafos_de: &HashMap<u64, Vec<usize>>) -> Vec<Vec<Efecto>> {
    let construccion = |id: Option<u64>| doc.obj(id).map(|o| o.datos.clone());
    let trozos: Vec<Mensaje> = lamina
        .referencias(43)
        .into_iter()
        .filter_map(construccion)
        .filter(|c| construccion(c.referencia(1)).is_some())
        .collect();
    let pasos: Vec<(Option<u64>, bool)> = if trozos.is_empty() {
        lamina.referencias(2).into_iter().filter(|id| construccion(*id).is_some()).map(|id| (id, false)).collect()
    } else {
        trozos.iter().map(|c| (c.referencia(1), c.bool(5).unwrap_or(false))).collect()
    };
    let mut piezas: HashMap<Option<u64>, usize> = HashMap::new();
    for (id, _) in &pasos {
        *piezas.entry(*id).or_insert(0) += 1;
    }
    let mut hechos: HashMap<Option<u64>, usize> = HashMap::new();
    let mut clics: Vec<Vec<Efecto>> = Vec::new();
    for (id, auto) in pasos {
        let Some(construir) = construccion(id) else { continue };
        let n = *hechos.get(&id).unwrap_or(&0);
        hechos.insert(id, n + 1);
        let dibujable = construir.referencia(1);
        let spid = dibujable.and_then(|d| spids.get(&d)).copied();
        let atributos = construir.msg(4);
        let animacion = atributos.msg(18);
        let nombre = [animacion.texto(1), animacion.texto(2), atributos.texto(1), atributos.texto(2)]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let Some(spid) = spid.filter(|s| *s != 0) else { continue };
        if contiene_ci(&nombre, "action") {
            continue;
        }
        // Por párrafos, si hay uno por cada trozo; si no, el objeto entero, en su primer trozo.
        let vacio = Vec::new();
        let partes = dibujable.and_then(|d| parrafos_de.get(&d)).unwrap_or(&vacio);
        let total = piezas.get(&id).copied().unwrap_or(0);
        let por_parrafo = total > 1 && total == partes.len();
        if n > 0 && !por_parrafo {
            continue;
        }
        let efecto = Efecto { spid, fuera: es_salida(&nombre), parrafo: if por_parrafo { partes.get(n).copied() } else { None } };
        if !auto {
            clics.push(vec![efecto]);
        } else if let Some(ultimo) = clics.last_mut() {
            ultimo.push(efecto);
        }
    }
    clics
}

fn efecto_xml(e: &Efecto, primero: bool, id: &mut u32) -> String {
    let objetivo = format!(
        r#"<p:tgtEl><p:spTgt spid="{}">{}</p:spTgt></p:tgtEl>"#,
        e.spid,
        e.parrafo.map_or(String::new(), |p| format!(r#"<p:txEl><p:pRg st="{p}" end="{p}"/></p:txEl>"#))
    );
    let cuando = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
    *id += 1;
    let cabeza = format!(
        r#"<p:cTn id="{}" presetID="10" presetClass="{}" presetSubtype="0" fill="hold"{} nodeType="{}">{cuando}<p:childTnLst>"#,
        id,
        if e.fuera { "exit" } else { "entr" },
        if e.parrafo.is_none() { "" } else { r#" grpId="0""# },
        if primero { "clickEffect" } else { "withEffect" }
    );
    let fijar = |id: &mut u32, retraso: u32, valor: &str| {
        *id += 1;
        format!(
            r#"<p:set><p:cBhvr><p:cTn id="{id}" dur="1" fill="hold"><p:stCondLst><p:cond delay="{retraso}"/></p:stCondLst></p:cTn>{objetivo}<p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="{valor}"/></p:to></p:set>"#
        )
    };
    let fundido = |id: &mut u32| {
        *id += 1;
        format!(
            r#"<p:animEffect transition="{}" filter="fade"><p:cBhvr><p:cTn id="{id}" dur="500"/>{objetivo}</p:cBhvr></p:animEffect>"#,
            if e.fuera { "out" } else { "in" }
        )
    };
    let medio = if e.fuera {
        let f = fundido(id);
        format!("{f}{}", fijar(id, 499, "hidden"))
    } else {
        let f = fijar(id, 0, "visible");
        format!("{f}{}", fundido(id))
    };
    format!("<p:par>{cabeza}{medio}</p:childTnLst></p:cTn></p:par>")
}

fn timing_xml(clics: &[Vec<Efecto>]) -> String {
    if clics.is_empty() {
        return String::new();
    }
    let mut id = 2u32;
    let cuando = r#"<p:stCondLst><p:cond delay="0"/></p:stCondLst>"#;
    let mut cuerpo = String::new();
    for efectos in clics {
        id += 1;
        let fuera = id;
        id += 1;
        let dentro = id;
        let mut interior = String::new();
        for (i, e) in efectos.iter().enumerate() {
            interior.push_str(&efecto_xml(e, i == 0, &mut id));
        }
        cuerpo.push_str(&format!(
            r#"<p:par><p:cTn id="{fuera}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{dentro}" fill="hold">{cuando}<p:childTnLst>{interior}</p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>"#
        ));
    }
    let mut textos: Vec<u32> = Vec::new();
    for e in clics.iter().flatten().filter(|e| e.parrafo.is_some()) {
        if !textos.contains(&e.spid) {
            textos.push(e.spid);
        }
    }
    let construccion = if textos.is_empty() {
        String::new()
    } else {
        format!("<p:bldLst>{}</p:bldLst>", textos.iter().map(|s| format!(r#"<p:bldP spid="{s}" grpId="0" build="p"/>"#)).collect::<String>())
    };
    format!(
        r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{cuerpo}</p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst>{construccion}</p:timing>"#
    )
}

// ---- Cuánto ocupa un texto, sin tener las letras a mano: un ancho medio por clase de letra ----

fn glifo(c: Option<char>) -> f64 {
    match c {
        Some('A'..='Z' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ñ') => 0.68,
        Some('m' | 'w') => 0.8, // las mayúsculas M y W ya salieron arriba, como en el orden de JavaScript
        Some('i' | 'l' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '\'' | '’' | '!' | '¡' | '|') => 0.3,
        Some('0'..='9') => 0.56,
        _ => 0.53,
    }
}

struct Palabra {
    ancho: f64,
    espacio: f64,
    tam: f64,
}

struct Metrica {
    tam: f64,
    palabras: Vec<Palabra>,
    margen: f64,
    razon: f64,
    antes: f64,
    despues: f64,
}

fn altura_texto(parrafos: &[Metrica], ancho: f64, k: f64) -> f64 {
    let mut total = 0.0;
    for p in parrafos {
        if vencido() {
            break;
        }
        let sitio = maximo(10.0, ancho - p.margen);
        let (mut x, mut mas_alto, mut suma) = (0.0, 0.0, 0.0);
        for palabra in &p.palabras {
            let w = palabra.ancho * palabra.tam * k;
            if verdad(x) && x + w > sitio {
                suma += mas_alto;
                mas_alto = 0.0;
                x = 0.0;
            }
            x += w + palabra.espacio * palabra.tam * k;
            mas_alto = maximo(mas_alto, palabra.tam * k);
        }
        suma += o(mas_alto, p.tam * k);
        total += suma * 1.2 * p.razon + (p.antes + p.despues) * k;
    }
    total
}

// ---- El documento ----

struct Doc {
    objetos: Objetos,
    partes: Vec<(String, Vec<u8>)>,
    indice: HashMap<String, usize>,
    datos: HashMap<u64, String>,
    ancho: f64,
    alto: f64,
}

impl Doc {
    fn obj(&self, id: Option<u64>) -> Option<&Objeto> {
        self.objetos.get(id)
    }

    /// Lo que un estilo no dice, lo dice su padre. El padre está en TSS.StyleArchive: el campo 1, o el 1 del 1 en una forma con texto.
    fn heredar<T>(&self, id: Option<u64>, leer: impl Fn(&Mensaje, &Objeto) -> Option<T>) -> Option<T> {
        let mut id = id;
        for _ in 0..64 {
            let estilo = self.obj(Some(id?))?;
            if let Some(v) = leer(&estilo.datos, estilo) {
                return Some(v);
            }
            let padre = if estilo.tipo == Some(T_TEXT_SHAPE_STYLE) { estilo.datos.msg(1).msg(1) } else { estilo.datos.msg(1) };
            id = padre.referencia(3);
        }
        None
    }

    fn prop_caracter<T>(&self, ids: &[u64], leer: impl Fn(&Mensaje) -> Option<T>) -> Option<T> {
        ids.iter().find_map(|id| {
            self.heredar(Some(*id), |d, _| {
                let p = d.msg(11);
                if p.existe() { leer(&p) } else { None }
            })
        })
    }

    fn prop_parrafo<T>(&self, id: Option<u64>, leer: impl Fn(&Mensaje) -> Option<T>) -> Option<T> {
        self.heredar(id, |d, _| {
            let p = d.msg(12);
            if p.existe() { leer(&p) } else { None }
        })
    }

    /// De una forma: sus propiedades de dibujo; con texto, van un nivel más adentro.
    fn prop_dibujo<T>(&self, id: Option<u64>, leer: impl Fn(&Mensaje) -> Option<T>) -> Option<T> {
        self.heredar(id, |d, estilo| {
            let p = if estilo.tipo == Some(T_TEXT_SHAPE_STYLE) { d.msg(1).msg(11) } else { d.msg(11) };
            if p.existe() { leer(&p) } else { None }
        })
    }

    fn prop_diseno<T>(&self, id: Option<u64>, leer: impl Fn(&Mensaje) -> Option<T>) -> Option<T> {
        self.heredar(id, |d, estilo| {
            let p = if estilo.tipo == Some(T_TEXT_SHAPE_STYLE) { d.msg(11) } else { Mensaje::nulo() };
            if p.existe() { leer(&p) } else { None }
        })
    }

    fn prop_propia<T>(&self, id: Option<u64>, leer: impl Fn(&Mensaje) -> Option<T>) -> Option<T> {
        self.heredar(id, |d, _| {
            let p = d.msg(11);
            if p.existe() { leer(&p) } else { None }
        })
    }
}

struct Run {
    attrs: String,
    interior: String,
    puntos: f64,
    pesado: bool,
}

struct Parrafos {
    xml: String,
    visible: bool,
    metricas: Vec<Metrica>,
}

struct Fila {
    en: u64,
    valor: Option<u64>,
}

struct Lamina {
    xml: String,
    enlaces: Vec<(String, String)>,
}

/// Una diapositiva se traduce con lo de todas: los medios que ya se sacaron y las que se avisan.
struct Tr<'d> {
    doc: &'d Doc,
    medios: Vec<(String, &'d [u8])>,
    soft: Vec<u32>,
    // lo de la diapositiva que se está haciendo
    pagina: u32,
    sig_id: u32,
    enlaces: Vec<(String, String)>,
    superpuestos: Vec<String>,
    spids: HashMap<u64, u32>,
    parrafos_de: HashMap<u64, Vec<usize>>,
    miniatura: Option<u64>,
}

fn entrada_en(filas: &[Fila], i: u64) -> Option<&Fila> {
    let mut hallada = None;
    for f in filas {
        if f.en > i {
            break;
        }
        hallada = Some(f);
    }
    hallada
}

impl<'d> Tr<'d> {
    fn nombre_tag(&mut self) -> String {
        let s = format!(r#"<p:cNvPr id="{}" name=""/>"#, self.sig_id);
        self.sig_id += 1;
        s
    }

    /// Una imagen de Data/ en esta diapositiva: su enlace, o `None` si no está.
    fn enlace(&mut self, id_dato: Option<u64>) -> Option<String> {
        let nombre = self.doc.datos.get(&id_dato?)?;
        let ext = nombre.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty()).map_or("png".to_string(), str::to_lowercase);
        let destino = format!("{}.{ext}", id_dato?);
        if !self.medios.iter().any(|(n, _)| *n == destino) {
            let datos = self.doc.indice.get(nombre).and_then(|i| self.doc.partes.get(*i)).map_or(&[][..], |p| &p.1[..]);
            self.medios.push((destino.clone(), datos));
        }
        if let Some((_, id)) = self.enlaces.iter().find(|(d, _)| *d == destino) {
            return Some(id.clone());
        }
        let id = format!("rId{}", self.enlaces.len() + 2);
        self.enlaces.push((destino, id.clone()));
        Some(id)
    }

    fn relleno_xml(&mut self, relleno: &Mensaje, opacidad: f64, w: f64, h: f64) -> String {
        let color = relleno.msg(1);
        if color.existe() {
            return format!("<a:solidFill>{}</a:solidFill>", color_xml(&color, opacidad));
        }
        let degradado = relleno.msg(2);
        let paradas = degradado.msgs(2);
        if !paradas.is_empty() {
            let todo = degradado.float(3).unwrap_or(1.0) * opacidad;
            let lista: String = paradas
                .iter()
                .map(|s| format!(r#"<a:gs pos="{}">{}</a:gs>"#, pct(s.float(2).unwrap_or(0.0)), color_xml(&s.msg(1), todo)))
                .collect();
            if degradado.val(1) == Some(Valor::Num(1)) {
                return format!(r#"<a:gradFill rotWithShape="1"><a:gsLst>{lista}</a:gsLst><a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path></a:gradFill>"#);
            }
            let por_angulo = degradado.msg(5);
            let tramo = degradado.msg(6);
            let mut angulo = 0.0;
            if por_angulo.existe() {
                angulo = -por_angulo.float(2).unwrap_or(0.0) * 180.0 / std::f64::consts::PI;
            } else if tramo.existe() {
                let (a, b) = (tramo.msg(1), tramo.msg(2));
                angulo = (b.float(2).unwrap_or(0.0) - a.float(2).unwrap_or(0.0)).atan2(b.float(1).unwrap_or(0.0) - a.float(1).unwrap_or(0.0)) * 180.0 / std::f64::consts::PI;
            }
            return format!(
                r#"<a:gradFill rotWithShape="1"><a:gsLst>{lista}</a:gsLst><a:lin ang="{}" scaled="0"/></a:gradFill>"#,
                num(redondear((((angulo % 360.0) + 360.0) % 360.0) * 60000.0))
            );
        }
        let imagen = relleno.msg(3);
        let id = if imagen.existe() { self.enlace(imagen.msg(6).num(1).or_else(|| imagen.msg(7).num(1))) } else { None };
        let Some(id) = id else { return NO_FILL.into() };
        let tecnica = imagen.num(2).unwrap_or(0);
        let natural = imagen.msg(4);
        let (nw, nh) = (o(natural.float(1).unwrap_or(0.0), 0.0), o(natural.float(2).unwrap_or(0.0), 0.0));
        let mut recorte = String::new();
        // «Llenar a escala»: se recorta lo que sobra, en vez de deformarla.
        if tecnica == 3 && verdad(nw) && verdad(nh) && verdad(w) && verdad(h) {
            let escala = maximo(w / nw, h / nh);
            let (cx, cy) = ((1.0 - w / escala / nw) / 2.0, (1.0 - h / escala / nh) / 2.0);
            recorte = format!(r#"<a:srcRect l="{}" t="{}" r="{}" b="{}"/>"#, pct(cx), pct(cy), pct(cx), pct(cy));
        }
        let modo = if tecnica == 2 { r#"<a:tile tx="0" ty="0" sx="100000" sy="100000" flip="none" algn="tl"/>"# } else { "<a:stretch><a:fillRect/></a:stretch>" };
        let alfa = if opacidad < 0.999 { format!(r#"<a:alphaModFix amt="{}"/>"#, pct(opacidad)) } else { String::new() };
        format!(r#"<a:blipFill dpi="0" rotWithShape="1"><a:blip r:embed="{id}">{alfa}</a:blip>{recorte}{modo}</a:blipFill>"#)
    }

    fn propiedades_run(&mut self, estilos: &[u64], k: f64, opacidad: f64) -> Run {
        let doc = self.doc;
        let letra = letra_de(doc.prop_caracter(estilos, |p| if p.bool(4).unwrap_or(false) { None } else { p.texto(5) }).as_deref());
        let puntos = doc.prop_caracter(estilos, |p| p.float(3)).unwrap_or(18.0) * k;
        let negrita = letra.as_ref().is_some_and(|l| l.negrita) || doc.prop_caracter(estilos, |p| p.bool(1)) == Some(true);
        let cursiva = letra.as_ref().is_some_and(|l| l.cursiva) || doc.prop_caracter(estilos, |p| p.bool(2)) == Some(true);
        let mut attrs = vec![
            r#"lang="es-CO""#.to_string(),
            format!(r#"sz="{}""#, num(maximo(100.0, minimo(400_000.0, redondear(puntos * 100.0))))),
            format!(r#"b="{}""#, if negrita { 1 } else { 0 }),
            format!(r#"i="{}""#, if cursiva { 1 } else { 0 }),
        ];
        if doc.prop_caracter(estilos, |p| p.val(11)).is_some_and(Valor::verdadero) {
            attrs.push(r#"u="sng""#.into());
        }
        if doc.prop_caracter(estilos, |p| p.val(12)).is_some_and(Valor::verdadero) {
            attrs.push(r#"strike="sngStrike""#.into());
        }
        match doc.prop_caracter(estilos, |p| p.val(13)) {
            Some(Valor::Num(1)) => attrs.push(r#"cap="all""#.into()),
            Some(Valor::Num(2)) => attrs.push(r#"cap="small""#.into()),
            _ => {}
        }
        match doc.prop_caracter(estilos, |p| p.val(10)) {
            Some(Valor::Num(1)) => attrs.push(r#"baseline="30000""#.into()),
            Some(Valor::Num(2)) => attrs.push(r#"baseline="-25000""#.into()),
            _ => {}
        }
        let tracking = doc.prop_caracter(estilos, |p| p.float(27));
        if let Some(t) = tracking.filter(|t| verdad(*t)) {
            attrs.push(format!(r#"spc="{}""#, num(maximo(-400_000.0, minimo(400_000.0, redondear(t * puntos * 100.0))))));
        }
        // El orden es el que pide el formato: contorno, relleno, sombra, resaltado y letra.
        let sin = |p: &Mensaje, bandera: i32, campo: i32| if p.bool(bandera).unwrap_or(false) { None } else { opt(p.msg(campo)) };
        let contorno = doc.prop_caracter(estilos, |p| sin(p, 43, 44));
        let color = doc.prop_caracter(estilos, |p| sin(p, 6, 7));
        let relleno = doc.prop_caracter(estilos, |p| sin(p, 45, 46));
        let sombra = doc.prop_caracter(estilos, |p| sin(p, 20, 21));
        let marca = doc.prop_caracter(estilos, |p| sin(p, 25, 26));
        let pintura = match (&relleno, &color) {
            (Some(r), _) if r.msg(2).existe() => self.relleno_xml(r, opacidad, 0.0, 0.0),
            (_, Some(c)) => format!("<a:solidFill>{}</a:solidFill>", color_xml(c, opacidad)),
            (Some(r), None) => self.relleno_xml(r, opacidad, 0.0, 0.0),
            (None, None) => String::new(),
        };
        let cara = match letra.as_ref().map(|l| l.familia.as_str()).filter(|f| !f.is_empty()) {
            Some(f) => {
                let f = escapar(f);
                format!(r#"<a:latin typeface="{f}"/><a:ea typeface="{f}"/><a:cs typeface="{f}"/>"#)
            }
            None => String::new(),
        };
        let borde = contorno
            .as_ref()
            .map(|c| linea_xml(c, 1.0, &Mensaje::nulo(), &Mensaje::nulo()))
            .filter(|l| l != NO_LINE)
            .unwrap_or_default();
        let interior = format!(
            "{borde}{pintura}{}{}{cara}",
            sombra.as_ref().map(sombra_xml).unwrap_or_default(),
            marca.as_ref().map(|m| format!("<a:highlight>{}</a:highlight>", color_xml(m, 1.0))).unwrap_or_default()
        );
        let pesado = attrs[2] == r#"b="1""#;
        Run { attrs: attrs.join(" "), interior, puntos, pesado }
    }

    fn parrafos_xml(&mut self, almacen: &Mensaje, k: f64, opacidad: f64, fallback: Option<u64>) -> Parrafos {
        let doc = self.doc;
        let todo: Vec<u16> = almacen.textos(3).join("").encode_utf16().collect();
        let tabla = |campo: i32| -> Vec<Fila> {
            almacen.msg(campo).msgs(1).iter().map(|e| Fila { en: e.num(1).unwrap_or(0), valor: e.referencia(2) }).collect()
        };
        let (estilos_par, estilos_car, estilos_lista, adjuntos) = (tabla(5), tabla(8), tabla(7), tabla(9));
        let niveles: Vec<Fila> = almacen.msg(6).msgs(1).iter().map(|e| Fila { en: e.num(1).unwrap_or(0), valor: Some(e.num(2).unwrap_or(0)) }).collect();
        // Un párrafo sin estilo sigue con el anterior.
        let estilo_par_en = |i: u64| {
            let mut hallado = fallback;
            for f in &estilos_par {
                if f.en > i {
                    break;
                }
                if f.valor.is_some() {
                    hallado = f.valor;
                }
            }
            hallado
        };
        let mut salida = String::new();
        let mut metricas: Vec<Metrica> = Vec::new();
        let mut visible = false;
        let largo = todo.len();
        let (mut a, mut b) = (0usize, 0usize);
        while b <= largo {
            if vencido() {
                break;
            }
            if b < largo && todo[b] != 0x0a && todo[b] != 0x2029 {
                b += 1;
                continue;
            }
            let estilo = estilo_par_en(a as u64);
            let pad = |leer: &dyn Fn(&Mensaje) -> Option<f64>| doc.prop_parrafo(estilo, leer);
            let izquierda = pad(&|p| p.float(11)).unwrap_or(0.0);
            let derecha = pad(&|p| p.float(19)).unwrap_or(0.0);
            let antes = pad(&|p| p.float(21)).unwrap_or(0.0);
            let despues = pad(&|p| p.float(20)).unwrap_or(0.0);
            let espaciado = doc.prop_parrafo(estilo, |p| opt(p.msg(13))).unwrap_or_else(Mensaje::nulo);
            let mut marl = izquierda;
            let mut sangria = pad(&|p| p.float(7)).unwrap_or(0.0) - izquierda;
            let mut vineta = "<a:buNone/>".to_string();
            let lista_ref = entrada_en(&estilos_lista, a as u64).and_then(|f| f.valor).or_else(|| doc.prop_parrafo(estilo, |p| p.referencia(40)));
            if let Some(lista) = doc.obj(lista_ref).map(|o| &o.datos) {
                let nivel = entrada_en(&niveles, a as u64).and_then(|f| f.valor).unwrap_or(0);
                let nivel = usize::try_from(nivel).unwrap_or(usize::MAX);
                let etiquetas = lista.ints(11);
                let etiqueta = etiquetas.get(nivel).or(etiquetas.last()).copied().unwrap_or(0);
                let fuera = lista.floats(13).get(nivel).copied().unwrap_or(0.0);
                let dentro = lista.floats(12).get(nivel).copied().unwrap_or(0.0);
                if etiqueta == 2 {
                    let cadenas = lista.textos(16);
                    let c = cadenas.get(nivel).or(cadenas.last()).cloned().unwrap_or_else(|| "•".into());
                    vineta = format!(r#"<a:buFont typeface="Arial"/><a:buChar char="{}"/>"#, escapar(&c));
                } else if etiqueta == 3 {
                    let formatos = lista.ints(15);
                    let tipo = match formatos.get(nivel).copied() {
                        Some(2) => "arabicParenR",
                        Some(3) => "romanUcPeriod",
                        Some(5) => "romanUcParenR",
                        Some(6) => "romanLcPeriod",
                        Some(8) => "romanLcParenR",
                        Some(9) => "alphaUcPeriod",
                        Some(11) => "alphaUcParenR",
                        Some(12) => "alphaLcPeriod",
                        Some(14) => "alphaLcParenR",
                        _ => "arabicPeriod",
                    };
                    vineta = format!(r#"<a:buFont typeface="+mj-lt"/><a:buAutoNum type="{tipo}"/>"#);
                }
                marl = izquierda + fuera + if etiqueta != 0 { dentro } else { 0.0 };
                if etiqueta != 0 {
                    sangria = -dentro;
                }
            }
            let alinear = match doc.prop_parrafo(estilo, |p| p.val(1)) {
                Some(Valor::Num(0)) => Some("l"),
                Some(Valor::Num(1)) => Some("r"),
                Some(Valor::Num(2)) => Some("ctr"),
                Some(Valor::Num(3)) => Some("just"),
                _ => None,
            };
            let mut atributos = format!(
                r#"{}marL="{}" indent="{}""#,
                alinear.map_or(String::new(), |a| format!(r#"algn="{a}" "#)),
                emu(maximo(0.0, marl)),
                emu(sangria)
            );
            if verdad(derecha) {
                atributos.push_str(&format!(r#" marR="{}""#, emu(maximo(0.0, derecha))));
            }
            let mut interior = String::new();
            if espaciado.existe() {
                let modo = espaciado.num(1).unwrap_or(0);
                let cantidad = espaciado.float(2).unwrap_or(1.0);
                if modo == 0 {
                    interior.push_str(&format!(r#"<a:lnSpc><a:spcPct val="{}"/></a:lnSpc>"#, pct(cantidad)));
                } else if modo != 4 {
                    interior.push_str(&format!(r#"<a:lnSpc><a:spcPts val="{}"/></a:lnSpc>"#, num(maximo(0.0, redondear(cantidad * k * 100.0)))));
                }
            }
            interior.push_str(&format!(
                r#"<a:spcBef><a:spcPts val="{}"/></a:spcBef><a:spcAft><a:spcPts val="{}"/></a:spcAft>{vineta}"#,
                num(maximo(0.0, redondear(antes * k * 100.0))),
                num(maximo(0.0, redondear(despues * k * 100.0)))
            ));
            // Cada trozo con su estilo de carácter; un salto de línea dentro del párrafo es <a:br>.
            let mut palabras: Vec<Palabra> = Vec::new();
            let mut mas_alto = 0.0;
            let mut runs = String::new();
            let estilos_de = |desde: usize| -> Vec<u64> {
                [entrada_en(&estilos_car, desde as u64).and_then(|f| f.valor), estilo].into_iter().flatten().collect()
            };
            let mut trozo = |tr: &mut Self, desde: usize, hasta: usize| {
                if hasta <= desde {
                    return;
                }
                let mut pieza: Vec<u16> = Vec::new();
                for (i, u) in todo.iter().enumerate().take(hasta).skip(desde) {
                    if *u != 0xfffc {
                        pieza.push(*u);
                    } else if doc.obj(adjuntos.iter().find(|f| f.en == i as u64).and_then(|f| f.valor)).is_some_and(|o| o.tipo == Some(T_NUMBER)) {
                        pieza.extend(tr.pagina.to_string().encode_utf16());
                    }
                }
                let props = tr.propiedades_run(&estilos_de(desde), k, opacidad);
                mas_alto = maximo(mas_alto, props.puntos);
                if pieza.iter().any(|u| !es_blanco(*u)) {
                    visible = true;
                }
                // `/(\S+)(\s*)/g`
                let mut i = 0;
                while i < pieza.len() {
                    while i < pieza.len() && es_blanco(pieza[i]) {
                        i += 1;
                    }
                    let ini = i;
                    while i < pieza.len() && !es_blanco(pieza[i]) {
                        i += 1;
                    }
                    if ini == i {
                        break;
                    }
                    let fin_palabra = i;
                    while i < pieza.len() && es_blanco(pieza[i]) {
                        i += 1;
                    }
                    let ancho: f64 = char::decode_utf16(pieza[ini..fin_palabra].iter().copied()).fold(0.0, |s, c| s + glifo(c.ok()));
                    palabras.push(Palabra {
                        ancho: ancho * if props.pesado { 1.07 } else { 1.0 },
                        espacio: 0.28 * (i - fin_palabra) as f64,
                        tam: props.puntos / k,
                    });
                }
                for (n, linea) in pieza.split(|u| *u == 0x2028 || *u == 0x0b).enumerate() {
                    if n > 0 {
                        runs.push_str(&format!("<a:br><a:rPr {}>{}</a:rPr></a:br>", props.attrs, props.interior));
                    }
                    if !linea.is_empty() {
                        runs.push_str(&format!("<a:r><a:rPr {}>{}</a:rPr><a:t>{}</a:t></a:r>", props.attrs, props.interior, escapar(&String::from_utf16_lossy(linea))));
                    }
                }
            };
            let mut corte = a;
            for f in &estilos_car {
                if f.en <= a as u64 || f.en >= b as u64 {
                    continue;
                }
                let en = usize::try_from(f.en).unwrap_or(usize::MAX);
                trozo(self, corte, en);
                corte = en;
            }
            trozo(self, corte, b);
            let fin = self.propiedades_run(&estilos_de(a.max(b.saturating_sub(1))), k, opacidad);
            metricas.push(Metrica {
                tam: o(mas_alto, fin.puntos) / k,
                palabras,
                margen: maximo(0.0, marl) + maximo(0.0, derecha),
                razon: if espaciado.existe() && espaciado.num(1).unwrap_or(0) == 0 { espaciado.float(2).unwrap_or(1.0) } else { 1.0 },
                antes,
                despues,
            });
            salida.push_str(&format!("<a:p><a:pPr {atributos}>{interior}</a:pPr>{runs}<a:endParaRPr {}>{}</a:endParaRPr></a:p>", fin.attrs, fin.interior));
            a = b + 1;
            b += 1;
        }
        Parrafos { xml: salida, visible, metricas }
    }

    fn forma(&mut self, obj: &Objeto) -> String {
        let doc = self.doc;
        let info = if obj.tipo == Some(T_PLACEHOLDER) { obj.datos.msg(1) } else { obj.datos.clone() };
        let con_texto = obj.tipo == Some(T_PLACEHOLDER) || obj.tipo == Some(T_SHAPE_INFO);
        let cuerpo = if con_texto || obj.tipo == Some(T_LINE) { info.msg(1) } else { info.clone() };
        let mut g = geometria(&cuerpo.msg(1));
        let estilo = cuerpo.referencia(2);
        let opacidad = doc.prop_dibujo(estilo, |p| p.float(3)).unwrap_or(1.0);
        let fuente = cuerpo.msg(3);
        if fuente.bool(1).unwrap_or(false) {
            g.flags |= 4;
        }
        if fuente.bool(2).unwrap_or(false) {
            g.flags |= 8;
        }
        let mut texto = String::new();
        let almacen = if con_texto { doc.obj(info.referencia(4)).or_else(|| doc.obj(info.referencia(3))) } else { None };
        if let Some(almacen) = almacen.filter(|a| a.tipo == Some(T_STORAGE)) {
            let fallback = doc.prop_diseno(estilo, |p| p.referencia(10));
            let mut parrafos = self.parrafos_xml(&almacen.datos, 1.0, opacidad, fallback);
            if parrafos.visible {
                self.parrafos_de.insert(obj.id, parrafos.metricas.iter().enumerate().filter(|(_, m)| !m.palabras.is_empty()).map(|(i, _)| i).collect());
                let relleno = doc.prop_diseno(estilo, |p| opt(p.msg(6))).unwrap_or_else(Mensaje::nulo);
                let [li, ti, ri, bi] = [1, 2, 3, 4].map(|f| relleno.float(f).unwrap_or(4.0));
                let ancla = doc.prop_diseno(estilo, |p| p.val(2));
                let util = maximo(10.0, g.w - li - ri);
                let mut k = 1.0;
                if g.flags & 2 == 0 || !verdad(g.h) {
                    // Sin alto, Keynote lo calcula al dibujar, y su «y» es por donde se ancla: arriba, al centro o abajo.
                    let alto = altura_texto(&parrafos.metricas, util, 1.0) + ti + bi;
                    if ancla == Some(Valor::Num(1)) {
                        g.y -= alto / 2.0;
                    } else if ancla == Some(Valor::Num(2)) {
                        g.y -= alto;
                    }
                    g.h = alto;
                } else if doc.prop_diseno(estilo, |p| p.bool(1)) == Some(true) {
                    // «Encoger para que quepa»: se escribe ya encogido, porque no todo lo que dibuja un .pptx lo calcula.
                    while k > 0.3 && altura_texto(&parrafos.metricas, util, k) > g.h - ti - bi {
                        if vencido() {
                            break;
                        }
                        k -= 0.02;
                    }
                    if k < 1.0 {
                        parrafos = self.parrafos_xml(&almacen.datos, k, opacidad, fallback);
                    }
                }
                let envoltura = if g.flags & 1 != 0 && verdad(g.w) { "square" } else { "none" };
                // Con interlineado menor que 1, un .pptx sube también la primera línea; Keynote, no.
                let (tam, razon) = parrafos.metricas.first().map_or((f64::NAN, f64::NAN), |m| (m.tam, m.razon));
                let alzar = maximo(0.0, 1.0 - razon) * tam * k * 1.2;
                let anclaje = match ancla {
                    Some(Valor::Num(1)) => "ctr",
                    Some(Valor::Num(2)) => "b",
                    _ => "t",
                };
                texto = format!(
                    r#"<p:txBody><a:bodyPr wrap="{envoltura}" lIns="{}" tIns="{}" rIns="{}" bIns="{}" rtlCol="0" anchor="{anclaje}"><a:noAutofit/></a:bodyPr><a:lstStyle/>{}</p:txBody>"#,
                    emu(li),
                    emu(ti + alzar),
                    emu(ri),
                    emu(bi),
                    parrafos.xml
                );
            }
        }
        let relleno = doc.prop_dibujo(estilo, |p| opt(p.msg(1))).unwrap_or_else(Mensaje::nulo);
        let trazo = doc.prop_dibujo(estilo, |p| opt(p.msg(2))).unwrap_or_else(Mensaje::nulo);
        let parte_relleno = self.relleno_xml(&relleno, opacidad, g.w, g.h);
        let cabeza = doc.prop_dibujo(estilo, |p| opt(p.msg(6))).unwrap_or_else(Mensaje::nulo);
        let cola = doc.prop_dibujo(estilo, |p| opt(p.msg(7))).unwrap_or_else(Mensaje::nulo);
        let parte_linea = linea_xml(&trazo, opacidad, &cabeza, &cola);
        if texto.is_empty() && parte_relleno == NO_FILL && parte_linea == NO_LINE {
            return String::new();
        }
        let sombra = doc.prop_dibujo(estilo, |p| opt(p.msg(4))).unwrap_or_else(Mensaje::nulo);
        let etiqueta = self.nombre_tag();
        format!(
            "<p:sp><p:nvSpPr>{etiqueta}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{}{}{parte_relleno}{parte_linea}{}</p:spPr>{}</p:sp>",
            xfrm(&g, ""),
            geom_xml(&fuente, g.w, g.h),
            sombra_xml(&sombra),
            if texto.is_empty() { EMPTY_BODY } else { &texto }
        )
    }

    /// Lo que no se traduce: ese trozo de la miniatura, encima de todo (ya trae dibujado lo que tuviera encima).
    fn de_miniatura(&mut self, dibujable: &Mensaje, origen: (f64, f64)) -> String {
        let id = self.enlace(self.miniatura);
        if !self.soft.contains(&self.pagina) {
            self.soft.push(self.pagina);
        }
        let Some(id) = id else { return String::new() };
        let g = geometria(dibujable);
        let (x, y) = (g.x + o(origen.0, 0.0), g.y + o(origen.1, 0.0));
        let (ancho, alto) = (self.doc.ancho, self.doc.alto);
        let etiqueta = self.nombre_tag();
        self.superpuestos.push(format!(
            r#"<p:pic><p:nvPicPr>{etiqueta}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{id}"/><a:srcRect l="{}" t="{}" r="{}" b="{}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>{RECT}</p:spPr></p:pic>"#,
            pct(x / ancho),
            pct(y / alto),
            pct(1.0 - (x + g.w) / ancho),
            pct(1.0 - (y + g.h) / alto),
            emu(x),
            emu(y),
            emu(g.w),
            emu(g.h)
        ));
        String::new()
    }

    fn imagen(&mut self, obj: &Objeto, origen: (f64, f64)) -> String {
        let doc = self.doc;
        if obj.tipo == Some(T_MOVIE) && obj.datos.bool(9) == Some(true) {
            return String::new(); // solo sonido
        }
        let dibujable = obj.datos.msg(1);
        let g = geometria(&dibujable);
        let dato = |campo: i32| obj.datos.msg(campo).num(1);
        let no_raster = |id: Option<u64>| {
            id.and_then(|i| doc.datos.get(&i)).is_some_and(|n| {
                let n = n.to_ascii_lowercase();
                [".heic", ".heif", ".pdf"].iter().any(|e| n.ends_with(e))
            })
        };
        let mut id_dato = if obj.tipo == Some(T_MOVIE) { dato(15) } else { dato(15).or_else(|| dato(17)).or_else(|| dato(11)).or_else(|| dato(13)).or_else(|| dato(12)) };
        if no_raster(id_dato) {
            id_dato = dato(12);
        }
        let id = if no_raster(id_dato) { None } else { self.enlace(id_dato) };
        let Some(id) = id else { return self.de_miniatura(&dibujable, origen) };
        let estilo = obj.datos.referencia(3);
        let opacidad = doc.prop_propia(estilo, |p| p.float(2)).unwrap_or(1.0);
        let trazo = doc.prop_propia(estilo, |p| opt(p.msg(1)));
        let mut recorte = String::new();
        let mut marco = g;
        let mut geom = RECT.to_string();
        if let Some(mascara) = doc.obj(obj.datos.referencia(5)).filter(|m| m.tipo == Some(T_MASK)) {
            // La máscara va en las coordenadas de la imagen, y lo visible es esa ventana; el giro es alrededor del centro de la imagen.
            let m = geometria(&mascara.datos.msg(1));
            let [l, t, r, b] = [m.x / g.w, m.y / g.h, 1.0 - (m.x + m.w) / g.w, 1.0 - (m.y + m.h) / g.h];
            if [l, t, r, b].iter().any(|v| v.abs() > 1e-3) {
                recorte = format!(r#"<a:srcRect l="{}" t="{}" r="{}" b="{}"/>"#, pct(l), pct(t), pct(r), pct(b));
                let (dx, dy) = (m.x + m.w / 2.0 - g.w / 2.0, m.y + m.h / 2.0 - g.h / 2.0);
                let giro = -g.angulo * std::f64::consts::PI / 180.0;
                marco = Geo {
                    x: g.x + g.w / 2.0 + dx * giro.cos() - dy * giro.sin() - m.w / 2.0,
                    y: g.y + g.h / 2.0 + dx * giro.sin() + dy * giro.cos() - m.h / 2.0,
                    w: m.w,
                    h: m.h,
                    ..g
                };
            }
            geom = geom_xml(&mascara.datos.msg(2), m.w, m.h);
        }
        let etiqueta = self.nombre_tag();
        let alfa = if opacidad < 0.999 { format!(r#"<a:alphaModFix amt="{}"/>"#, pct(opacidad)) } else { String::new() };
        let borde = trazo.map(|t| linea_xml(&t, opacidad, &Mensaje::nulo(), &Mensaje::nulo())).unwrap_or_default();
        let sombra = doc.prop_propia(estilo, |p| opt(p.msg(3))).unwrap_or_else(Mensaje::nulo);
        format!(
            r#"<p:pic><p:nvPicPr>{etiqueta}<p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{id}">{alfa}</a:blip>{recorte}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}{geom}{borde}{}</p:spPr></p:pic>"#,
            xfrm(&marco, ""),
            sombra_xml(&sombra)
        )
    }

    /// Un gráfico sencillo, con formas (grafico.rs). Si no se sabe dibujar, sale de la miniatura.
    fn grafico(&mut self, obj: &Objeto, dibujable: &Mensaje) -> String {
        let doc = self.doc;
        let info = obj.datos.msg(10000);
        let Some(forma) = tipo_grafico(info.num(1)) else { return String::new() };
        let rejilla = info.msg(7);
        if !rejilla.existe() {
            return String::new();
        }
        let filas: Vec<Vec<Option<f64>>> = rejilla.msgs(3).iter().map(|fila| fila.msgs(1).iter().map(|v| v.double(1)).collect()).collect();
        let tabla = series_de(&filas, &rejilla.textos(1), &rejilla.textos(2), info.num(5) == Some(1));
        if !tabla.series.iter().any(|s| s.valores.iter().any(|v| v.is_some_and(f64::is_finite))) {
            return String::new();
        }
        let clase = forma.clase;
        use grafico::Clase;
        // (relleno, trazo, etiqueta, mostrar)
        let (campo_relleno, campo_trazo, campo_etiqueta, campo_mostrar): (Option<i32>, Option<i32>, i32, i32) = match clase {
            Clase::Pastel => (Some(17), None, 23, 44),
            Clase::Columna => (Some(13), None, 19, 39),
            Clase::Barra => (Some(12), None, 19, 39),
            Clase::Area => (Some(11), None, 18, 38),
            Clase::Linea => (None, Some(48), 21, 42),
        };
        let propio = |id: Option<u64>, leer: &dyn Fn(&Mensaje) -> Option<Mensaje>| {
            doc.heredar(id, |d, _| {
                let p = d.msg(10000);
                if p.existe() { leer(&p) } else { None }
            })
        };
        let propio_f = |id: Option<u64>, campo: i32| doc.heredar(id, |d, _| {
            let p = d.msg(10000);
            if p.existe() { p.float(campo) } else { None }
        });
        let propio_v = |id: Option<u64>, campo: i32| doc.heredar(id, |d, _| {
            let p = d.msg(10000);
            if p.existe() { p.val(campo) } else { None }
        });
        let propio_b = |id: Option<u64>, campo: i32| doc.heredar(id, |d, _| {
            let p = d.msg(10000);
            if p.existe() { p.bool(campo) } else { None }
        });
        let ralo = |campo: i32| -> HashMap<u64, Option<u64>> {
            info.msg(campo).msgs(2).iter().filter_map(|e| Some((e.num(1)?, e.referencia(2)))).collect()
        };
        let tema = info.referencias(17);
        let (privados, no_estilos) = (ralo(18), ralo(19));
        let estilo_de = |i: usize| privados.get(&(i as u64)).copied().flatten().or_else(|| tema.get(i % tema.len().max(1)).copied().flatten());
        let estilos_parrafo = info.referencias(20);
        let letras = |tr: &mut Self, indice: Option<Valor>| {
            let n = match indice {
                Some(Valor::Num(n)) => usize::try_from(n).unwrap_or(usize::MAX),
                _ => 0,
            };
            let lista: Vec<u64> = estilos_parrafo.get(n).copied().flatten().into_iter().collect();
            tr.propiedades_run(&lista, 1.0, 1.0)
        };
        let letras_serie: Vec<Run> = (0..tabla.series.len()).map(|i| {
            let indice = propio_v(estilo_de(i), campo_etiqueta);
            letras(self, indice)
        }).collect();
        let sencillo = doc.obj(info.referencia(10)).map(|o| o.datos.msg(10000)).unwrap_or_else(Mensaje::nulo);
        let estilo_categoria = info.referencias(15).first().copied().flatten();
        let categoria_sencilla = doc.obj(info.referencias(16).first().copied().flatten()).map(|o| o.datos.msg(10000)).unwrap_or_else(Mensaje::nulo);
        let estilo_valor = info.referencias(13).first().copied().flatten();
        let letras_categoria = { let i = propio_v(estilo_categoria, 6); letras(self, i) };
        let leyenda_caja = info.msg(3);
        let letras_titulo = { let i = propio_v(info.referencia(9), 20); letras(self, i) };
        let letras_leyenda = { let i = propio_v(info.referencia(11), 2); letras(self, i) };
        let g = geometria(dibujable);
        let serie_de = |i: usize, s: &Serie| {
            let detalles = doc.obj(no_estilos.get(&(i as u64)).copied().flatten()).map(|o| o.datos.msg(10000)).unwrap_or_else(Mensaje::nulo);
            Serie {
                etiquetas: detalles.bool(campo_mostrar).unwrap_or(false),
                porcentaje: detalles.msg(99).val(1) == Some(Valor::Num(258)),
                explosion: detalles.float(147),
                simbolo: clase == Clase::Linea && detalles.bool(33) != Some(false),
                ..s.clone()
            }
        };
        let especificacion = Especificacion {
            forma,
            w: g.w,
            h: g.h,
            categorias: tabla.categorias.clone(),
            series: tabla.series.iter().enumerate().map(|(i, s)| serie_de(i, s)).collect(),
            dataset: info.num(21).unwrap_or(0),
            inicio: sencillo.float(19),
            interior: sencillo.float(27),
            sep_barras: propio_f(info.referencia(9), 16),
            sep_juegos: propio_f(info.referencia(9), 17),
            rejilla: propio_b(estilo_valor, 28) != Some(false),
            nombres: categoria_sencilla.bool(9) != Some(false),
            titulo: if sencillo.bool(21) == Some(true) { sencillo.texto(23).unwrap_or_default() } else { String::new() },
            leyenda: if sencillo.bool(20) == Some(true) && leyenda_caja.existe() {
                Some(Leyenda {
                    x: leyenda_caja.msg(1).float(1).unwrap_or(0.0),
                    y: leyenda_caja.msg(1).float(2).unwrap_or(0.0),
                    w: leyenda_caja.msg(2).float(1).unwrap_or(0.0),
                    h: leyenda_caja.msg(2).float(2).unwrap_or(0.0),
                })
            } else {
                None
            },
            tam_valor: letras_serie.first().map_or(12.0, |l| l.puntos),
            tam_categoria: letras_categoria.puntos,
            tam_titulo: letras_titulo.puntos,
            tam_leyenda: letras_leyenda.puntos,
        };
        let marcas = disponer_grafico(&especificacion);
        let pintar = |tr: &mut Self, i: usize| -> String {
            let relleno = campo_relleno.and_then(|c| propio(estilo_de(i), &|p| opt(p.msg(c))));
            if let Some(r) = relleno {
                return tr.relleno_xml(&r, 1.0, g.w, g.h);
            }
            let trazo = campo_trazo.and_then(|c| propio(estilo_de(i), &|p| opt(p.msg(c))));
            format!("<a:solidFill>{}</a:solidFill>", color_xml(&trazo.unwrap_or_else(Mensaje::nulo).msg(1), 1.0))
        };
        let caja = |x: f64, y: f64, w: f64, h: f64| format!(r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#, emu(x), emu(y), emu(w), emu(h));
        let sp = |tr: &mut Self, sp_pr: &str, cuerpo: &str| {
            let etiqueta = tr.nombre_tag();
            format!("<p:sp><p:nvSpPr>{etiqueta}<p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{cuerpo}</p:sp>")
        };
        let poligono = |tr: &mut Self, puntos: &[(f64, f64)], relleno: &str, linea: &str, cerrado: bool| {
            let Some(primero) = puntos.first() else {
                fallar("Un gráfico sin puntos.");
                return String::new();
            };
            let x = puntos.iter().fold(f64::INFINITY, |a, p| minimo(a, p.0));
            let y = puntos.iter().fold(f64::INFINITY, |a, p| minimo(a, p.1));
            let w = maximo(0.01, puntos.iter().fold(f64::NEG_INFINITY, |a, p| maximo(a, p.0)) - x);
            let h = maximo(0.01, puntos.iter().fold(f64::NEG_INFINITY, |a, p| maximo(a, p.1)) - y);
            let pt = |p: &(f64, f64)| format!(r#"<a:pt x="{}" y="{}"/>"#, emu(p.0 - x), emu(p.1 - y));
            let mut camino = format!("<a:moveTo>{}</a:moveTo>", pt(primero));
            for p in &puntos[1..] {
                camino.push_str(&format!("<a:lnTo>{}</a:lnTo>", pt(p)));
            }
            if cerrado {
                camino.push_str("<a:close/>");
            }
            sp(tr, &format!("{}{}{relleno}{linea}", caja(x, y, w, h), personalizada(w, h, &camino)), EMPTY_BODY)
        };
        let linea_rejilla = propio(estilo_valor, &|p| opt(p.msg(17)));
        let mut dentro = String::new();
        for m in &marcas {
            if vencido() {
                break;
            }
            match m {
                Marca::Forma { serie, puntos } => {
                    let pintura = pintar(self, *serie);
                    dentro.push_str(&poligono(self, puntos, &pintura, NO_LINE, true));
                }
                Marca::Regla { puntos } => {
                    let linea = linea_rejilla.as_ref().map_or(NO_LINE.to_string(), |l| linea_xml(l, 1.0, &Mensaje::nulo(), &Mensaje::nulo()));
                    dentro.push_str(&poligono(self, puntos, NO_FILL, &linea, false));
                }
                Marca::Linea { serie, puntos } => {
                    let trazo = campo_trazo.and_then(|c| propio(estilo_de(*serie), &|p| opt(p.msg(c))));
                    let linea = trazo.map_or(NO_LINE.to_string(), |t| linea_xml(&t, 1.0, &Mensaje::nulo(), &Mensaje::nulo()));
                    dentro.push_str(&poligono(self, puntos, NO_FILL, &linea, false));
                }
                Marca::Punto { serie, x, y } => {
                    let tam = propio_f(estilo_de(*serie), 71).unwrap_or(5.0);
                    let relleno = propio(estilo_de(*serie), &|p| opt(p.msg(56)));
                    let pintura = match relleno {
                        Some(r) => self.relleno_xml(&r, 1.0, 0.0, 0.0),
                        None => pintar(self, *serie),
                    };
                    dentro.push_str(&sp(self, &format!(r#"{}<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom>{pintura}{NO_LINE}"#, caja(x - tam / 2.0, y - tam / 2.0, tam, tam)), EMPTY_BODY));
                }
                Marca::Muestra { serie, x, y, tam } => {
                    let pintura = pintar(self, *serie);
                    dentro.push_str(&sp(self, &format!("{}{RECT}{pintura}{NO_LINE}", caja(*x, y - tam / 2.0, *tam, *tam)), EMPTY_BODY));
                }
                Marca::Etiqueta { serie, rol, x, y, texto, alinear } => {
                    let props = match rol {
                        Rol::Serie => letras_serie.get(*serie),
                        Rol::Categoria => Some(&letras_categoria),
                        Rol::Titulo => Some(&letras_titulo),
                        Rol::Leyenda => Some(&letras_leyenda),
                    };
                    let Some(props) = props else { continue };
                    let (ancho, alto) = (240.0, props.puntos * 1.5);
                    let px = match alinear {
                        Alinear::Inicio => *x,
                        Alinear::Fin => x - ancho,
                        Alinear::Centro => x - ancho / 2.0,
                    };
                    let al = match alinear {
                        Alinear::Inicio => "l",
                        Alinear::Fin => "r",
                        Alinear::Centro => "ctr",
                    };
                    let cuerpo = format!(
                        r#"<p:txBody><a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0" anchor="ctr"><a:noAutofit/></a:bodyPr><a:lstStyle/><a:p><a:pPr algn="{al}"><a:buNone/></a:pPr><a:r><a:rPr {}>{}</a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody>"#,
                        props.attrs,
                        props.interior,
                        escapar(texto)
                    );
                    dentro.push_str(&sp(self, &format!("{}{RECT}{NO_FILL}", caja(px, y - alto / 2.0, ancho, alto)), &cuerpo));
                }
            }
        }
        let etiqueta = self.nombre_tag();
        format!(
            r#"<p:grpSp><p:nvGrpSpPr>{etiqueta}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>{dentro}</p:grpSp>"#,
            xfrm(&g, &format!(r#"<a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/>"#, emu(g.w), emu(g.h)))
        )
    }

    fn dibujar(&mut self, id: Option<u64>, profundidad: u32, origen: (f64, f64)) -> String {
        let doc = self.doc;
        let Some(obj) = doc.obj(id) else { return String::new() };
        if profundidad > 32 || vencido() {
            return String::new();
        }
        let tipo = obj.tipo;
        if [T_PLACEHOLDER, T_SHAPE_INFO, T_SHAPE, T_LINE].iter().any(|t| tipo == Some(*t)) {
            return self.forma(obj);
        }
        if tipo == Some(T_IMAGE) || tipo == Some(T_MOVIE) {
            return self.imagen(obj, origen);
        }
        let dibujable = obj.datos.msg(1);
        if !dibujable.msg(1).existe() {
            return String::new();
        }
        if tipo == Some(T_CHART) {
            let dibujado = self.grafico(obj, &dibujable);
            if !dibujado.is_empty() {
                return dibujado;
            }
        }
        if tipo != Some(T_GROUP) {
            return self.de_miniatura(&dibujable, origen);
        }
        let g = geometria(&dibujable);
        let dentro = (o(origen.0, 0.0) + g.x, o(origen.1, 0.0) + g.y);
        let mut hijos = String::new();
        for hijo in obj.datos.referencias(2) {
            hijos.push_str(&self.dibujar(hijo, profundidad + 1, dentro));
        }
        if hijos.is_empty() {
            return String::new();
        }
        let etiqueta = self.nombre_tag();
        format!(
            r#"<p:grpSp><p:nvGrpSpPr>{etiqueta}<p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr>{}</p:grpSpPr>{hijos}</p:grpSp>"#,
            xfrm(&g, &format!(r#"<a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/>"#, emu(g.w), emu(g.h)))
        )
    }

    fn hacer_lamina(&mut self, nodo: &Objeto, pagina: u32) -> Option<Lamina> {
        let doc = self.doc;
        self.pagina = pagina;
        self.sig_id = 2;
        self.enlaces = Vec::new();
        self.superpuestos = Vec::new();
        self.spids = HashMap::new();
        self.parrafos_de = HashMap::new();
        self.miniatura = nodo.datos.msg(16).num(1);
        let lamina = doc.obj(nodo.datos.referencia(2))?;
        let plantilla = doc.obj(lamina.datos.referencia(17));
        let plantilla_datos = plantilla.map_or_else(Mensaje::nulo, |p| p.datos.clone());
        let estilos = [lamina.datos.referencia(1), plantilla_datos.referencia(1)];
        let de_lamina = |leer: &dyn Fn(&Mensaje) -> Option<Mensaje>| estilos.iter().find_map(|id| doc.prop_propia(*id, leer));
        // De la plantilla salen sus objetos, debajo; sus lugares (título, cuerpo, la imagen de muestra, que lleva etiqueta) no,
        // porque cada diapositiva tiene los suyos.
        let muestras: HashSet<Option<u64>> = plantilla_datos.msgs(28).iter().map(|e| e.referencia(2)).collect();
        let mut arbol = String::new();
        for id in plantilla_datos.referencias(42) {
            if doc.obj(id).map(|o| o.tipo) != Some(Some(T_PLACEHOLDER)) && !muestras.contains(&id) {
                arbol.push_str(&self.dibujar(id, 0, (0.0, 0.0)));
            }
        }
        for id in lamina.datos.referencias(42) {
            let obj = doc.obj(id);
            if let Some(o) = obj.filter(|o| o.tipo == Some(T_PLACEHOLDER)) {
                let clase = o.datos.num(2).unwrap_or(0);
                let oculto = if clase == 1 {
                    !nodo.datos.bool(18).unwrap_or(false)
                } else {
                    let campo = match clase {
                        2 => Some(4),
                        3 => Some(5),
                        4 => Some(7),
                        _ => None,
                    };
                    campo.is_some_and(|c| estilos.iter().find_map(|e| doc.prop_propia(*e, |p| p.bool(c))) == Some(false))
                };
                if oculto {
                    continue;
                }
            }
            let dibujado = self.dibujar(id, 0, (0.0, 0.0));
            arbol.push_str(&dibujado);
            if let (false, Some(id)) = (dibujado.is_empty(), id) {
                self.spids.insert(id, self.sig_id - 1); // el último número que se dio es el suyo: lo de un grupo va antes que él
            }
        }
        let fondo = de_lamina(&|p| opt(p.msg(1)));
        let (ancho, alto) = (doc.ancho, doc.alto);
        let bg = match fondo {
            Some(f) => self.relleno_xml(&f, 1.0, ancho, alto),
            None => NO_FILL.to_string(),
        };
        let blanco = r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#;
        let oculta = if nodo.datos.bool(4).unwrap_or(false) { r#" show="0""# } else { "" };
        let timing = timing_xml(&clics_de(doc, &lamina.datos, &self.spids, &self.parrafos_de));
        let xml = format!(
            "{HEAD}<p:sld {NS}{oculta}><p:cSld><p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg><p:spTree>{TREE}{arbol}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{timing}</p:sld>",
            if bg == NO_FILL { blanco } else { &bg },
            self.superpuestos.concat()
        );
        Some(Lamina { xml, enlaces: std::mem::take(&mut self.enlaces) })
    }
}

fn tipo_imagen(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "tif" | "tiff" => "image/tiff",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

fn es_saltado(nombre: &str) -> bool {
    let n = nombre.to_ascii_lowercase();
    [".mov", ".mp4", ".m4v", ".m4a", ".mp3", ".aac", ".wav"].iter().any(|e| n.ends_with(e))
}

// `^Data\/.*-(\d+)\.[^.]+$`
fn id_de_dato(nombre: &str) -> Option<u64> {
    let resto = nombre.strip_prefix("Data/")?;
    let punto = resto.rfind('.')?;
    if punto + 1 >= resto.len() {
        return None;
    }
    let antes = &resto[..punto];
    let digitos = antes.bytes().rev().take_while(u8::is_ascii_digit).count();
    let guion = antes.len().checked_sub(digitos + 1)?;
    if digitos == 0 || antes.as_bytes()[guion] != b'-' || antes[..guion].contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    antes[guion + 1..].parse().ok()
}

/// Lee un `.key` y da el `.pptx` y las diapositivas que salen de la miniatura. Se rinde al pasarse de `limite`.
pub fn keynote_a_pptx(ruta: &Path, limite: Instant) -> Result<(Vec<u8>, Vec<u32>), String> {
    let _guardia = Guardia::nueva(limite);
    let resultado = traducir(ruta);
    match (resultado, fallo()) {
        (_, Some(e)) | (Err(e), None) => Err(e),
        (Ok(r), None) => Ok(r),
    }
}

fn traducir(ruta: &Path) -> Result<(Vec<u8>, Vec<u32>), String> {
    let partes = leer_zip_en_orden(ruta, |n| !es_saltado(n))?;
    if !partes.iter().any(|(n, _)| n == "Index/Document.iwa") {
        return Err("No trae Index/Document.iwa: con contraseña, o de una versión muy antigua.".into());
    }
    let objetos = leer_objetos(&partes)?;
    let mostrar = objetos.lista().iter().find(|o| o.tipo == Some(T_SHOW)).ok_or("No trae la presentación.")?.clone();
    let tamano = mostrar.datos.msg(4);
    let (ancho, alto) = (o(tamano.float(1).unwrap_or(0.0), 1024.0), o(tamano.float(2).unwrap_or(0.0), 768.0));
    // Los archivos de Data/, por su identificador: lo dice el paquete; si no, va al final del nombre.
    let mut datos: HashMap<u64, String> = HashMap::new();
    let mut indice: HashMap<String, usize> = HashMap::new();
    for (i, (nombre, _)) in partes.iter().enumerate() {
        indice.insert(nombre.clone(), i);
        if let Some(id) = id_de_dato(nombre) {
            datos.insert(id, nombre.clone());
        }
    }
    if let Some(paquete) = objetos.lista().iter().find(|o| o.tipo == Some(T_PACKAGE)) {
        for d in paquete.datos.msgs(4) {
            let nombre = format!("Data/{}", d.texto(4).filter(|t| !t.is_empty()).or_else(|| d.texto(3)).unwrap_or_else(|| "undefined".into()));
            if let (true, Some(id)) = (indice.contains_key(&nombre), d.num(1)) {
                datos.insert(id, nombre);
            }
        }
    }
    let doc = Doc { objetos, partes, indice, datos, ancho, alto };
    let mut tr = Tr {
        doc: &doc,
        medios: Vec::new(),
        soft: Vec::new(),
        pagina: 0,
        sig_id: 2,
        enlaces: Vec::new(),
        superpuestos: Vec::new(),
        spids: HashMap::new(),
        parrafos_de: HashMap::new(),
        miniatura: None,
    };
    // En orden, con las diapositivas agrupadas debajo de la suya. El número es el que se ve: las ocultas no cuentan.
    let mut laminas: Vec<Lamina> = Vec::new();
    let mut visto: HashSet<u64> = HashSet::new();
    let mut pagina = 0u32;
    let mut pila: Vec<Option<u64>> = mostrar.datos.msg(3).referencias(2);
    pila.reverse();
    while let Some(id) = pila.pop() {
        if vencido() {
            return Err(fallo().unwrap_or_default());
        }
        let Some(nodo) = doc.obj(id) else { continue };
        if !visto.insert(nodo.id) {
            continue;
        }
        if doc.obj(nodo.datos.referencia(2)).is_some() {
            if !nodo.datos.bool(4).unwrap_or(false) {
                pagina += 1;
            }
            if let Some(l) = tr.hacer_lamina(nodo, pagina.max(1)) {
                laminas.push(l);
            }
        }
        pila.extend(nodo.datos.referencias(1).into_iter().rev());
    }
    if let Some(e) = fallo() {
        return Err(e);
    }
    if laminas.is_empty() {
        return Err("No trae diapositivas.".into());
    }
    let mut tipos: Vec<&str> = Vec::new();
    for (n, _) in &tr.medios {
        let ext = n.rsplit('.').next().unwrap_or("");
        if !tipos.contains(&ext) {
            tipos.push(ext);
        }
    }
    let tipos_imagen: String = tipos.iter().map(|e| format!(r#"<Default Extension="{e}" ContentType="{}"/>"#, tipo_imagen(e))).collect();
    let ids: String = (0..laminas.len()).map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 256 + i, 10 + i)).collect();
    let presentacion = format!(
        r#"{HEAD}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#,
        emu(ancho),
        emu(alto)
    );
    let rel = |id: String, tipo: &str, destino: String| -> Relacion { (id, tipo.to_string(), destino) };
    let mut rels_presentacion = vec![rel("rId1".into(), "slideMaster", "slideMasters/slideMaster1.xml".into()), rel("rId2".into(), "theme", "theme/theme1.xml".into())];
    for i in 0..laminas.len() {
        rels_presentacion.push(rel(format!("rId{}", 10 + i), "slide", format!("slides/slide{}.xml", i + 1)));
    }
    let mut archivos: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), tipos_de_contenido(laminas.len(), &tipos_imagen).into_bytes()),
        ("_rels/.rels".into(), rels(&[rel("rId1".into(), "officeDocument", "ppt/presentation.xml".into())]).into_bytes()),
        ("ppt/presentation.xml".into(), presentacion.into_bytes()),
        ("ppt/_rels/presentation.xml.rels".into(), rels(&rels_presentacion).into_bytes()),
        ("ppt/slideMasters/slideMaster1.xml".into(), patron().as_bytes().to_vec()),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
            rels(&[rel("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into()), rel("rId2".into(), "theme", "../theme/theme1.xml".into())]).into_bytes(),
        ),
        ("ppt/slideLayouts/slideLayout1.xml".into(), diseno().as_bytes().to_vec()),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
            rels(&[rel("rId1".into(), "slideMaster", "../slideMasters/slideMaster1.xml".into())]).into_bytes(),
        ),
        ("ppt/theme/theme1.xml".into(), tema().as_bytes().to_vec()),
    ];
    for (i, l) in laminas.iter().enumerate() {
        archivos.push((format!("ppt/slides/slide{}.xml", i + 1), l.xml.clone().into_bytes()));
        let mut lista = vec![rel("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into())];
        lista.extend(l.enlaces.iter().map(|(destino, id)| rel(id.clone(), "image", format!("../media/{destino}"))));
        archivos.push((format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), rels(&lista).into_bytes()));
    }
    let referencias: Vec<(String, &[u8])> = archivos
        .iter()
        .map(|(n, d)| (n.clone(), &d[..]))
        .chain(tr.medios.iter().map(|(n, d)| (format!("ppt/media/{n}"), *d)))
        .collect();
    Ok((escribir_zip(&referencias)?, tr.soft))
}

/// Traduce `entrada` a `salida` (un `.pptx`) y da las diapositivas de miniatura. Nada queda en disco si falla.
/// Lo llama quien ya está fuera de los hilos de tokio (`spawn_blocking`).
pub fn traducir_a_archivo(entrada: &Path, salida: &Path) -> Result<Vec<u32>, String> {
    let (pptx, soft) = keynote_a_pptx(entrada, Instant::now() + LIMITE)?;
    if let Err(e) = std::fs::write(salida, pptx) {
        let _ = std::fs::remove_file(salida);
        return Err(e.to_string());
    }
    Ok(soft)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn letra(nombre: &str) -> Option<(String, bool, bool)> {
        letra_de(Some(nombre)).map(|l| (l.familia, l.negrita, l.cursiva))
    }

    #[test]
    fn el_nombre_postscript_de_una_letra_se_vuelve_familia_negrita_y_cursiva() {
        let casos = [
            ("Rockwell-Regular", "Rockwell", false, false),
            ("Rockwell-Bold", "Rockwell", true, false),
            ("Rockwell-BoldItalic", "Rockwell", true, true),
            ("HelveticaNeue", "Helvetica Neue", false, false),
            ("HelveticaNeue-Light", "Helvetica Neue Light", false, false),
            ("MulishRoman-Bold", "Mulish", true, false),
            ("BookmanOldStyle-Bold", "Bookman Old Style", true, false),
            ("ArialMT", "Arial", false, false),
            ("Arial-BoldItalicMT", "Arial", true, true),
            ("TimesNewRomanPS-BoldMT", "Times New Roman", true, false),
            ("Montserrat-SemiBoldItalic", "Montserrat SemiBold", false, true),
            ("Nunito Sans", "Nunito Sans", false, false),
        ];
        for (nombre, familia, negrita, cursiva) in casos {
            assert_eq!(letra(nombre), Some((familia.to_string(), negrita, cursiva)), "{nombre}");
        }
        assert_eq!(letra_de(Some(".SFNS-Regular")), None, "la letra del sistema de Apple no se nombra");
        assert_eq!(letra_de(None), None);
    }

    #[test]
    fn los_numeros_se_escriben_como_javascript() {
        let casos = [
            (0.0, "0"),
            (-0.0, "0"),
            (12700.0, "12700"),
            (-2.0, "-2"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (12.34, "12.34"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for (x, texto) in casos {
            assert_eq!(num(x), texto);
        }
        // `Math.round`: los negativos en .5 van hacia arriba.
        assert_eq!(redondear(-2.5), -2.0);
        assert_eq!(redondear(2.5), 3.0);
        assert_eq!(redondear(0.49999999999999994), 0.0);
        assert_eq!(redondear(-0.4), 0.0);
        assert!(redondear(f64::NAN).is_nan());
        // `Math.max` con un NaN da NaN y `x || y` salta el cero y el NaN.
        assert!(maximo(100.0, f64::NAN).is_nan());
        assert_eq!(o(f64::NAN, 4.0), 4.0);
        assert_eq!(emu(f64::NAN), "0");
        assert_eq!(emu(0.5), "6350");
        assert_eq!(hex(1.0), "FF");
        assert_eq!(hex(f64::NAN), "NAN");
    }

    #[test]
    fn los_archivos_de_datos_se_reconocen_por_su_identificador() {
        assert_eq!(id_de_dato("Data/imagen-123.png"), Some(123));
        assert_eq!(id_de_dato("Data/a-b-7.jpeg"), Some(7));
        assert_eq!(id_de_dato("Data/imagen.png"), None);
        assert_eq!(id_de_dato("Data/imagen-1."), None);
        assert_eq!(id_de_dato("Otro/imagen-1.png"), None);
        assert!(es_saltado("Data/video-1.MOV") && !es_saltado("Data/imagen-1.png"));
        assert!(es_salida("Fade Out") && es_salida("Out") && !es_salida("Outline") && !es_salida("In"));
    }

    fn zip_de_prueba(nombre: &str, partes: &[(&str, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("manna-keynote-{}-{}", std::process::id(), nombre));
        let _ = std::fs::create_dir_all(&dir);
        let ruta = dir.join("prueba.key");
        let archivos: Vec<(String, &[u8])> = partes.iter().map(|(n, d)| (n.to_string(), *d)).collect();
        std::fs::write(&ruta, escribir_zip(&archivos).unwrap_or_default()).unwrap_or_default();
        ruta
    }

    #[test]
    fn lo_que_no_se_puede_leer_se_dice_y_no_deja_nada() {
        let futuro = Instant::now() + Duration::from_secs(60);
        let otra_cosa = zip_de_prueba("otra", &[("index.apxl", b"de una version muy antigua")]);
        assert!(keynote_a_pptx(&otra_cosa, futuro).unwrap_err().contains("muy antigua"));
        let rota = zip_de_prueba("rota", &[("Index/Document.iwa", &[9, 9, 9, 9, 9])]);
        assert!(keynote_a_pptx(&rota, futuro).is_err());
        // Con la hora ya pasada, se rinde.
        assert!(keynote_a_pptx(&rota, Instant::now()).is_err());
        let salida = rota.with_file_name("salida.pptx");
        assert!(traducir_a_archivo(&rota, &salida).is_err());
        assert!(!salida.exists());
        assert!(keynote_a_pptx(Path::new("/no/existe.key"), futuro).is_err());
        let _ = std::fs::remove_dir_all(rota.parent().unwrap_or(Path::new("/nada-que-borrar")));
        let _ = std::fs::remove_dir_all(otra_cosa.parent().unwrap_or(Path::new("/nada-que-borrar")));
    }
}
