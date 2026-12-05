use manna_biblia::{
    analizar_referencia, buscar_libro, describir_version, formatear_referencia, leer_biblia,
    limpiar_versiculo, Alcance, Biblioteca, CitaAnalizada, ErrorBiblia, NivelBusqueda,
    OpcionesBusqueda, PiezaCita, Referencia, ReferenciaCita, ResultadoBusqueda, Versiculo, Version,
};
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

fn ruta_rv1909() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("Contenido")
        .join("Biblias")
        .join("Reina Valera 1909.xmm")
}

fn biblioteca_rv1909() -> (CarpetaTemp, Biblioteca, String) {
    let dir = CarpetaTemp::crear("manna-cita-rapida");
    fs::copy(ruta_rv1909(), dir.ruta().join("Reina Valera 1909.xmm")).expect("copiar RV1909");
    let lib = Biblioteca::nueva(dir.ruta());
    let versiones = lib.escanear();
    assert_eq!(versiones.len(), 1);
    let id = versiones[0].id.clone();
    (dir, lib, id)
}

fn recortar_utf16(texto: &str, inicio: usize, fin: usize) -> String {
    let unidades: Vec<u16> = texto.encode_utf16().collect();
    String::from_utf16(&unidades[inicio..fin]).expect("tramo UTF-16 válido")
}

fn cita_rapida(lib: &Biblioteca, id: &str, consulta: &str) -> Option<String> {
    match lib.buscar(
        id,
        consulta,
        OpcionesBusqueda {
            limite: 1,
            alcance: Alcance::Todo,
        },
    )? {
        ResultadoBusqueda::Cita { etiqueta, .. } => Some(etiqueta),
        ResultadoBusqueda::Texto { .. } => None,
    }
}

// De test/bible.test.js: «findBook reconoce nombres, abreviaturas y prefijos sin tildes»
#[test]
fn buscar_libro_nombres_abreviaturas_y_prefijos() {
    assert_eq!(buscar_libro("Génesis"), Some(1));
    assert_eq!(buscar_libro("genesis"), Some(1));
    assert_eq!(buscar_libro("Gn"), Some(1));
    assert_eq!(buscar_libro("rom"), Some(45));
    assert_eq!(buscar_libro("1 co"), Some(46));
    assert_eq!(buscar_libro("I Juan"), Some(62));
    assert_eq!(buscar_libro("juan"), Some(43));
    assert_eq!(buscar_libro("salmo"), Some(19));
    assert_eq!(buscar_libro("apoc"), Some(66));
    assert_eq!(buscar_libro("xyz"), None);
}

// De test/bible.test.js: «parseReference entiende citas, rangos y capítulos completos»
#[test]
fn analizar_y_formatear_referencia() {
    assert_eq!(
        analizar_referencia("Juan 3:16"),
        Some(CitaAnalizada {
            libro: 43,
            capitulo: 3,
            versiculo_inicio: Some(16),
            versiculo_fin: Some(16),
            capitulo_fin: None,
        })
    );
    assert_eq!(
        analizar_referencia("jn 3 16-18"),
        Some(CitaAnalizada {
            libro: 43,
            capitulo: 3,
            versiculo_inicio: Some(16),
            versiculo_fin: Some(18),
            capitulo_fin: None,
        })
    );
    assert_eq!(
        analizar_referencia("1 Corintios 13:4–7"),
        Some(CitaAnalizada {
            libro: 46,
            capitulo: 13,
            versiculo_inicio: Some(4),
            versiculo_fin: Some(7),
            capitulo_fin: None,
        })
    );
    assert_eq!(
        analizar_referencia("Salmo 23"),
        Some(CitaAnalizada {
            libro: 19,
            capitulo: 23,
            versiculo_inicio: None,
            versiculo_fin: None,
            capitulo_fin: None,
        })
    );
    assert_eq!(analizar_referencia("amor"), None);
    assert_eq!(analizar_referencia("de tal manera"), None);
    assert_eq!(
        formatear_referencia(
            Referencia {
                libro: 43,
                capitulo: 3,
                versiculo_inicio: 16,
                versiculo_fin: 18,
            },
            None,
        ),
        "Juan 3:16-18"
    );
}

