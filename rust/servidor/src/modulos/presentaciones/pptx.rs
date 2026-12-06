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

    let mut partes = HashMap::new();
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
            partes.insert(nombre, datos);
            continue;
        }
        if restante == 0 || largo_comp > TOPE_ZIP {
            continue;
        }
        let datos = leer_tramo(&mut archivo, tamano, datos_inicio, largo_comp)?;
        let limite = TOPE_PARTE.min(restante);
        if let Some(salida) = inflar(&datos, limite)? {
            restante -= salida.len();
            partes.insert(nombre, salida);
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
}
