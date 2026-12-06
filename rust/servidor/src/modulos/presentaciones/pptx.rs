//! Lectura de PowerPoint por su contenido (`server/modules/slides/pptx.js` y `powerpoint.js`):
//! reconocer `.pptx`/`.ppt`, leer entradas de un `.zip` con topes de descompresión y `tiene_movimiento`.

use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub const EXTENSIONES_PRESENTACION: [&str; 6] = [".pptx", ".ppsx", ".pptm", ".ppsm", ".ppt", ".pps"];

const TOPE_PARTE: usize = 64 * 1024 * 1024;
const TOPE_ZIP: usize = 256 * 1024 * 1024;
const COLA_ZIP: u64 = 65_557;

/// Reconoce un PowerPoint por sus primeros bytes: moderno (ZIP) o antiguo (documento compuesto OLE).
pub fn es_presentacion(cabeza: &[u8]) -> bool {
    if cabeza.len() < 8 {
        return false;
    }
    let zip = cabeza[0] == 0x50 && cabeza[1] == 0x4b && cabeza[2] == 0x03 && cabeza[3] == 0x04;
    let antiguo = cabeza[0..8] == [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    zip || antiguo
}

/// Si alguna diapositiva tiene animaciones, transiciones, video o sonido (`hasMotion`).
pub fn tiene_movimiento(ruta: &Path) -> bool {
    let Ok(partes) = leer_zip(ruta, es_xml_diapositiva) else {
        return false;
    };
    partes.values().any(|datos| xml_tiene_movimiento(&String::from_utf8_lossy(datos)))
}

pub fn es_xml_diapositiva(nombre: &str) -> bool {
    let Some(numero) = nombre.strip_prefix("ppt/slides/slide").and_then(|s| s.strip_suffix(".xml"))
    else {
        return false;
    };
    !numero.is_empty() && numero.bytes().all(|b| b.is_ascii_digit())
}

fn buscar_etiqueta(texto: &str, etiqueta: &str) -> Option<usize> {
    let mut desde = 0;
    while let Some(rel) = texto[desde..].find(etiqueta) {
        let pos = desde + rel;
        let fin = pos + etiqueta.len();
        let limite = texto
            .as_bytes()
            .get(fin)
            .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
        if limite {
            return Some(pos);
        }
        desde = pos + 1;
    }
    None
}

pub fn xml_tiene_movimiento(xml: &str) -> bool {
    const DIRECTAS: [&str; 5] = [
        "<p:transition",
        "<p:video",
        "<p:audio",
        "<a:videoFile",
        "<a:audioFile",
    ];
    if DIRECTAS.iter().any(|etq| buscar_etiqueta(xml, etq).is_some()) {
        return true;
    }
    if let Some(pos) = buscar_etiqueta(xml, "<p:timing") {
        let resto = &xml[pos + "<p:timing".len()..];
        return buscar_etiqueta(resto, "<p:par").is_some();
    }
    false
}

fn leer_tramo(archivo: &mut File, tamano: u64, desde: u64, largo: usize) -> Result<Vec<u8>, String> {
    if desde.checked_add(largo as u64).is_none_or(|f| f > tamano) {
        return Err("El archivo está cortado.".into());
    }
    archivo
        .seek(SeekFrom::Start(desde))
        .map_err(|_| "El archivo está cortado.".to_string())?;
    let mut buf = vec![0u8; largo];
    archivo
        .read_exact(&mut buf)
        .map_err(|_| "El archivo está cortado.".to_string())?;
    Ok(buf)
}

fn leer_u16_le(datos: &[u8], i: usize) -> Option<u16> {
    let tramo: [u8; 2] = datos.get(i..i + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(tramo))
}

fn leer_u32_le(datos: &[u8], i: usize) -> Option<u32> {
    let tramo: [u8; 4] = datos.get(i..i + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(tramo))
}

/// Lee solo las entradas pedidas de un `.zip`, saltando las que exceden los topes de descompresión.
pub fn leer_zip(ruta: &Path, filtro: impl Fn(&str) -> bool) -> Result<HashMap<String, Vec<u8>>, String> {
    Ok(leer_zip_en_orden(ruta, filtro)?.into_iter().collect())
}

/// Lo mismo, en el orden del `.zip` (un nombre repetido queda en su primer sitio, con lo último), como el `Map` de Manna web.
pub fn leer_zip_en_orden(ruta: &Path, filtro: impl Fn(&str) -> bool) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut archivo = File::open(ruta).map_err(|_| "No se pudo abrir el archivo.".to_string())?;
    let tamano = archivo
        .metadata()
        .map_err(|_| "No se pudo leer el archivo.".to_string())?
        .len();
    let largo_cola = tamano.min(COLA_ZIP) as usize;
    let cola = leer_tramo(&mut archivo, tamano, tamano - largo_cola as u64, largo_cola)?;
    let fin = cola
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .filter(|&pos| pos + 22 <= cola.len())
        .ok_or_else(|| "No es un archivo .zip.".to_string())?;
    let dir_tamano = leer_u32_le(&cola, fin + 12)
        .ok_or_else(|| "El archivo está cortado.".to_string())? as usize;
    let dir_inicio = leer_u32_le(&cola, fin + 16)
        .ok_or_else(|| "El archivo está cortado.".to_string())? as u64;
    if dir_tamano > TOPE_ZIP {
        return Err("El archivo está cortado.".into());
    }
    let dir = leer_tramo(&mut archivo, tamano, dir_inicio, dir_tamano)?;

    let mut partes: Vec<(String, Vec<u8>)> = Vec::new();
    let mut sitio: HashMap<String, usize> = HashMap::new();
    let mut guardar = |nombre: String, datos: Vec<u8>| match sitio.get(&nombre) {
        Some(&i) => partes[i].1 = datos,
        None => {
            sitio.insert(nombre.clone(), partes.len());
            partes.push((nombre, datos));
        }
    };
    let mut restante = TOPE_ZIP;
    let mut at = 0usize;
    while at + 46 <= dir.len() && leer_u32_le(&dir, at) == Some(0x0201_4b50) {
        let Some(metodo) = leer_u16_le(&dir, at + 10) else { break };
        let Some(comprimido) = leer_u32_le(&dir, at + 20) else { break };
        let Some(largo_nombre) = leer_u16_le(&dir, at + 28).map(usize::from) else { break };
        let Some(largo_extra) = leer_u16_le(&dir, at + 30).map(usize::from) else { break };
        let Some(largo_comentario) = leer_u16_le(&dir, at + 32).map(usize::from) else { break };
        let Some(local) = leer_u32_le(&dir, at + 42).map(u64::from) else { break };
        let Some(nombre_bytes) = dir.get(at + 46..at + 46 + largo_nombre) else {
            return Err("El archivo está cortado.".into());
        };
        let nombre = String::from_utf8_lossy(nombre_bytes).into_owned();
        at = at.saturating_add(46 + largo_nombre + largo_extra + largo_comentario);
        if !filtro(&nombre) || (metodo != 0 && metodo != 8) {
            continue;
        }
        let cab = leer_tramo(&mut archivo, tamano, local, 30)?;
        let l_nombre = leer_u16_le(&cab, 26).ok_or_else(|| "El archivo está cortado.".to_string())?;
        let l_extra = leer_u16_le(&cab, 28).ok_or_else(|| "El archivo está cortado.".to_string())?;
        let datos_inicio = local
            .checked_add(30)
            .and_then(|v| v.checked_add(u64::from(l_nombre)))
            .and_then(|v| v.checked_add(u64::from(l_extra)))
            .ok_or_else(|| "El archivo está cortado.".to_string())?;
        let largo_comp = comprimido as usize;
        // Se comprueba antes de reservar para que una cabecera mentirosa no agote la memoria.
        if datos_inicio
            .checked_add(u64::from(comprimido))
            .is_none_or(|f| f > tamano)
        {
            return Err("El archivo está cortado.".into());
        }
        if metodo == 0 {
            if largo_comp > TOPE_PARTE || largo_comp > restante {
                continue;
            }
            let datos = leer_tramo(&mut archivo, tamano, datos_inicio, largo_comp)?;
            restante -= datos.len();
            guardar(nombre, datos);
            continue;
        }
        if restante == 0 || largo_comp > TOPE_ZIP {
            continue;
        }
        let datos = leer_tramo(&mut archivo, tamano, datos_inicio, largo_comp)?;
        let limite = TOPE_PARTE.min(restante);
        if let Some(salida) = inflar(&datos, limite)? {
            restante -= salida.len();
            guardar(nombre, salida);
        }
    }
    Ok(partes)
}