// De test/bible.test.js: «cleanVerse quita notas, asteriscos y títulos de sección»
#[test]
fn limpiar_versiculo_quita_notas_asteriscos_y_titulos() {
    assert_eq!(
        limpiar_versiculo("\n [1] En el comienzo de todo, Dios creó el cielo y la tierra. "),
        "En el comienzo de todo, Dios creó el cielo y la tierra."
    );
    assert_eq!(
        limpiar_versiculo("se le apareció* a José;[4] y dijo"),
        "se le apareció a José; y dijo"
    );
    assert_eq!(
        limpiar_versiculo("\n\nI. Orígenes del mundo\n1. LA CREACIÓN Y LA CAÍDA\nPrimer[1] relato de la creación*.\nEn el[2] principio creó Dios el cielo y la tierra*. "),
        "En el principio creó Dios el cielo y la tierra."
    );
    assert_eq!(limpiar_versiculo("Tom &amp; Jerry &#243;"), "Tom & Jerry ó");
}

// De test/bible.test.js: «parseBible lee el formato .xmm»
#[test]
fn leer_biblia_formato_xmm() {
    let biblia = leer_biblia(
        "<bible><b n=\"Juan\"><c n=\"3\"><v n=\"16\">Porque de tal manera</v><v n=\"17\">--</v><v n=\"18\">\n (TEXT OMITTED) </v></c></b></bible>",
    )
    .expect("leer .xmm");
    assert_eq!(biblia.libros.len(), 1);
    assert_eq!(biblia.libros[0].n, 43);
    assert_eq!(
        biblia.libros[0].capitulos[0].versiculos,
        vec![Versiculo {
            n: 16,
            texto: "Porque de tal manera".to_string(),
        }]
    );
}

// De test/bible.test.js: «parseBible lee el formato .xml con libros numerados»
#[test]
fn leer_biblia_formato_xml_numerado() {
    let biblia = leer_biblia(
        "<bible translation=\"X\"><testament name=\"New\"><book number=\"43\"><chapter number=\"3\"><verse number=\"16\">16 Porque</verse></chapter></book></testament></bible>",
    )
    .expect("leer .xml");
    assert_eq!(biblia.libros[0].nombre, "Juan");
    assert_eq!(
        biblia.libros[0].capitulos[0].versiculos,
        vec![Versiculo {
            n: 16,
            texto: "Porque".to_string(),
        }]
    );
}

// Verificación adicional: un archivo dañado devuelve error y nunca entra en pánico.
#[test]
fn leer_biblia_archivo_danado_da_error() {
    assert_eq!(leer_biblia("no es xml"), Err(ErrorBiblia::FormatoNoReconocido));
    assert_eq!(
        leer_biblia("<bible><b n=\"Juan\"><c n=\"3\"><v n=\"1\">--</v></c></b></bible>"),
        Err(ErrorBiblia::SinContenido)
    );
}

// De test/bible.test.js: «describeVersion da nombres legibles»
#[test]
fn describir_version_nombres_legibles() {
    assert_eq!(
        describir_version("SpanishNVIBible.xml", ""),
        Version {
            id: "spanishnvibible".to_string(),
            nombre: "Nueva Versión Internacional".to_string(),
            sigla: "NVI".to_string(),
        }
    );
    assert_eq!(describir_version("La Biblia de Las Americas.xmm", "").sigla, "LBLA");
    assert_eq!(describir_version("Reina Valera 1909.xmm", "").sigla, "RV1909");
    assert_eq!(
        describir_version("Mi Biblia.xmm", ""),
        Version {
            id: "mi-biblia".to_string(),
            nombre: "Mi Biblia".to_string(),
            sigla: String::new(),
        }
    );
}

