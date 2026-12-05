use manna_biblia::busqueda::{
    encontrar_marcas, plegar, preparar_consulta, raiz, Coincidencias, IndiceTexto, NivelBusqueda,
};
use std::collections::HashSet;

const TEXTOS: &[&str] = &[
    /* 0 */ "Porque de tal manera amó Dios al mundo, que ha dado a su Hijo unigénito.",
    /* 1 */ "El amor es sufrido, es benigno; el amor no tiene envidia.",
    /* 2 */ "Dios es amor; y el que permanece en amor, permanece en Dios.",
    /* 3 */ "Amados, amémonos unos a otros; porque el amor es de Dios.",
    /* 4 */ "Jehová es mi pastor; nada me faltará.",
    /* 5 */ "El Señor es mi pastor, nada me falta.",
    /* 6 */ "Y dio Dios al hombre toda planta.",
    /* 7 */ "La caridad es sufrida, es benigna.",
    /* 8 */ "Al mundo amó Dios de una manera tal.",
];

fn recortar_utf16(texto: &str, inicio: usize, fin: usize) -> String {
    let unidades: Vec<u16> = texto.encode_utf16().collect();
    String::from_utf16(&unidades[inicio..fin]).expect("tramo UTF-16 válido")
}

fn buscar_en_indice(indice: &IndiceTexto, consulta: &str) -> Coincidencias {
    indice.buscar(&preparar_consulta(consulta))
}

fn mismas_raices(palabras: &[&str]) {
    let distintas: HashSet<String> = palabras.iter().map(|w| raiz(&plegar(w))).collect();
    assert_eq!(distintas.len(), 1, "raíces distintas para: {:?}", palabras);
}

// De test/search.test.js: «fold quita tildes, mayúsculas y signos»
#[test]
fn plegar_quita_tildes_mayusculas_y_signos() {
    assert_eq!(plegar("¡Señor, ven!  ¿Hasta cuándo?"), "senor ven hasta cuando");
    assert_eq!(plegar("  Él dijo: «Yo soy»."), "el dijo yo soy");
    assert_eq!(plegar("1 Corintios 13:4-7"), "1 corintios 13 4 7");
    assert_eq!(plegar("..."), "");
}

// De test/search.test.js: «stem junta las formas regulares de una misma palabra»
#[test]
fn raiz_junta_formas_regulares() {
    mismas_raices(&["salvar", "salvó", "salvación", "salvador", "salvos", "salvará"]);
    mismas_raices(&["perdón", "perdonar", "perdonó", "perdonados"]);
    mismas_raices(&["creer", "cree", "creyó", "creyeron", "creyentes", "creído"]);
    mismas_raices(&["santo", "santos", "santa", "santidad"]);
    mismas_raices(&["verdad", "verdades", "verdadero", "verdaderamente"]);
    mismas_raices(&["mujer", "mujeres"]);
    mismas_raices(&["judío", "judíos", "judía"]);
    mismas_raices(&["hermano", "hermanos", "hermana"]);
    mismas_raices(&["reino", "reinar", "reinó", "reina"]);
}

// De test/search.test.js: «stem conoce los verbos irregulares y las palabras cortas más usados»
#[test]
fn raiz_conoce_verbos_irregulares_y_palabras_cortas() {
    mismas_raices(&["amar", "amó", "amor", "amado", "amaos"]);
    mismas_raices(&["orar", "oraba", "oración", "oraciones", "orad"]);
    mismas_raices(&["decir", "dijo", "dice", "dicho", "dirá"]);
    mismas_raices(&["hacer", "hizo", "hecho", "haré"]);
    mismas_raices(&["venir", "viene", "vendrá", "vinieron"]);
    mismas_raices(&["morir", "murió", "muerte", "muertos"]);
    mismas_raices(&["poder", "puede", "pudo", "podrá"]);
    mismas_raices(&["siervo", "servir", "sirve"]);
    mismas_raices(&["luz", "luces"]);
    mismas_raices(&["bendecir", "bendijo", "bendito", "bendición"]);
}

// De test/search.test.js: «stem no junta palabras que se parecen pero no son la misma»
#[test]
fn raiz_no_junta_palabras_distintas() {
    let pares = [
        ("Dios", "dio"),
        ("amén", "amar"),
        ("vino", "venir"),
        ("hacia", "hacer"),
        ("hermano", "hermoso"),
        ("creación", "creer"),
        ("caridad", "cara"),
        ("perdón", "perder"),
        ("oro", "orar"),
    ];
    for (a, b) in pares {
        assert_ne!(raiz(&plegar(a)), raiz(&plegar(b)), "{a} / {b}");
    }
}