/// DEFLATE crudo con tope: `Ok(None)` si pasa del tope (la parte se salta) y `Err` si está dañado.
fn inflar(datos: &[u8], limite: usize) -> Result<Option<Vec<u8>>, String> {
    use miniz_oxide::inflate::{decompress_to_vec_with_limit, TINFLStatus};
    match decompress_to_vec_with_limit(datos, limite) {
        Ok(salida) => Ok(Some(salida)),
        Err(e) if e.status == TINFLStatus::HasMoreOutput => Ok(None),
        Err(_) => Err("El archivo está dañado.".into()),
    }
}

// ---- Escribir un .pptx (`NS`, `HEAD`, `THEME`, `MASTER`, `LAYOUT`, `rels`, `CONTENT_TYPES` y `writeZip` de Manna web) ----
// Lo mínimo que PowerPoint y DeckCraft aceptan: un patrón, un diseño y un tema. El texto de cada parte es el mismo, byte a byte.
pub const NS: &str = r##"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""##;
pub const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
pub const TREE: &str = r##"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"##;
const TEMA: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Manna"><a:themeElements><a:clrScheme name="Manna"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F3864"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2><a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4><a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6><a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink></a:clrScheme><a:fontScheme name="Manna"><a:majorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme><a:fmtScheme name="Manna"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"##;
const PATRON: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2800"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="2800"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"##;
const DISENO: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1"><p:cSld name="En blanco"><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"##;
const TIPOS_ANTES: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"##;
const TIPOS_DESPUES: &str = r##"<Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>"##;

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub fn tema() -> &'static str {
    TEMA
}