// De test/bible.test.js: «la cita rápida: las formas de escribir una cita que se leen bien»
#[test]
fn cita_rapida_formas_habituales() {
    let (_dir, lib, id) = biblioteca_rv1909();
    let casos = [
        ("Juan 3:16", "Juan 3:16"),
        ("juan 3 16", "Juan 3:16"),
        ("Jn 3:16", "Juan 3:16"),
        ("Jn3:16", "Juan 3:16"),
        ("Jn 3.16", "Juan 3:16"),
        ("Juan 3,16", "Juan 3:16"),
        ("JUAN 3:16", "Juan 3:16"),
        ("Juan 3:16-18", "Juan 3:16-18"),
        ("Juan 3:16 - 18", "Juan 3:16-18"),
        ("Juan 3:16–18", "Juan 3:16-18"),
        ("Juan 3", "Juan 3"),
        ("Génesis 1:1", "Génesis 1:1"),
        ("genesis 1 1", "Génesis 1:1"),
        ("Gn 1", "Génesis 1"),
        ("Gén 1:1-3", "Génesis 1:1-3"),
        ("exodo 20:3", "Éxodo 20:3"),
        ("Salmo 23", "Salmos 23"),
        ("Sal 119:105", "Salmos 119:105"),
        ("1 co 13 4", "1 Corintios 13:4"),
        ("1Co 13:4-7", "1 Corintios 13:4-7"),
        ("I Corintios 13", "1 Corintios 13"),
        ("I Co 13:4", "1 Corintios 13:4"),
        ("II Timoteo 3:16", "2 Timoteo 3:16"),
        ("2 Ti 3:16", "2 Timoteo 3:16"),
        ("1 Jn 4:8", "1 Juan 4:8"),
        ("Judas 1:24", "Judas 1:24"),
        ("Abdías 1:15", "Abdías 1:15"),
        ("Cantar de los cantares 2:4", "Cantares 2:4"),
        ("Hch 2:38", "Hechos 2:38"),
        ("Ap 21:4", "Apocalipsis 21:4"),
        ("Mateo 5,3-12", "Mateo 5:3-12"),
        ("Ro 8:28", "Romanos 8:28"),
        ("Malaquías 4:2", "Malaquías 4:2"),
        ("Joel 3:1", "Joel 3:1"),
        ("Pr 3:5-6", "Proverbios 3:5-6"),
    ];
    for (entrada, esperado) in casos {
        assert_eq!(cita_rapida(&lib, &id, entrada).as_deref(), Some(esperado), "{entrada}");
    }
    assert_eq!(cita_rapida(&lib, &id, "Sal 151"), None);
}

// De test/bible.test.js: «la cita rápida: libros de un solo capítulo sin el «1:» («Judas 24»)»
#[test]
fn cita_rapida_libros_un_capitulo() {
    let (_dir, lib, id) = biblioteca_rv1909();
    let entradas = ["Judas 24", "Filemón 4", "Abdías 15", "2 Juan 6", "3 Juan 14", "Judas 1", "Judas 3-5"];
    let esperados = ["Judas 1:24", "Filemón 1:4", "Abdías 1:15", "2 Juan 1:6", "3 Juan 1:14", "Judas 1", "Judas 1:3-5"];
    for (entrada, esperado) in entradas.into_iter().zip(esperados) {
        assert_eq!(cita_rapida(&lib, &id, entrada).as_deref(), Some(esperado), "{entrada}");
    }
}

