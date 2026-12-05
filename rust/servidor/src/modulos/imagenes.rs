//! Reconocer una imagen por su contenido (`server/core/images.js`): no se confía en el tipo que declara quien la envía.

/// Qué imagen es (`png`, `gif`, `webp` o `jpeg`) y cuánto mide, leyendo solo su cabecera. `None` si no es una de las
/// que muestra un navegador.
pub fn info_imagen(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    if b.len() < 16 {
        return None;
    }
    let be16 = |i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32);
    let le16 = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32);
    let le24 = |i: usize| Some(u32::from_le_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, 0]));
    let medidas = |tipo, ancho: u32, alto: u32| (ancho > 0 && alto > 0).then_some((tipo, ancho, alto));

    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        if b.len() < 24 || &b[12..16] != b"IHDR" {
            return None;
        }
        let be32 = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        return medidas("png", be32(16), be32(20));
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return medidas("gif", le16(6)?, le16(8)?);
    }
    if b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" && b.len() >= 30 {
        return match &b[12..16] {
            b"VP8 " => medidas("webp", le16(26)? & 0x3fff, le16(28)? & 0x3fff),
            b"VP8L" => {
                let bits = u32::from_le_bytes([b[21], b[22], b[23], b[24]]);
                medidas("webp", (bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
            }
            b"VP8X" => medidas("webp", le24(24)? + 1, le24(27)? + 1),
            _ => None,
        };
    }
    if b[0] == 0xff && b[1] == 0xd8 {
        // Un JPG es una fila de bloques; las medidas están en el que empieza la imagen (SOF).
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xff {
                return None;
            }
            let marca = b[i + 1];
            if marca == 0xff {
                i += 1;
                continue;
            }
            if (0xc0..=0xcf).contains(&marca) && ![0xc4, 0xc8, 0xcc].contains(&marca) {
                return medidas("jpeg", be16(i + 7)?, be16(i + 5)?);
            }
            i += 2 + be16(i + 2)? as usize;
        }
    }
    None
}

/// Con qué extensión se guarda cada formato.
pub fn extension(tipo: &str) -> &'static str {
    match tipo {
        "jpeg" => ".jpg",
        "png" => ".png",
        "webp" => ".webp",
        _ => ".gif",
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_por_la_cabecera() {
        let png = [
            0x89, b'P', b'N', b'G', 13, 10, 0x1a, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 3, 8, 6, 0, 0, 0,
        ];
        assert_eq!(info_imagen(&png), Some(("png", 2, 3)));
        assert_eq!(info_imagen(b"GIF89a\x05\x00\x07\x00aaaaaaaa"), Some(("gif", 5, 7)));
        let mut jpg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 17, 8, 0, 9, 0, 11];
        jpg.resize(40, 0);
        assert_eq!(info_imagen(&jpg), Some(("jpeg", 11, 9)));
        assert_eq!(info_imagen(b"no es un png valido"), None);
        assert_eq!(info_imagen(&[0xff, 0xd8, 0xff, 0xe0, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    }
}