// De test/search.test.js: «nivel 1: la frase exacta, sin importar tildes, mayúsculas ni signos»
#[test]
fn nivel_1_frase_exacta() {
    let indice = IndiceTexto::crear(TEXTOS);
    assert_eq!(buscar_en_indice(&indice, "amó dios al mundo").exactas, vec![0]);
    assert_eq!(buscar_en_indice(&indice, "AMO DIOS AL MUNDO").exactas, vec![0]);
    assert_eq!(buscar_en_indice(&indice, "benigno el amor").exactas, vec![1]);
    assert_eq!(buscar_en_indice(&indice, "es mi pastor").exactas, vec![4, 5]);
}

// De test/search.test.js: «nivel 1: la última palabra puede estar a medio escribir, y las completas van primero»
#[test]
fn nivel_1_ultima_palabra_a_medias_y_completas_primero() {
    let indice = IndiceTexto::crear(TEXTOS);
    assert_eq!(buscar_en_indice(&indice, "de tal mane").exactas, vec![0]);
    assert_eq!(buscar_en_indice(&indice, "dio").exactas, vec![6, 0, 2, 3, 8]);
    assert_eq!(buscar_en_indice(&indice, "de ta manera").exactas, Vec::<usize>::new());
}

// De test/search.test.js: «nivel 2: todas las palabras en cualquier orden, sin repetir lo del nivel 1»
#[test]
fn nivel_2_todas_las_palabras() {
    let indice = IndiceTexto::crear(TEXTOS);
    let encontrado = buscar_en_indice(&indice, "amó dios al mundo");
    assert_eq!(encontrado.exactas, vec![0]);
    assert_eq!(encontrado.palabras, vec![8]);
    assert_eq!(buscar_en_indice(&indice, "el amor de dios").palabras, vec![2, 3]);
}

// De test/search.test.js: «nivel 3: otras formas de la palabra y sinónimos, sin repetir los niveles anteriores»
#[test]
fn nivel_3_parecidas_y_sinonimos() {
    let indice = IndiceTexto::crear(TEXTOS);
    let amor = buscar_en_indice(&indice, "amor");
    assert_eq!(amor.exactas, vec![1, 2, 3]);
    assert_eq!(amor.parecidas, vec![0, 7, 8]);

    let pastor = buscar_en_indice(&indice, "Señor pastor");
    assert_eq!(pastor.palabras, vec![5]);
    assert_eq!(pastor.parecidas, vec![4]);
}

// De test/search.test.js: «una búsqueda de menos de dos letras no devuelve nada»
#[test]
fn busqueda_menor_de_dos_letras_vacia() {
    let indice = IndiceTexto::crear(TEXTOS);
    assert_eq!(buscar_en_indice(&indice, "a"), Coincidencias::default());
    assert_eq!(buscar_en_indice(&indice, "  "), Coincidencias::default());
    assert!(preparar_consulta("¿?").vacia);
}

// De test/search.test.js: «findMarks señala en el texto original lo que coincidió»
#[test]
fn marcas_senalan_lo_encontrado_en_original() {
    let marcar = |texto: &str, consulta: &str, nivel: NivelBusqueda| -> Vec<String> {
        encontrar_marcas(texto, &preparar_consulta(consulta), nivel)
            .into_iter()
            .map(|[a, b]| recortar_utf16(texto, a, b))
            .collect()
    };

    assert_eq!(marcar(TEXTOS[0], "amo dios al mundo", NivelBusqueda::Exacta), vec!["amó Dios al mundo"]);
    assert_eq!(marcar(TEXTOS[1], "benigno el amor", NivelBusqueda::Exacta), vec!["benigno; el amor"]);
    assert_eq!(marcar(TEXTOS[0], "de tal mane", NivelBusqueda::Exacta), vec!["de tal mane"]);
    assert_eq!(marcar(TEXTOS[2], "amor", NivelBusqueda::Exacta), vec!["amor", "amor"]);
    assert_eq!(marcar(TEXTOS[8], "amó dios al mundo", NivelBusqueda::Palabras), vec!["mundo", "amó", "Dios"]);
    assert_eq!(marcar(TEXTOS[3], "amor", NivelBusqueda::Parecidas), vec!["Amados", "amor"]);
    assert_eq!(marcar(TEXTOS[4], "señor pastor", NivelBusqueda::Parecidas), vec!["Jehová", "pastor"]);
    // Una tilde escrita como carácter combinante aparte queda dentro de la marca.
    assert_eq!(marcar("Jehova\u{0301} es bueno", "jehova", NivelBusqueda::Exacta), vec!["Jehova\u{0301}"]);
}