// De test/bible.test.js: «la cita rápida: ordinales («1ra», «Primera de»)»
#[test]
fn cita_rapida_ordinales() {
    let (_dir, lib, id) = biblioteca_rv1909();
    let entradas = [
        "1ra Corintios 13",
        "1a Corintios 13",
        "1ro Samuel 3",
        "1era Corintios 13",
        "Primera de Corintios 13",
        "Primera Corintios",
        "Segunda Timoteo 3:16",
        "2da Timoteo 3:16",
        "2do Reyes 5",
        "Tercera de Juan",
        "3ra Juan",
    ];
    let esperados = [
        "1 Corintios 13",
        "1 Corintios 13",
        "1 Samuel 3",
        "1 Corintios 13",
        "1 Corintios 13",
        "1 Corintios 1",
        "2 Timoteo 3:16",
        "2 Timoteo 3:16",
        "2 Reyes 5",
        "3 Juan 1",
        "3 Juan 1",
    ];
    for (entrada, esperado) in entradas.into_iter().zip(esperados) {
        assert_eq!(cita_rapida(&lib, &id, entrada).as_deref(), Some(esperado), "{entrada}");
    }
}

// De test/bible.test.js: «la cita rápida: listas de versículos y «ss»»
#[test]
fn cita_rapida_listas_y_ss() {
    let (_dir, lib, id) = biblioteca_rv1909();
    for (entrada, esperado) in [
        ("Proverbios 3:5,6", "Proverbios 3:5-6"),
        ("Juan 3:16,18", "Juan 3:16-18"),
        ("Juan 3:16, 18-20", "Juan 3:16-20"),
        ("Juan 3,16", "Juan 3:16"),
        ("Mateo 5,3-12", "Mateo 5:3-12"),
        ("Juan 3:16ss", "Juan 3:16"),
        ("Juan 3:16 ss", "Juan 3:16"),
        ("Juan 3:16 y ss", "Juan 3:16"),
        ("Juan 3:16ss.", "Juan 3:16"),
    ] {
        assert_eq!(cita_rapida(&lib, &id, entrada).as_deref(), Some(esperado), "{entrada}");
    }
}

// De test/bible.test.js: «la cita rápida: de un capítulo a otro devuelve el primer trozo y los siguientes en more»
#[test]
fn cita_rapida_entre_capitulos_devuelve_more() {
    let (_dir, lib, id) = biblioteca_rv1909();
    let opts = OpcionesBusqueda {
        limite: 1,
        alcance: Alcance::Todo,
    };
    let res = lib.buscar(&id, "Juan 3:16-4:2", opts).expect("resultado");
    assert_eq!(
        res,
        ResultadoBusqueda::Cita {
            referencia: ReferenciaCita {
                libro: 43,
                capitulo: 3,
                versiculo_inicio: Some(16),
                versiculo_fin: Some(36),
            },
            etiqueta: "Juan 3:16-36".to_string(),
            mas: vec![PiezaCita {
                referencia: Referencia {
                    libro: 43,
                    capitulo: 4,
                    versiculo_inicio: 1,
                    versiculo_fin: 2,
                },
                etiqueta: "Juan 4:1-2".to_string(),
            }],
        }
    );
    let simple = lib.buscar(&id, "Juan 3:16-18", opts).expect("resultado simple");
    let json = serde_json::to_value(&simple).expect("serializar");
    assert!(json.get("more").is_none());
}

// De test/bible.test.js: «la cita rápida: un versículo que no existe no se ofrece como cita, y si solo se pasa el final se recorta»
#[test]
fn cita_rapida_versiculo_inexistente_o_recortado() {
    let (_dir, lib, id) = biblioteca_rv1909();
    assert_eq!(cita_rapida(&lib, &id, "Juan 3:99"), None);
    assert_eq!(cita_rapida(&lib, &id, "Juan 3:30-40").as_deref(), Some("Juan 3:30-36"));
}

