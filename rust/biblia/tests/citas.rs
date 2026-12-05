use manna_biblia::{
    etiqueta_cita, Biblioteca, CitaDetectada, Confianza, Referencia, ResultadoDeteccion,
};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static CONTADOR_TMP: AtomicU64 = AtomicU64::new(0);

struct CarpetaTemp(PathBuf);

impl CarpetaTemp {
    fn crear(prefijo: &str) -> Self {
        let n = CONTADOR_TMP.fetch_add(1, Ordering::Relaxed);
        let ruta = std::env::temp_dir().join(format!("{prefijo}-{}-{n}", std::process::id()));
        fs::create_dir_all(&ruta).expect("crear carpeta temporal");
        Self(ruta)
    }

    fn ruta(&self) -> &Path {
        &self.0
    }
}

impl Drop for CarpetaTemp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn raiz_repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn leer_dato(nombre: &str) -> String {
    let ruta = raiz_repo().join("test").join("datos").join("citas").join(nombre);
    fs::read_to_string(&ruta).unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", ruta.display()))
}

fn biblioteca_rv1909() -> (CarpetaTemp, Biblioteca) {
    let dir = CarpetaTemp::crear("manna-citas");
    let origen = raiz_repo()
        .join("Contenido")
        .join("Biblias")
        .join("Reina Valera 1909.xmm");
    fs::copy(&origen, dir.ruta().join("Reina Valera 1909.xmm")).expect("copiar RV1909");
    let lib = Biblioteca::nueva(dir.ruta());
    lib.escanear();
    (dir, lib)
}

fn etiquetas(encontradas: &[CitaDetectada]) -> Vec<String> {
    encontradas
        .iter()
        .map(|f| {
            let base = f
                .referencias
                .iter()
                .map(etiqueta_cita)
                .collect::<Vec<_>>()
                .join(" + ");
            if f.confianza == Confianza::Revisar {
                format!("{base} (revisar)")
            } else {
                base
            }
        })
        .collect()
}

fn conteos(r: &ResultadoDeteccion) -> (usize, usize, usize) {
    let seguras = r
        .encontradas
        .iter()
        .filter(|f| f.confianza == Confianza::Segura)
        .count();
    let revisar = r
        .encontradas
        .iter()
        .filter(|f| f.confianza == Confianza::Revisar)
        .count();
    (seguras, revisar, r.descartadas.len())
}

#[derive(Deserialize)]
struct Caso {
    text: String,
    expect: Vec<String>,
}

// De test/citas.test.js: «las formas de escribir una cita, y lo que solo lo parece»
#[test]
fn formas_de_escribir_una_cita_y_falsos_positivos() {
    let (_dir, lib) = biblioteca_rv1909();
    let casos: Vec<Caso> = serde_json::from_str(&leer_dato("casos.json")).expect("leer casos.json");
    let mut fallos = Vec::new();
    for c in &casos {
        let got = etiquetas(&lib.detectar_citas(&c.text).encontradas);
        if got != c.expect {
            fallos.push(format!("{:?} -> {:?} (esperado {:?})", c.text, got, c.expect));
        }
    }
    assert!(
        fallos.is_empty(),
        "{} de {} casos no salen como se esperaba:\n{}",
        fallos.len(),
        casos.len(),
        fallos.join("\n")
    );
}

// De test/citas.test.js: «nada de lo que parece una cita y no lo es pasa por cita»
#[test]
fn trampas_no_pasan_por_cita() {
    let (_dir, lib) = biblioteca_rv1909();
    let r = lib.detectar_citas(&leer_dato("trampas.txt"));
    let fuentes: Vec<&str> = r.encontradas.iter().map(|f| f.fuente.as_str()).collect();
    assert_eq!(fuentes, Vec::<&str>::new(), "ni seguras ni a revisar");
    assert!(
        r.descartadas.len() >= 20,
        "lo descartado se dice con su porqué (salieron {})",
        r.descartadas.len()
    );
}

