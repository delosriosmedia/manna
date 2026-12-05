//! Pruebas de la biblioteca de datos, siempre sobre carpetas temporales.
use manna_datos::{Archivo, Carpetas, Entorno};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::Duration,
};

/// Una carpeta nueva y vacía, que se borra al soltarla.
struct Temporal(PathBuf);
impl Temporal {
    fn nueva() -> Temporal {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("manna-datos-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Temporal(p)
    }
}
impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn escribir(ruta: &Path, texto: &str) {
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    fs::write(ruta, texto).unwrap();
}

fn json_de(ruta: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(ruta).unwrap()).unwrap()
}

fn respaldos(datos: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(datos).unwrap().map(|e| e.unwrap().path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("respaldo-")).collect();
    v.sort();
    v
}

fn entorno(t: &Temporal) -> Entorno {
    Entorno { manna_data: None, lanzador: None, oculta: t.0.join("oculta"), documentos: t.0.join("Documentos") }
}

#[test]
fn manna_data_manda() {
    let t = Temporal::nueva();
    let mut ent = entorno(&t);
    ent.manna_data = Some(t.0.join("mis-datos"));
    // Aunque haya una instalación, MANNA_DATA gana.
    escribir(&ent.oculta.join("carpetas.json"), r#"{"datos":"/otra","contenido":"/otra/c"}"#);
    let c = Carpetas::encontrar_en(&ent).unwrap();
    assert_eq!(c.datos, t.0.join("mis-datos"));
    assert!(c.datos.is_dir());
}

#[test]
fn encuentra_la_instalacion_por_la_pista_donde_json() {
    let t = Temporal::nueva();
    let ent = entorno(&t);
    let programa = t.0.join("en-otro-lado").join("Programa");
    escribir(&ent.oculta.join("donde.json"), &json!({ "programa": programa }).to_string());
    // Con BOM, como lo deja PowerShell.
    escribir(&programa.join("carpetas.json"), &format!("\u{feff}{}", json!({ "datos": t.0.join("d"), "contenido": t.0.join("c") })));
    let c = Carpetas::encontrar_en(&ent).unwrap();
    assert_eq!((c.datos, c.contenido), (t.0.join("d"), t.0.join("c")));
}

#[test]
fn el_icono_va_antes_que_la_pista_y_la_oculta() {
    let t = Temporal::nueva();
    let mut ent = entorno(&t);
    let base = t.0.join("Manna").join("Programa");
    ent.lanzador = Some(base.join("programa"));
    escribir(&base.join("carpetas.json"), &json!({ "datos": t.0.join("del-icono") }).to_string());
    escribir(&ent.oculta.join("carpetas.json"), &json!({ "datos": t.0.join("de-la-oculta") }).to_string());
    let c = Carpetas::encontrar_en(&ent).unwrap();
    assert_eq!(c.datos, t.0.join("del-icono"));
    // Sin `contenido` en carpetas.json: Contenido junto a Programa, como ordenar.mjs.
    assert_eq!(c.contenido, t.0.join("Manna").join("Contenido"));
}

#[test]
fn encuentra_la_oculta_y_documentos_en_ese_orden() {
    let t = Temporal::nueva();
    let ent = entorno(&t);
    escribir(&ent.documentos.join("Manna/Programa/carpetas.json"), &json!({ "datos": t.0.join("de-documentos") }).to_string());
    assert_eq!(Carpetas::encontrar_en(&ent).unwrap().datos, t.0.join("de-documentos"));
    escribir(&ent.oculta.join("carpetas.json"), &json!({ "datos": t.0.join("de-la-oculta") }).to_string());
    assert_eq!(Carpetas::encontrar_en(&ent).unwrap().datos, t.0.join("de-la-oculta"));
}

#[test]
fn sin_manna_web_usa_las_propias() {
    let t = Temporal::nueva();
    let ent = entorno(&t);
    let c = Carpetas::encontrar_en(&ent).unwrap();
    assert_eq!(c.datos, ent.oculta.join("datos"));
    assert_eq!(c.contenido, ent.documentos.join("Manna").join("Contenido"));
    assert!(c.datos.is_dir());
}

#[test]
fn agrupa_las_escrituras_seguidas() {
    let t = Temporal::nueva();
    let a = Archivo::abrir(&t.0, "orden", json!({}));
    for i in 1..=3 {
        a.guardar(json!({ "i": i })).unwrap();
    }
    assert!(!t.0.join("orden.json").exists(), "no debe escribir en cada guardado");
    // Hasta 5 s: con 700 ms fijos fallaba a veces en el Windows de GitHub, ocupado (2026-12-05).
    for _ in 0..50 {
        if t.0.join("orden.json").exists() {
            break;
        }
        sleep(Duration::from_millis(100));
    }
    assert_eq!(json_de(&t.0.join("orden.json")), json!({ "i": 3 }));
    // Una sola escritura: el archivo era nuevo y no hubo nada que copiar a .anterior.
    assert!(!t.0.join("orden.json.anterior").exists());
}

#[test]
fn vaciar_escribe_ya_y_la_escritura_es_segura() {
    let t = Temporal::nueva();
    let a = Archivo::abrir(&t.0, "textos", json!({}));
    a.guardar(json!({ "v": 1 })).unwrap();
    a.vaciar().unwrap();
    a.guardar(json!({ "v": 2 })).unwrap();
    a.vaciar().unwrap();
    assert_eq!(json_de(&t.0.join("textos.json")), json!({ "v": 2 }));
    assert_eq!(json_de(&t.0.join("textos.json.anterior")), json!({ "v": 1 }));
    assert!(!t.0.join("textos.json.tmp").exists());

    // Si el temporal no se puede crear, falla con error y lo que había queda intacto.
    fs::create_dir(t.0.join("textos.json.tmp")).unwrap();
    a.guardar(json!({ "v": 3 })).unwrap();
    assert!(a.vaciar().is_err());
    assert_eq!(json_de(&t.0.join("textos.json")), json!({ "v": 2 }));
}

#[test]
fn respalda_lo_que_va_una_sola_vez() {
    let t = Temporal::nueva();
    let d = &t.0;
    escribir(&d.join("usuarios.json"), r#"{"original":true}"#);
    escribir(&d.join("certificado/c.pem"), "CERT");
    escribir(&d.join("paginas/sub/p.html"), "<p>");
    for fuera in ["media/a.mp4", "presentaciones/p.txt", "powerpoint/p.txt", "herramientas/h.txt", "navegador-1/n.txt", "tmp/t.txt"] {
        escribir(&d.join(fuera), "x");
    }
    escribir(&d.join("notas.txt"), "no es json");
    let a = Archivo::abrir(d, "usuarios", json!({}));
    let b = Archivo::abrir(d, "textos", json!({}));
    assert!(respaldos(d).is_empty(), "abrir no escribe ni respalda");

    a.guardar(json!({ "cambiado": true })).unwrap();
    a.vaciar().unwrap();
    b.guardar(json!({ "otro": 1 })).unwrap();
    b.vaciar().unwrap();
    a.guardar(json!({ "cambiado": 2 })).unwrap();
    a.vaciar().unwrap();

    let r = respaldos(d);
    assert_eq!(r.len(), 1, "{r:?}");
    let nombre = r[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(nombre.len() > "respaldo-2026-12-05".len() && nombre[9..13].chars().all(|c| c.is_ascii_digit()), "{nombre}");
    // Lo de antes de escribir, no lo de después.
    assert_eq!(json_de(&r[0].join("usuarios.json")), json!({ "original": true }));
    assert!(!r[0].join("textos.json").exists());
    assert_eq!(fs::read_to_string(r[0].join("certificado/c.pem")).unwrap(), "CERT");
    assert_eq!(fs::read_to_string(r[0].join("paginas/sub/p.html")).unwrap(), "<p>");
    let dentro: Vec<_> = fs::read_dir(&r[0]).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(dentro.len(), 3, "{dentro:?}");
}

#[test]
fn no_respalda_otra_vez_si_ya_hay_un_respaldo() {
    let t = Temporal::nueva();
    let d = &t.0;
    fs::create_dir_all(d.join("respaldo-2026-01-01-000000")).unwrap();
    let a = Archivo::abrir(d, "textos", json!({}));
    a.guardar(json!({ "list": [] })).unwrap();
    a.vaciar().unwrap();
    assert_eq!(respaldos(d).len(), 1, "un arranque nuevo no deja otro respaldo");
}

#[test]
fn conserva_los_campos_desconocidos_en_su_orden() {
    let t = Temporal::nueva();
    escribir(&t.0.join("ajustes.json"), r#"{"zeta":1,"campoDesconocido":{"origen":"1.73.2","marca":1},"alfa":[3,2,1],"port":80}"#);
    let a = Archivo::abrir(&t.0, "ajustes", json!({ "port": 8000, "nuevo": true }));
    let mut v = a.leer();
    assert_eq!(v["port"], 80, "lo guardado gana a lo por defecto");
    assert_eq!(v["nuevo"], true);
    v["port"] = json!(81);
    a.guardar(v).unwrap();
    a.vaciar().unwrap();
    let escrito = json_de(&t.0.join("ajustes.json"));
    assert_eq!(escrito["campoDesconocido"], json!({ "origen": "1.73.2", "marca": 1 }));
    assert_eq!(escrito["alfa"], json!([3, 2, 1]));
    // Como `{...porDefecto, ...cargado}` de Node: primero las claves de lo por defecto, luego las demás en su orden.
    let claves: Vec<_> = escrito.as_object().unwrap().keys().cloned().collect();
    assert_eq!(claves, ["port", "nuevo", "zeta", "campoDesconocido", "alfa"]);
}

#[test]
fn el_texto_escrito_es_el_de_node() {
    let t = Temporal::nueva();
    let a = Archivo::abrir(&t.0, "ejemplo", json!({}));
    // JSON.stringify({nombre:"Lucía Peña",lista:[1,{ñ:"canción \"x\"\n",v:0.5,e:[],o:{}}],z:3.0,t:true,n:null},null,2)
    a.guardar(json!({ "nombre": "Lucía Peña", "lista": [1, { "ñ": "canción \"x\"\n", "v": 0.5, "e": [], "o": {} }], "z": 3.0, "t": true, "n": null })).unwrap();
    a.vaciar().unwrap();
    let esperado = "{\n  \"nombre\": \"Lucía Peña\",\n  \"lista\": [\n    1,\n    {\n      \"ñ\": \"canción \\\"x\\\"\\n\",\n      \"v\": 0.5,\n      \"e\": [],\n      \"o\": {}\n    }\n  ],\n  \"z\": 3,\n  \"t\": true,\n  \"n\": null\n}";
    assert_eq!(fs::read_to_string(t.0.join("ejemplo.json")).unwrap(), esperado);
}

#[test]
fn un_archivo_danado_se_aparta_sin_panico() {
    let t = Temporal::nueva();
    escribir(&t.0.join("orden.json"), "{ esto no es json");
    escribir(&t.0.join("orden.json.anterior"), r#"{"bueno":1}"#);
    let a = Archivo::abrir(&t.0, "orden", json!({}));
    assert_eq!(a.leer(), json!({ "bueno": 1 }));
    assert!(!t.0.join("orden.json").exists());
    let aparte = fs::read_dir(&t.0).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("orden.dañado-"));
    assert!(aparte);
    // Sin .anterior: vuelve a lo por defecto.
    escribir(&t.0.join("capas.json"), "");
    assert_eq!(Archivo::abrir(&t.0, "capas", json!({ "a": 1 })).leer(), json!({ "a": 1 }));
}