// De test/bible.test.js: «la cita rápida: un capítulo o versículo que no existe busca texto y explica por qué en hint»
#[test]
fn cita_rapida_inexistente_busca_texto_con_hint() {
    let (_dir, lib, id) = biblioteca_rv1909();
    let opts = OpcionesBusqueda {
        limite: 1,
        alcance: Alcance::Todo,
    };

    let mal_cap = lib.buscar(&id, "Juan 22", opts).expect("Juan 22");
    match mal_cap {
        ResultadoBusqueda::Texto { pista, .. } => {
            assert_eq!(pista.as_deref(), Some("Juan tiene 21 capítulos."));
        }
        _ => panic!("se esperaba búsqueda de texto"),
    }

    let mal_sal = lib.buscar(&id, "Sal 151", opts).expect("Sal 151");
    match mal_sal {
        ResultadoBusqueda::Texto { pista, .. } => {
            assert_eq!(pista.as_deref(), Some("Salmos tiene 150 capítulos."));
        }
        _ => panic!("se esperaba búsqueda de texto"),
    }

    let mal_v = lib.buscar(&id, "Juan 3:99", opts).expect("Juan 3:99");
    match mal_v {
        ResultadoBusqueda::Texto { pista, .. } => {
            assert_eq!(pista.as_deref(), Some("Juan 3 tiene 36 versículos."));
        }
        _ => panic!("se esperaba búsqueda de texto"),
    }

    let amor = lib.buscar(&id, "amor", opts).expect("amor");
    let json = serde_json::to_value(&amor).expect("serializar");
    assert!(json.get("hint").is_none());
}

// ---- Pruebas de Biblioteca (de test/library.test.js) ----

fn biblioteca_prueba() -> (CarpetaTemp, Biblioteca) {
    let dir = CarpetaTemp::crear("manna-lib");
    fs::write(
        dir.ruta().join("Prueba.xmm"),
        "<bible>\n\
  <b n=\"Génesis\"><c n=\"1\"><v n=\"1\">En el principio creó Dios los cielos y la tierra.</v><v n=\"2\">Y la tierra estaba desordenada y vacía.</v></c>\n\
  <c n=\"2\"><v n=\"1\">Fueron, pues, acabados los cielos.</v></c></b>\n\
  <b n=\"Éxodo\"><c n=\"1\"><v n=\"1\">Estos son los nombres.</v></c></b>\n\
</bible>",
    )
    .expect("escribir Prueba.xmm");
    let lib = Biblioteca::nueva(dir.ruta());
    lib.escanear();
    (dir, lib)
}

// De test/library.test.js: «scan lista las versiones de la carpeta»
#[test]
fn biblioteca_escanear_lista_versiones() {
    let (_dir, lib) = biblioteca_prueba();
    assert_eq!(
        lib.escanear(),
        vec![Version {
            id: "prueba".to_string(),
            nombre: "Prueba".to_string(),
            sigla: String::new(),
        }]
    );
}

// De test/library.test.js: «passage resuelve rangos y los ajusta a lo que existe»
#[test]
fn biblioteca_pasaje_ajusta_rangos() {
    let (_dir, lib) = biblioteca_prueba();
    let p = lib
        .pasaje(
            "prueba",
            Referencia {
                libro: 1,
                capitulo: 1,
                versiculo_inicio: 1,
                versiculo_fin: 9,
            },
        )
        .expect("pasaje");
    assert_eq!(p.cita, "Génesis 1:1-2");
    assert_eq!(p.versiculos.len(), 2);
    assert_eq!(
        lib.pasaje(
            "prueba",
            Referencia {
                libro: 1,
                capitulo: 9,
                versiculo_inicio: 1,
                versiculo_fin: 0,
            },
        ),
        None
    );
}

