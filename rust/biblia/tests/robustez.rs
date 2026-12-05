//! Ningún texto hace caer a Manna: las citas y la cita rápida reciben lo que escribe la gente y documentos enteros.
//! Se meten letras de varios bytes (tildes, guiones largos, comillas, emojis, saltos de página) en cada posición.
use manna_biblia::{analizar_referencia, Biblioteca, NivelBusqueda};
use std::{fs, path::Path};

const RAROS: [&str; 6] = ["á", "–", "“", "😀", "\u{000C}", "ñ."];

fn variantes(texto: &str) -> Vec<String> {
    let cortes: Vec<usize> = texto.char_indices().map(|(i, _)| i).chain([texto.len()]).collect();
    let mut v = vec![texto.to_string()];
    for (n, &i) in cortes.iter().enumerate().step_by(3) {
        v.push(format!("{}{}{}", &texto[..i], RAROS[n % RAROS.len()], &texto[i..]));
    }
    v
}

#[test]
fn ningun_texto_hace_caer_la_cita_rapida_ni_el_detector() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::env::temp_dir().join(format!("manna-robustez-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::copy(raiz.join("Contenido/Biblias/Reina Valera 1909.xmm"), dir.join("Reina Valera 1909.xmm")).unwrap();
    let lib = Biblioteca::nueva(&dir);
    lib.escanear();

    let mut frases = vec!["Juan 3:16–18", "1 Co 13 sigs.", "Sal 23ss", "Ap 22:21—", "Éx 20, 1–17", "Gn 1:1-2:3", "jn 3 16"];
    let trampas = fs::read_to_string(raiz.join("test/datos/citas/trampas.txt")).unwrap();
    frases.extend(trampas.lines().filter(|l| !l.trim().is_empty()));
    for frase in &frases {
        for t in variantes(frase) {
            let _ = analizar_referencia(&t);
            let _ = lib.detectar_citas(&t);
            let consulta = manna_biblia::preparar_consulta(&t);
            let _ = manna_biblia::encontrar_marcas(&t, &consulta, NivelBusqueda::Parecidas);
        }
    }
    for doc in ["bosquejo1.txt", "bosquejo2.txt"] {
        let texto = fs::read_to_string(raiz.join("test/datos/citas").join(doc)).unwrap();
        for t in variantes(&texto).into_iter().step_by(40) {
            let _ = lib.detectar_citas(&t);
            let _ = lib.revisar_citas(&t);
        }
    }
    let _ = fs::remove_dir_all(&dir);
}