pub fn patron() -> &'static str {
    PATRON
}

pub fn diseno() -> &'static str {
    DISENO
}

/// Una relación: identificador, tipo (corto o con su dirección entera) y destino.
pub type Relacion = (String, String, String);

pub fn rels(lista: &[Relacion]) -> String {
    let mut s = format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (id, tipo, destino) in lista {
        let tipo = if tipo.starts_with("http") { tipo.clone() } else { format!("{REL}/{tipo}") };
        s.push_str(&format!("<Relationship Id=\"{id}\" Type=\"{tipo}\" Target=\"{destino}\"/>"));
    }
    s.push_str("</Relationships>");
    s
}

pub fn tipos_de_contenido(diapositivas: usize, extra: &str) -> String {
    let mut s = String::from(TIPOS_ANTES);
    s.push_str(extra);
    s.push_str(TIPOS_DESPUES.strip_suffix("</Types>").unwrap_or(TIPOS_DESPUES));
    for i in 1..=diapositivas {
        s.push_str(&format!("<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
    }
    s.push_str("</Types>");
    s
}

fn tabla_crc() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (n, e) in t.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *e = c;
    }
    t
}

fn crc32(datos: &[u8]) -> u32 {
    let tabla = tabla_crc();
    let mut c = 0xffff_ffffu32;
    for b in datos {
        c = tabla[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

// Lo que ya viene comprimido (imágenes) va tal cual: comprimirlo otra vez gasta tiempo y no gana nada.
fn va_guardado(nombre: &str) -> bool {
    let n = nombre.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif"].iter().any(|e| n.ends_with(e))
}

/// Un `.zip` con la suma de comprobación de cada archivo (PowerPoint y DeckCraft la comprueban).
pub fn escribir_zip(archivos: &[(String, &[u8])]) -> Result<Vec<u8>, String> {
    const GRANDE: &str = "El .pptx es demasiado grande.";
    let mut cuerpo: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (nombre, crudo) in archivos {
        let guardado = va_guardado(nombre);
        let comprimido;
        let datos: &[u8] = if guardado {
            crudo
        } else {
            comprimido = miniz_oxide::deflate::compress_to_vec(crudo, 6);
            &comprimido
        };
        let metodo: u16 = if guardado { 0 } else { 8 };
        let crc = crc32(crudo);
        let nombre = nombre.as_bytes();
        let (largo_nombre, comp, original, sitio) = (
            u16::try_from(nombre.len()).map_err(|_| GRANDE)?,
            u32::try_from(datos.len()).map_err(|_| GRANDE)?,
            u32::try_from(crudo.len()).map_err(|_| GRANDE)?,
            u32::try_from(cuerpo.len()).map_err(|_| GRANDE)?,
        );
        let mut local = [0u8; 30];
        local[0..4].copy_from_slice(&0x0403_4b50u32.to_le_bytes());
        local[4..6].copy_from_slice(&20u16.to_le_bytes());
        local[8..10].copy_from_slice(&metodo.to_le_bytes());
        local[14..18].copy_from_slice(&crc.to_le_bytes());
        local[18..22].copy_from_slice(&comp.to_le_bytes());
        local[22..26].copy_from_slice(&original.to_le_bytes());
        local[26..28].copy_from_slice(&largo_nombre.to_le_bytes());
        let mut entrada = [0u8; 46];
        entrada[0..4].copy_from_slice(&0x0201_4b50u32.to_le_bytes());
        entrada[4..6].copy_from_slice(&20u16.to_le_bytes());
        entrada[6..8].copy_from_slice(&20u16.to_le_bytes());
        entrada[10..12].copy_from_slice(&metodo.to_le_bytes());
        entrada[16..20].copy_from_slice(&crc.to_le_bytes());
        entrada[20..24].copy_from_slice(&comp.to_le_bytes());
        entrada[24..28].copy_from_slice(&original.to_le_bytes());
        entrada[28..30].copy_from_slice(&largo_nombre.to_le_bytes());
        entrada[42..46].copy_from_slice(&sitio.to_le_bytes());
        cuerpo.extend_from_slice(&local);
        cuerpo.extend_from_slice(nombre);
        cuerpo.extend_from_slice(datos);
        central.extend_from_slice(&entrada);
        central.extend_from_slice(nombre);
    }
    let cuenta = u16::try_from(archivos.len()).map_err(|_| GRANDE)?;
    let (tam_central, inicio) = (u32::try_from(central.len()).map_err(|_| GRANDE)?, u32::try_from(cuerpo.len()).map_err(|_| GRANDE)?);
    let mut fin = [0u8; 22];
    fin[0..4].copy_from_slice(&0x0605_4b50u32.to_le_bytes());
    fin[8..10].copy_from_slice(&cuenta.to_le_bytes());
    fin[10..12].copy_from_slice(&cuenta.to_le_bytes());
    fin[12..16].copy_from_slice(&tam_central.to_le_bytes());
    fin[16..20].copy_from_slice(&inicio.to_le_bytes());
    cuerpo.extend_from_slice(&central);
    cuerpo.extend_from_slice(&fin);
    Ok(cuerpo)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::fs;

    /// Arma un `.zip` mínimo en memoria con entradas guardadas (método 0) o ya comprimidas (método 8).
    fn armar_zip(entradas: &[(&str, u16, &[u8])]) -> Vec<u8> {
        let mut partes = Vec::new();
        let mut central = Vec::new();
        for &(nombre, metodo, datos) in entradas {
            let offset = partes.len() as u32;
            let nb = nombre.as_bytes();
            let tam = datos.len() as u32;
            let mut local = vec![0u8; 30];
            local[0..4].copy_from_slice(&0x0403_4b50u32.to_le_bytes());
            local[4..6].copy_from_slice(&20u16.to_le_bytes());
            local[8..10].copy_from_slice(&metodo.to_le_bytes());
            local[18..22].copy_from_slice(&tam.to_le_bytes());
            local[22..26].copy_from_slice(&tam.to_le_bytes());
            local[26..28].copy_from_slice(&(nb.len() as u16).to_le_bytes());
            partes.extend_from_slice(&local);
            partes.extend_from_slice(nb);
            partes.extend_from_slice(datos);

            let mut entry = vec![0u8; 46];
            entry[0..4].copy_from_slice(&0x0201_4b50u32.to_le_bytes());
            entry[4..6].copy_from_slice(&20u16.to_le_bytes());
            entry[6..8].copy_from_slice(&20u16.to_le_bytes());
            entry[10..12].copy_from_slice(&metodo.to_le_bytes());
            entry[20..24].copy_from_slice(&tam.to_le_bytes());
            entry[24..28].copy_from_slice(&tam.to_le_bytes());
            entry[28..30].copy_from_slice(&(nb.len() as u16).to_le_bytes());
            entry[42..46].copy_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(&entry);
            central.extend_from_slice(nb);
        }
        let cd_offset = partes.len() as u32;
        let cd_size = central.len() as u32;
        let mut fin = vec![0u8; 22];
        fin[0..4].copy_from_slice(&0x0605_4b50u32.to_le_bytes());
        fin[8..10].copy_from_slice(&(entradas.len() as u16).to_le_bytes());
        fin[10..12].copy_from_slice(&(entradas.len() as u16).to_le_bytes());
        fin[12..16].copy_from_slice(&cd_size.to_le_bytes());
        fin[16..20].copy_from_slice(&cd_offset.to_le_bytes());
        partes.extend_from_slice(&central);
        partes.extend_from_slice(&fin);
        partes
    }

    #[test]
    fn reconoce_powerpoint_por_contenido() {
        assert!(es_presentacion(&[0x50, 0x4b, 0x03, 0x04, 0x14, 0x00, 0x00, 0x00]));
        assert!(es_presentacion(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, 0x00]));
        assert!(!es_presentacion(b"%PDF-1.7 esto es un PDF"));
        assert!(!es_presentacion(&[0xff, 0xd8, 0xff, 0xc0, 0, 0, 0, 0]));
        assert!(!es_presentacion(b"PK\x03\x04"));
        assert!(!es_presentacion(b""));
    }

    #[test]
    fn infla_deflate_con_tope_y_rechaza_lo_danado() {
        let texto = b"<p:sld><p:timing/></p:sld> ".repeat(40);
        let comprimido = miniz_oxide::deflate::compress_to_vec(&texto, 6);
        assert_eq!(inflar(&comprimido, 4096).unwrap().as_deref(), Some(&texto[..]));
        assert_eq!(inflar(&comprimido, 100).unwrap(), None);
        assert!(inflar(&[0xff, 0xff, 0xff], 4096).is_err());

        // Dentro de un .zip, la parte comprimida llega entera.
        let dir = std::env::temp_dir().join(format!("manna-pptx-inflar-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.zip");
        fs::write(&ruta, armar_zip(&[("ppt/slides/slide1.xml", 8, &comprimido)])).unwrap();
        let partes = leer_zip(&ruta, |_| true).unwrap();
        assert_eq!(partes["ppt/slides/slide1.xml"], texto);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detecta_movimiento_en_diapositivas_y_rechaza_zip_mentiroso() {
        assert!(xml_tiene_movimiento("<p:sld><p:transition spd=\"med\"/></p:sld>"));
        assert!(xml_tiene_movimiento("<p:sld><p:timing><p:tnLst><p:par/></p:tnLst></p:timing></p:sld>"));
        assert!(!xml_tiene_movimiento("<p:sld><p:timing><p:tnLst/></p:timing></p:sld>"));
        assert!(xml_tiene_movimiento("<p:sld><p:video/></p:sld>"));
        assert!(xml_tiene_movimiento("<p:sld><p:audio/></p:sld>"));
        assert!(xml_tiene_movimiento("<p:sld><a:videoFile r:link=\"rId1\"/></p:sld>"));
        assert!(xml_tiene_movimiento("<p:sld><a:audioFile r:link=\"rId1\"/></p:sld>"));
        assert!(!xml_tiene_movimiento("<p:sld><p:transitionExtra/><p:cSld/></p:sld>"));
        assert!(es_xml_diapositiva("ppt/slides/slide1.xml"));
        assert!(es_xml_diapositiva("ppt/slides/slide42.xml"));
        assert!(!es_xml_diapositiva("ppt/slides/slide.xml"));
        assert!(!es_xml_diapositiva("ppt/slides/_rels/slide1.xml.rels"));

        let dir = std::env::temp_dir().join(format!("manna-pptx-{}", crate::azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();

        let quieto = dir.join("quieto.pptx");
        fs::write(&quieto, armar_zip(&[("ppt/slides/slide1.xml", 0, b"<p:sld><p:cSld/></p:sld>")])).unwrap();
        assert!(!tiene_movimiento(&quieto));

        let animado = dir.join("animado.pptx");
        fs::write(
            &animado,
            armar_zip(&[
                ("ppt/slides/slide1.xml", 0, b"<p:sld/>"),
                ("ppt/slides/slide2.xml", 0, b"<p:sld><p:transition><p:fade/></p:transition></p:sld>"),
            ]),
        )
        .unwrap();
        assert!(tiene_movimiento(&animado));

        // Tamaño mentiroso en el índice central: se rechaza antes de reservar.
        let mut mentiroso = armar_zip(&[("ppt/slides/slide1.xml", 0, b"<p:sld/>")]);
        let cd_off = leer_u32_le(&mentiroso, mentiroso.len() - 22 + 16).unwrap() as usize;
        mentiroso[cd_off + 20..cd_off + 24].copy_from_slice(&0xffff_fff0u32.to_le_bytes());
        let roto = dir.join("mentiroso.pptx");
        fs::write(&roto, &mentiroso).unwrap();
        assert!(leer_zip(&roto, |_| true).is_err());
        assert!(!tiene_movimiento(&roto));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn escribe_un_pptx_que_se_lee_igual_con_su_orden_y_sus_sumas() {
        let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
        let xml = "<p:sld>ñ</p:sld>".repeat(50);
        let tipos = tipos_de_contenido(2, "<Default Extension=\"png\" ContentType=\"image/png\"/>");
        let archivos: Vec<(String, &[u8])> = vec![
            ("[Content_Types].xml".into(), tipos.as_bytes()),
            ("ppt/slides/slide1.xml".into(), xml.as_bytes()),
            ("ppt/media/1.png".into(), &png),
            ("ppt/slides/slide2.xml".into(), b""),
        ];
        let dir = std::env::temp_dir().join(format!("manna-pptx-escribir-{}", crate::azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("a.pptx");
        fs::write(&ruta, escribir_zip(&archivos).unwrap()).unwrap();
        let leidas = leer_zip_en_orden(&ruta, |_| true).unwrap();
        assert_eq!(leidas.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["[Content_Types].xml", "ppt/slides/slide1.xml", "ppt/media/1.png", "ppt/slides/slide2.xml"]);
        assert_eq!(leidas[1].1, xml.as_bytes());
        assert_eq!(leidas[2].1, png, "la imagen va guardada, tal cual");
        assert!(leidas[3].1.is_empty());
        assert!(es_presentacion(&fs::read(&ruta).unwrap()[..8]));
        // La suma de comprobación de la tabla de zip: el CRC-32 de «123456789».
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn las_plantillas_traen_las_partes_de_un_pptx_minimo() {
        assert!(tipos_de_contenido(0, "").ends_with("</Types>"));
        assert_eq!(tipos_de_contenido(2, "").matches("slides/slide").count(), 2);
        let r = rels(&[("rId1".into(), "slide".into(), "slides/slide1.xml".into()), ("rId2".into(), "http://x/y".into(), "z".into())]);
        assert!(r.contains("Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide1.xml\""));
        assert!(r.contains("Type=\"http://x/y\""));
        assert!(patron().starts_with(HEAD) && diseno().contains("En blanco") && tema().contains("Manna"));
    }
}