// De test/library.test.js: «step cruza capítulos y libros»
#[test]
fn biblioteca_paso_cruza_capitulos_y_libros() {
    let (_dir, lib) = biblioteca_prueba();
    let en = |cap: u32, v: u32, libro: u32| Referencia {
        libro,
        capitulo: cap,
        versiculo_inicio: v,
        versiculo_fin: v,
    };
    assert_eq!(lib.paso("prueba", en(1, 1, 1), 1), Some(en(1, 2, 1)));
    assert_eq!(lib.paso("prueba", en(1, 2, 1), 1), Some(en(2, 1, 1)));
    assert_eq!(lib.paso("prueba", en(2, 1, 1), 1), Some(en(1, 1, 2)));
    assert_eq!(lib.paso("prueba", en(2, 1, 1), -1), Some(en(1, 2, 1)));
    assert_eq!(lib.paso("prueba", en(1, 1, 1), -1), None);
    assert_eq!(lib.paso("prueba", en(1, 1, 2), 1), None);
}

// De test/library.test.js: «search reconoce una cita y dice cómo se llama»
#[test]
fn biblioteca_buscar_cita_y_version_inexistente() {
    let (_dir, lib) = biblioteca_prueba();
    assert_eq!(
        lib.buscar("prueba", "gn 1:2", OpcionesBusqueda::default()),
        Some(ResultadoBusqueda::Cita {
            referencia: ReferenciaCita {
                libro: 1,
                capitulo: 1,
                versiculo_inicio: Some(2),
                versiculo_fin: Some(2),
            },
            etiqueta: "Génesis 1:2".to_string(),
            mas: Vec::new(),
        })
    );
    match lib.buscar("prueba", "genesis 2", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Cita { etiqueta, .. }) => assert_eq!(etiqueta, "Génesis 2"),
        other => panic!("esperaba cita, llegó {other:?}"),
    }
    assert_eq!(lib.buscar("no-existe", "gn 1", OpcionesBusqueda::default()), None);
}

// De test/library.test.js: «search busca texto sin depender de tildes y marca lo encontrado»
#[test]
fn biblioteca_buscar_texto_y_marcas() {
    let (_dir, lib) = biblioteca_prueba();
    let res = lib
        .buscar("prueba", "creo dios", OpcionesBusqueda::default())
        .expect("búsqueda");
    match res {
        ResultadoBusqueda::Texto {
            niveles,
            total,
            version,
            ..
        } => {
            assert_eq!(total, 1);
            assert_eq!(version.id, "prueba");
            assert_eq!(niveles.len(), 1);
            assert_eq!(niveles[0].id, NivelBusqueda::Exacta);
            assert_eq!(niveles[0].etiqueta, "Frase exacta");
            assert_eq!(niveles[0].total, 1);
            let hit = &niveles[0].resultados[0];
            assert_eq!(hit.cita, "Génesis 1:1");
            assert_eq!((hit.libro, hit.capitulo, hit.versiculo), (1, 1, 1));
            let marcados: Vec<String> = hit
                .marcas
                .iter()
                .map(|&[a, b]| recortar_utf16(&hit.texto, a, b))
                .collect();
            assert_eq!(marcados, vec!["creó Dios"]);
        }
        _ => panic!("se esperaba búsqueda de texto"),
    }
    match lib.buscar("prueba", "zzz", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Texto { total, .. }) => assert_eq!(total, 0),
        _ => panic!("se esperaba búsqueda de texto vacía"),
    }
}

// De test/library.test.js: «search abre el capítulo 1 de un libro escrito sin capítulo, si el texto no da nada»
#[test]
fn biblioteca_libro_sin_capitulo() {
    let (_dir, lib) = biblioteca_prueba();
    let otra = CarpetaTemp::crear("manna-libros");
    fs::write(
        otra.ruta().join("Libros.xmm"),
        "<bible><b n=\"1 Reyes\"><c n=\"1\"><v n=\"1\">Juan bautizaba en el desierto.</v></c></b></bible>",
    )
    .expect("escribir Libros.xmm");
    let libros = Biblioteca::nueva(otra.ruta());
    libros.escanear();

    for q in ["1 reyes", "1 Re", "I Reyes"] {
        assert_eq!(
            libros.buscar("libros", q, OpcionesBusqueda::default()),
            Some(ResultadoBusqueda::Cita {
                referencia: ReferenciaCita {
                    libro: 11,
                    capitulo: 1,
                    versiculo_inicio: None,
                    versiculo_fin: None,
                },
                etiqueta: "1 Reyes 1".to_string(),
                mas: Vec::new(),
            }),
            "{q}"
        );
    }
    match lib.buscar("prueba", "genesis", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Cita { etiqueta, .. }) => assert_eq!(etiqueta, "Génesis 1"),
        other => panic!("esperaba Génesis 1, llegó {other:?}"),
    }
    assert!(matches!(
        libros.buscar("libros", "juan", OpcionesBusqueda::default()),
        Some(ResultadoBusqueda::Texto { .. })
    ));
}