// De test/citas.test.js: «dos bosquejos con muchas formas de citar: todo encontrado y nada equivocado»
#[test]
fn dos_bosquejos_completos() {
    let (_dir, lib) = biblioteca_rv1909();
    assert_eq!(conteos(&lib.detectar_citas(&leer_dato("bosquejo1.txt"))), (66, 5, 0));

    // «2Co 13:14» no existe en la 1909 (que numera 2 Corintios 13 con 13 versículos).
    let notas = lib.detectar_citas(&leer_dato("bosquejo2.txt"));
    assert_eq!(conteos(&notas), (52, 0, 1));
    assert!(notas.descartadas[0].fuente.contains("2Co 13:14"));
}

// De test/citas.test.js: «la lista para revisar: una vez cada cita, por capítulos, con sus opciones y la página»
#[test]
fn lista_para_revisar_opciones_y_pagina() {
    let (_dir, lib) = biblioteca_rv1909();
    let salmo = lib.textos_versiculos(19, 19);
    let texto = [
        "Lectura: Juan 3:16 y Mateo 5–7.".to_string(),
        format!("Oremos con Salmos 19.\n12 {}\n13 {}", salmo[11][0], salmo[12][0]),
        "Otra vez Juan 3:16, y la fe en Heb 11:1ss.\u{000c}".to_string(),
        "Página dos: el Salmo 119 entero.".to_string(),
    ]
    .join("\n");

    let rev = lib.revisar_citas(&texto);
    let buscar_por = |prefijo: &str| {
        rev.elementos
            .iter()
            .find(|i| i.opciones[0].etiqueta.starts_with(prefijo))
            .unwrap_or_else(|| panic!("no se encontró cita que empiece por {prefijo}"))
    };

    assert_eq!(rev.paginas, 2);
    assert_eq!(buscar_por("Juan 3:16").veces, 2);

    let mateo: Vec<(u32, u32, u32)> = buscar_por("Mateo 5").opciones[0]
        .orden
        .iter()
        .map(|r| (r.capitulo, r.versiculo_inicio, r.versiculo_fin))
        .collect();
    assert_eq!(mateo, vec![(5, 1, 48), (6, 1, 34), (7, 1, 29)]);

    let salmo19 = buscar_por("Salmos 19");
    let etiq_s19: Vec<&str> = salmo19.opciones.iter().map(|c| c.etiqueta.as_str()).collect();
    assert_eq!(etiq_s19, vec!["Salmos 19:12-13", "Salmos 19"]);
    assert_eq!(salmo19.confianza, Confianza::Revisar);

    let fe = buscar_por("Hebreos 11:1");
    let etiq_fe: Vec<&str> = fe.opciones.iter().map(|c| c.etiqueta.as_str()).collect();
    assert_eq!(etiq_fe, vec!["Hebreos 11:1 y siguientes", "Hebreos 11:1"]);
    assert_eq!(
        fe.opciones[0].orden[0],
        Referencia {
            libro: 58,
            capitulo: 11,
            versiculo_inicio: 1,
            versiculo_fin: 40,
        }
    );

    let largo = buscar_por("Salmos 119");
    assert_eq!(largo.pagina, 2);
    assert!(largo.motivos.iter().any(|r| r.contains("176 versículos")));
    assert_eq!(largo.contexto.coincidencia, "Salmo 119");

    // Comprobar que la serialización JSON usa los nombres exactos de Manna web.
    let json = serde_json::to_value(&rev).expect("serializar revisión");
    assert_eq!(json["pages"], 2);
    assert_eq!(json["items"][0]["id"], "c1");
    assert_eq!(json["items"][0]["times"], 2);
    assert_eq!(json["items"][0]["confidence"], "segura");
    assert_eq!(json["items"][0]["choices"][0]["order"][0]["verseStart"], 16);
}