// De test/library.test.js: «sin la Reina-Valera 1960...», «con la Reina-Valera 1960...» y «los resultados van por niveles y limit...»
#[test]
fn biblioteca_version_de_busqueda_y_limite() {
    let dir = CarpetaTemp::crear("manna-versiones");
    let armar = |versos: &[(u32, &str)]| -> String {
        let cuerpo: String = versos
            .iter()
            .map(|(n, t)| format!("<v n=\"{n}\">{t}</v>"))
            .collect();
        format!("<bible><b n=\"Juan\"><c n=\"3\">{cuerpo}</c></b></bible>")
    };
    fs::write(
        dir.ruta().join("Moderna.xmm"),
        armar(&[
            (16, "Dios quiere tanto a la gente que entregó a su Hijo."),
            (17, "El Hijo no vino a condenar, sino a dar vida."),
        ]),
    )
    .expect("escribir Moderna.xmm");
    let versiones = Biblioteca::nueva(dir.ruta());
    versiones.escanear();

    // Sin RVR1960, busca en la versión elegida.
    assert_eq!(versiones.version_busqueda(None), None);
    assert_eq!(versiones.version_busqueda(Some("moderna")).as_deref(), Some("moderna"));
    match versiones.buscar("moderna", "quiere tanto", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Texto {
            version,
            total,
            niveles,
            ..
        }) => {
            assert_eq!(version.id, "moderna");
            assert_eq!(total, 1);
            assert_eq!(niveles[0].resultados[0].cita, "Juan 3:16");
        }
        _ => panic!("esperaba resultado de texto"),
    }

    // Con RVR1960 instalada, busca texto en ella aunque esté elegida otra.
    fs::write(
        dir.ruta().join("Reina Valera 1960.xmm"),
        armar(&[
            (16, "El amor de Dios alcanza a todo el mundo."),
            (17, "Dios envió a su Hijo para dar vida."),
            (18, "El que cree no es condenado."),
        ]),
    )
    .expect("escribir RVR1960");
    versiones.escanear();
    assert_eq!(versiones.version_busqueda(None).as_deref(), Some("reina-valera-1960"));
    assert_eq!(
        versiones.version_busqueda(Some("moderna")).as_deref(),
        Some("reina-valera-1960")
    );

    match versiones.buscar("moderna", "amor de dios", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Texto {
            version, niveles, ..
        }) => {
            assert_eq!(
                version,
                Version {
                    id: "reina-valera-1960".to_string(),
                    nombre: "Reina-Valera 1960".to_string(),
                    sigla: "RVR1960".to_string(),
                }
            );
            let hit = &niveles[0].resultados[0];
            assert_eq!(hit.cita, "Juan 3:16");
            assert_eq!((hit.libro, hit.capitulo, hit.versiculo), (43, 3, 16));
            let marcados: Vec<String> = hit
                .marcas
                .iter()
                .map(|&[a, b]| recortar_utf16(&hit.texto, a, b))
                .collect();
            assert_eq!(marcados, vec!["amor de Dios"]);
        }
        _ => panic!("esperaba resultado en RVR1960"),
    }
    match versiones.buscar("moderna", "quiere tanto", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Texto { total, .. }) => assert_eq!(total, 0),
        _ => panic!("esperaba 0 resultados"),
    }
    match versiones.buscar("moderna", "jn 3 17", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Cita { etiqueta, .. }) => assert_eq!(etiqueta, "Juan 3:17"),
        _ => panic!("esperaba cita"),
    }

    // Niveles y recorte con `limite` sin cambiar `total`.
    match versiones.buscar("moderna", "dios hijo", OpcionesBusqueda::default()) {
        Some(ResultadoBusqueda::Texto { niveles, .. }) => {
            assert_eq!(niveles.len(), 1);
            assert_eq!(niveles[0].id, NivelBusqueda::Palabras);
            assert_eq!(
                niveles[0].resultados.iter().map(|r| r.versiculo).collect::<Vec<_>>(),
                vec![17]
            );
        }
        _ => panic!("esperaba nivel palabras"),
    }
    match versiones.buscar(
        "moderna",
        "el",
        OpcionesBusqueda {
            limite: 1,
            alcance: Alcance::Todo,
        },
    ) {
        Some(ResultadoBusqueda::Texto { niveles, .. }) => {
            assert_eq!(niveles[0].resultados.len(), 1);
            assert_eq!(niveles[0].total, 2);
        }
        _ => panic!("esperaba recorte"),
    }
}

// De test/library.test.js: «la búsqueda se puede limitar al Antiguo o al Nuevo Testamento»
#[test]
fn biblioteca_alcance_antiguo_y_nuevo_testamento() {
    let dir = CarpetaTemp::crear("manna-testamentos");
    fs::write(
        dir.ruta().join("Dos.xmm"),
        "<bible>\n\
    <b n=\"Génesis\"><c n=\"1\"><v n=\"1\">En el principio fue creada la luz.</v></c></b>\n\
    <b n=\"Malaquías\"><c n=\"4\"><v n=\"6\">La luz volverá al final.</v></c></b>\n\
    <b n=\"Mateo\"><c n=\"5\"><v n=\"14\">Ustedes son la luz del mundo.</v></c></b>\n\
  </bible>",
    )
    .expect("escribir Dos.xmm");
    let lib = Biblioteca::nueva(dir.ruta());
    lib.escanear();

    let citas = |alcance_txt: &str| -> Vec<String> {
        match lib.buscar(
            "dos",
            "luz",
            OpcionesBusqueda {
                limite: 40,
                alcance: Alcance::desde_texto(alcance_txt),
            },
        ) {
            Some(ResultadoBusqueda::Texto { niveles, .. }) => niveles
                .into_iter()
                .flat_map(|n| n.resultados.into_iter().map(|r| r.cita))
                .collect(),
            _ => Vec::new(),
        }
    };

    assert_eq!(citas("all"), vec!["Génesis 1:1", "Malaquías 4:6", "Mateo 5:14"]);
    assert_eq!(citas("ot"), vec!["Génesis 1:1", "Malaquías 4:6"]);
    assert_eq!(citas("nt"), vec!["Mateo 5:14"]);
    assert_eq!(citas("otra-cosa"), citas("all"));

    match lib.buscar(
        "dos",
        "luz",
        OpcionesBusqueda {
            limite: 40,
            alcance: Alcance::desde_texto("nt"),
        },
    ) {
        Some(ResultadoBusqueda::Texto { alcance, total, .. }) => {
            assert_eq!(alcance, Alcance::Nuevo);
            assert_eq!(total, 1);
        }
        _ => panic!("esperaba texto"),
    }
    match lib.buscar(
        "dos",
        "luz",
        OpcionesBusqueda {
            limite: 40,
            alcance: Alcance::desde_texto("x"),
        },
    ) {
        Some(ResultadoBusqueda::Texto { alcance, .. }) => assert_eq!(alcance, Alcance::Todo),
        _ => panic!("esperaba texto"),
    }
}
