//! Búsqueda de texto por niveles compartida entre la Biblia y el himnario.
//!
//! Sin importar tildes ni mayúsculas, con índice de palabras:
//! - `Exacta`: la frase tal cual (la última palabra puede estar a medio escribir).
//! - `Palabras`: todas las palabras con contenido, en cualquier orden.
//! - `Parecidas`: otras formas de las mismas palabras (raíces e irregulares) y sinónimos bíblicos.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

const MAX_PALABRAS: usize = 12;

/// Nivel en el que coincidió un resultado de búsqueda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NivelBusqueda {
    #[serde(rename = "exact")]
    Exacta,
    #[serde(rename = "words")]
    Palabras,
    #[serde(rename = "similar")]
    Parecidas,
}

impl NivelBusqueda {
    pub fn etiqueta(self) -> &'static str {
        match self {
            NivelBusqueda::Exacta => "Frase exacta",
            NivelBusqueda::Palabras => "Todas las palabras",
            NivelBusqueda::Parecidas => "Parecidas",
        }
    }
}

/// Consulta ya plegada y lista para pasarse por uno o varios índices.
#[derive(Debug, Clone)]
pub struct Consulta {
    pub palabras: Vec<String>,
    pub contenido: Vec<String>,
    pub raices: Vec<HashSet<String>>,
    pub frase: String,
    pub ultima: String,
    pub vacia: bool,
    pub todas_las_raices: HashSet<String>,
}

/// Posiciones de los documentos encontrados en un índice, sin repetir entre niveles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coincidencias {
    pub exactas: Vec<usize>,
    pub palabras: Vec<usize>,
    pub parecidas: Vec<usize>,
}

fn es_marca_combinante(c: char) -> bool {
    ('\u{0300}'..='\u{036f}').contains(&c)
}

/// Minúsculas, sin tildes ni signos, un solo espacio entre palabras.
pub fn plegar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut en_hueco = false;
    for ch in texto.nfd() {
        if es_marca_combinante(ch) {
            continue;
        }
        for low in ch.to_lowercase() {
            if low.is_ascii_lowercase() || low.is_ascii_digit() {
                if en_hueco && !salida.is_empty() {
                    salida.push(' ');
                }
                en_hueco = false;
                salida.push(low);
            } else {
                en_hueco = true;
            }
        }
    }
    salida
}

// Los índices devueltos van en unidades UTF-16 porque la interfaz web corta con `String.prototype.slice`.
fn plegar_con_mapa(texto: &str) -> (String, Vec<(usize, usize)>, Vec<(usize, usize, char)>) {
    let mut plegado = String::with_capacity(texto.len());
    let mut mapa = Vec::with_capacity(texto.len());
    let mut caracteres = Vec::new();
    let mut hueco = false;
    let mut pos_utf16 = 0usize;
    let mut buf = [0u8; 4];

    for ch in texto.chars() {
        let len16 = ch.len_utf16();
        let fin_utf16 = pos_utf16 + len16;
        caracteres.push((pos_utf16, fin_utf16, ch));
        let s = ch.encode_utf8(&mut buf);
        for dec in s.nfd() {
            if es_marca_combinante(dec) {
                continue;
            }
            for low in dec.to_lowercase() {
                if low.is_ascii_lowercase() || low.is_ascii_digit() {
                    if hueco && !plegado.is_empty() {
                        plegado.push(' ');
                        mapa.push((pos_utf16, fin_utf16));
                    }
                    hueco = false;
                    plegado.push(low);
                    mapa.push((pos_utf16, fin_utf16));
                } else {
                    hueco = true;
                }
            }
        }
        pos_utf16 = fin_utf16;
    }

    (plegado, mapa, caracteres)
}

// ---- Raíces de palabras ----

// Se omiten a propósito las formas que también son otra palabra («vino», «amén», «oro», «sabia», «hacia»).
const FAMILIAS: &[(&str, &str)] = &[
    ("=am", "amar ama amo amas aman amamos amais amaba amaban amabas amado amada amados amadas amando amare amaras amara amaran amaremos ames ame amemos amaos amad amaron amaste amasteis amor amores amante amantes"),
    ("=or", "orar ora oras oran oramos oraba oraban orado orando orare oraras orara oraran orad oren ores oraron oraste oracion oraciones"),
    ("=dar", "dar da doy das dan damos dais daba daban dado dada dados dadas dando dare daras dara daran daremos den des demos dad dio diste dimos disteis dieron diera dieras dieran diese diere dadme dadle dale dales danos dame"),
    ("dec", "decir dice dices dicen digo decimos decis decia decian dicho dicha dichos diciendo dire diras dira diran diremos diga digas digan digamos decid dijo dije dijiste dijimos dijisteis dijeron dijera dijere dijese dijeran"),
    ("hac", "hacer hace haces hacen hago hacemos haceis hacian hecho hecha hechos hechas haciendo hare haras hara haran haremos haga hagas hagan hagamos haced hizo hice hiciste hicimos hicisteis hicieron hiciera hiciere hiciese hicieran"),
    ("=venir", "venir viene vienes vienen vengo venimos venis venia venian venido venida viniendo vendre vendras vendra vendran vendremos venga vengas vengan vengamos venid vine viniste vinimos vinisteis vinieron viniera viniere viniese vinieran"),
    ("=ver", "ver veo ves vemos veis veia veian visto vistos viendo vere vera veran veremos vea veas vean veamos ved vio viste vimos visteis vieron viera viere viese vieran"),
    ("=tener", "tener tiene tienes tienen tengo tenemos teneis tenia tenian tenido teniendo tendre tendras tendra tendran tendremos tenga tengas tengan tengamos tened tuvo tuve tuviste tuvimos tuvisteis tuvieron tuviera tuviere tuviese tuvieran"),
    ("pod", "poder puede puedes pueden puedo podemos podeis podia podian podido pudiendo podre podras podra podran podremos pueda puedas puedan podamos pudo pude pudiste pudimos pudisteis pudieron pudiera pudiere pudiese pudieran"),
    ("quer", "querer quiere quieres quieren quiero queremos quereis queria querian queriendo querre querras querra querran quiera quieras quieran queramos quiso quise quisiste quisimos quisieron quisiera quisiere quisiese quisieran"),
    ("sab", "saber sabe sabes saben sabemos sabeis sabian sabido sabiendo sabre sabras sabra sabran sabremos sepa sepas sepan sepamos sabed supo supe supiste supimos supisteis supieron supiera supiere supiese supieran"),
    ("=morir", "morir muere mueres mueren muero morimos moris moria morian muerto muerta muertos muertas muriendo morire moriras morira moriran moriremos muera mueras mueran muramos morid murio moriste murieron muriera muriere muriese murieran muerte muertes"),
    ("=oir", "oir oye oyes oyen oigo oimos oia oian oido oyendo oire oiras oira oiran oiremos oiga oigas oigan oigamos oid oyo oiste oyeron oyera oyere oyese oyeran"),
    ("pon", "poner pone pones ponen pongo ponemos poneis ponia ponian puesto puesta puestos puestas poniendo pondre pondras pondra pondran pondremos ponga pongas pongan pongamos poned puso puse pusiste pusimos pusisteis pusieron pusiera pusiere pusiese pusieran"),
    ("sal", "salgo saldre saldras saldra saldran saldremos salga salgas salgan salgamos"),
    ("tra", "traer trae traen traigo traia traido trayendo traere traiga traigan trajo traje trajiste trajimos trajeron trajera"),
    ("=caer", "caer cae caen caigo caia caido cayendo caere caiga caigan cayo caiste caimos cayeron cayera"),
    ("ped", "pide pides piden pido pida pidas pidan pidio pidieron pidiendo pidiera"),
    ("segu", "sigue sigues siguen sigo siga sigas sigan siguio siguieron siguiendo siguiera"),
    ("serv", "sirve sirves sirven sirvo sirva sirvan sirvio sirvieron sirviendo siervo sierva siervos siervas"),
    ("sent", "siente sientes sienten siento sienta sintio sintieron sintiendo"),
    ("dorm", "duerme duermes duermen duermo duerma durmio durmieron durmiendo"),
    ("volv", "vuelve vuelves vuelven vuelvo vuelva vuelvan vuelto vueltos volved"),
    ("nac", "nazca nazco nazcan"),
    ("conoc", "conozco conozca conozcas conozcan"),
    ("bendec", "bendice bendices bendicen bendigo bendijo bendije bendijeron bendiga bendigas bendigan bendito bendita benditos benditas bendicion bendiciones bendiciendo"),
    ("maldec", "maldice maldicen maldijo maldijeron maldito maldita malditos malditas maldicion maldiciones"),
    ("rog", "ruega ruegas ruegan ruego ruegue rueguen"),
    ("mostr", "muestra muestras muestran muestro muestre muestren"),
    ("encontr", "encuentra encuentras encuentran encuentro encuentre encuentren"),
    ("perd", "pierde pierdes pierden pierdo pierda pierdan"),
    ("entend", "entiende entiendes entienden entiendo entienda entiendan"),
    ("pens", "piensa piensas piensan pienso piense piensen"),
    ("despert", "despierta despiertas despiertan despierto despierte"),
    ("tem", "temor temores"),
    ("repos", "reposo reposos"),
    // «creó» (crear) y «creo» (creer) se escriben igual sin tilde: solo se separan las formas inequívocas.
    ("=crear", "crear creado creada creados creadas creando creacion creador creaste crearon creare creara"),
    ("=leer", "leer lee leen leo leia leido leyo leyeron leyendo leed"),
    ("luz", "luces"),
    ("voz", "voces"),
    ("vez", "veces"),
    ("cruz", "cruces"),
    ("pez", "peces"),
    ("juez", "jueces"),
    ("feliz", "felices"),
    ("raiz", "raices"),
];

const INTACTAS: &str = "dios jesus mas pues tres seis cruz feliz amen caridad hacia";

const TERMINACIONES_TEXTO: &str = "
  amientos imientos amiento imiento aciones uciones iciones acion ucion icion adores adoras ador adora
  ancias encias ancia encia idades idad ables ibles able ible istas ista ismos ismo osos osas oso osa
  ivos ivas ivo iva antes entes ante ente yentes yente eros eras ero era
  ieramos aramos iesemos asemos abamos iamos ieron yeron aron asteis isteis abais aremos eremos iremos
  arian erian irian aria eria iria aran eran iran aras iras ara iera ieras yera yere yese yeran iese ieses ase ases
  aste iste aban abas aba ian ias ia adas idas ados idos ada ida ado ido ando iendo yendo
  amos emos imos ais eis are ere ire ares eres ires ar er ir an en as es ios io yo os a e o s
";

const SINONIMOS_TEXTO: &[&str] = &[
    "senor jehova yahve adonai",
    "cristo mesias ungido",
    "diablo satanas maligno tentador",
    "misericordia compasion piedad clemencia",
    "gozo alegria regocijo jubilo",
    "pecado transgresion iniquidad maldad rebelion",
    "salvacion redencion rescate",
    "amor caridad",
    "temor miedo",
    "mandamiento precepto estatuto ordenanza",
    "siervo esclavo criado",
    "templo santuario tabernaculo",
    "oracion plegaria ruego suplica",
    "reposo descanso",
    "camino senda vereda",
    "pacto alianza",
    "gentiles naciones paganos",
    "iglesia congregacion asamblea",
];

const COMUNES_TEXTO: &str = "de la el los las y a en que del al un una unos unas por con se su sus lo le les es no mi mis tu tus te me ni o e u si ya pero como para son fue era ha he han";

struct Tablas {
    irregulares: HashMap<&'static str, &'static str>,
    intactas: HashSet<&'static str>,
    terminaciones: Vec<&'static str>,
    sinonimos: HashMap<String, Vec<String>>,
    comunes: HashSet<&'static str>,
}

fn tablas() -> &'static Tablas {
    static TABLAS: OnceLock<Tablas> = OnceLock::new();
    TABLAS.get_or_init(|| {
        let mut irregulares = HashMap::new();
        for &(raiz_str, formas) in FAMILIAS {
            for forma in formas.split_whitespace() {
                irregulares.insert(forma, raiz_str);
            }
        }
        let intactas: HashSet<&'static str> = INTACTAS.split_whitespace().collect();
        let mut terminaciones: Vec<&'static str> = TERMINACIONES_TEXTO.split_whitespace().collect();
        terminaciones.sort_by_key(|t| std::cmp::Reverse(t.len()));
        let comunes: HashSet<&'static str> = COMUNES_TEXTO.split_whitespace().collect();

        let mut sinonimos: HashMap<String, Vec<String>> = HashMap::new();
        for &grupo_texto in SINONIMOS_TEXTO {
            let mut grupo = Vec::new();
            for palabra in grupo_texto.split_whitespace() {
                let s = raiz_con_tablas(palabra, &irregulares, &intactas, &terminaciones);
                if !grupo.contains(&s) {
                    grupo.push(s);
                }
            }
            for s in &grupo {
                sinonimos.insert(s.clone(), grupo.clone());
            }
        }

        Tablas {
            irregulares,
            intactas,
            terminaciones,
            sinonimos,
            comunes,
        }
    })
}

fn raiz_con_tablas(
    palabra: &str,
    irregulares: &HashMap<&'static str, &'static str>,
    intactas: &HashSet<&'static str>,
    terminaciones: &[&'static str],
) -> String {
    if let Some(&conocida) = irregulares.get(palabra) {
        return conocida.to_string();
    }
    if palabra.len() <= 3
        || intactas.contains(palabra)
        || palabra.bytes().any(|b| b.is_ascii_digit())
    {
        return palabra.to_string();
    }
    let base = if palabra.ends_with("mente") && palabra.len() >= 9 {
        &palabra[..palabra.len() - 5]
    } else {
        palabra
    };
    for &fin in terminaciones {
        if base.len() >= fin.len() + 3 && base.ends_with(fin) {
            return base[..base.len() - fin.len()].to_string();
        }
    }
    base.to_string()
}

/// Raíz aproximada de una palabra ya plegada con [`plegar`].
pub fn raiz(palabra: &str) -> String {
    let t = tablas();
    raiz_con_tablas(palabra, &t.irregulares, &t.intactas, &t.terminaciones)
}

/// Prepara una búsqueda una sola vez para pasarla después por uno o varios índices.
pub fn preparar_consulta(texto: &str) -> Consulta {
    let t = tablas();
    let recorte: String = texto.chars().take(200).collect();
    let palabras: Vec<String> = plegar(&recorte)
        .split(' ')
        .filter(|w| !w.is_empty())
        .take(MAX_PALABRAS)
        .map(String::from)
        .collect();
    let elegidas: Vec<String> = palabras
        .iter()
        .filter(|w| !t.comunes.contains(w.as_str()))
        .cloned()
        .collect();
    let contenido = if elegidas.is_empty() {
        palabras.clone()
    } else {
        elegidas
    };
    let raices: Vec<HashSet<String>> = contenido
        .iter()
        .map(|w| {
            let propia = raiz(w);
            let mut conjunto = HashSet::new();
            if let Some(grupo) = t.sinonimos.get(&propia) {
                for s in grupo {
                    conjunto.insert(s.clone());
                }
            }
            conjunto.insert(propia);
            conjunto
        })
        .collect();
    let ultima = palabras.last().cloned().unwrap_or_default();
    let frase = palabras.join(" ");
    let vacia = palabras.iter().map(String::len).sum::<usize>() < 2;
    let mut todas_las_raices = HashSet::new();
    for conjunto in &raices {
        for r in conjunto {
            todas_las_raices.insert(r.clone());
        }
    }
    Consulta {
        palabras,
        contenido,
        raices,
        frase,
        ultima,
        vacia,
        todas_las_raices,
    }
}

// ---- Índice ----

fn intersectar(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut salida = Vec::with_capacity(a.len().min(b.len()));
    let mut i = 0;
    let mut j = 0;
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                salida.push(a[i]);
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    salida
}

fn todas(mut conjuntos: Vec<Vec<u32>>) -> Vec<u32> {
    if conjuntos.is_empty() {
        return Vec::new();
    }
    conjuntos.sort_by_key(Vec::len);
    let mut iter = conjuntos.into_iter();
    let mut acc = iter.next().unwrap_or_default();
    for siguiente in iter {
        if acc.is_empty() {
            break;
        }
        acc = intersectar(&acc, &siguiente);
    }
    acc
}

/// Índice compacto de un conjunto de textos (versículos de una versión o letras de un himnario).
#[derive(Debug, Clone)]
pub struct IndiceTexto {
    cantidad: usize,
    plegados: Vec<String>,
    vocabulario: Vec<String>,
    inicios: Vec<usize>,
    tabla: Vec<u32>,
    familias: HashMap<String, Vec<usize>>,
}

impl IndiceTexto {
    /// Construye el índice de palabras para una lista de textos.
    pub fn crear<S: AsRef<str>>(textos: &[S]) -> Self {
        let cantidad = textos.len();
        let mut plegados = Vec::with_capacity(cantidad);
        let mut listas: HashMap<String, Vec<u32>> = HashMap::new();

        for (i, texto) in textos.iter().enumerate() {
            let plano = plegar(texto.as_ref());
            plegados.push(format!(" {plano} "));
            if plano.is_empty() {
                continue;
            }
            let doc = i as u32;
            for palabra in plano.split(' ') {
                let docs = listas.entry(palabra.to_string()).or_default();
                if docs.last().copied() != Some(doc) {
                    docs.push(doc);
                }
            }
        }

        let mut vocabulario: Vec<String> = listas.keys().cloned().collect();
        vocabulario.sort();

        let mut inicios = Vec::with_capacity(vocabulario.len() + 1);
        inicios.push(0);
        for palabra in &vocabulario {
            let anterior = inicios.last().copied().unwrap_or(0);
            let largo = listas.get(palabra).map_or(0, Vec::len);
            inicios.push(anterior + largo);
        }

        let total_entradas = inicios.last().copied().unwrap_or(0);
        let mut tabla = Vec::with_capacity(total_entradas);
        let mut familias: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, palabra) in vocabulario.iter().enumerate() {
            if let Some(docs) = listas.get(palabra) {
                tabla.extend_from_slice(docs);
            }
            let r = raiz(palabra);
            familias.entry(r).or_default().push(i);
        }

        Self {
            cantidad,
            plegados,
            vocabulario,
            inicios,
            tabla,
            familias,
        }
    }

    pub fn cantidad(&self) -> usize {
        self.cantidad
    }

    fn docs_de_palabra(&self, idx: usize) -> &[u32] {
        &self.tabla[self.inicios[idx]..self.inicios[idx + 1]]
    }

    fn limite_inferior(&self, prefijo: &str) -> usize {
        self.vocabulario
            .partition_point(|palabra| palabra.as_str() < prefijo)
    }

    fn empezando_por(&self, prefijo: &str) -> Vec<usize> {
        let mut salida = Vec::new();
        let inicio = self.limite_inferior(prefijo);
        for i in inicio..self.vocabulario.len() {
            if self.vocabulario[i].starts_with(prefijo) {
                salida.push(i);
            } else {
                break;
            }
        }
        salida
    }

    fn docs_palabra_exacta(&self, palabra: &str) -> Vec<u32> {
        let i = self.limite_inferior(palabra);
        if self.vocabulario.get(i).map(String::as_str) == Some(palabra) {
            self.docs_de_palabra(i).to_vec()
        } else {
            Vec::new()
        }
    }

    fn unir(&self, indices_palabras: &[usize]) -> Vec<u32> {
        if indices_palabras.is_empty() {
            return Vec::new();
        }
        if indices_palabras.len() == 1 {
            return self.docs_de_palabra(indices_palabras[0]).to_vec();
        }
        let mut visto = vec![false; self.cantidad];
        let mut cuenta = 0usize;
        for &i in indices_palabras {
            for &doc in self.docs_de_palabra(i) {
                let d = doc as usize;
                if !visto[d] {
                    visto[d] = true;
                    cuenta += 1;
                }
            }
        }
        let mut salida = Vec::with_capacity(cuenta);
        for (doc, &esta) in visto.iter().enumerate() {
            if esta {
                salida.push(doc as u32);
            }
        }
        salida
    }

    /// Devuelve las posiciones de los textos que coinciden por nivel, sin repetir entre niveles.
    pub fn buscar(&self, consulta: &Consulta) -> Coincidencias {
        if consulta.vacia {
            return Coincidencias::default();
        }

        // La última palabra puede estar a medio escribir: vale cualquier palabra que empiece así.
        let palabras_ultima = self.empezando_por(&consulta.ultima);
        let docs_ultima = self.unir(&palabras_ultima);
        let docs_de = |palabra: &str| -> Vec<u32> {
            if palabra == consulta.ultima {
                docs_ultima.clone()
            } else {
                self.docs_palabra_exacta(palabra)
            }
        };

        let mut tomados = vec![false; self.cantidad];
        let mut tomar = |docs: Vec<u32>| -> Vec<usize> {
            let mut nuevos = Vec::new();
            for doc in docs {
                let d = doc as usize;
                if !tomados[d] {
                    tomados[d] = true;
                    nuevos.push(d);
                }
            }
            nuevos
        };

        // 1. La frase tal cual. Primero las que terminan en palabra completa.
        let mut completas = Vec::new();
        let mut parciales = Vec::new();
        let aguja = format!(" {}", consulta.frase);
        let aguja_completa = format!("{aguja} ");
        let candidatos_exactos = todas(
            consulta
                .palabras
                .iter()
                .map(|w| docs_de(w))
                .collect(),
        );
        for doc in candidatos_exactos {
            let texto = &self.plegados[doc as usize];
            if !texto.contains(&aguja) {
                continue;
            }
            if texto.contains(&aguja_completa) {
                completas.push(doc);
            } else {
                parciales.push(doc);
            }
        }
        completas.extend(parciales);
        let exactas = tomar(completas);

        // 2. Todas las palabras con contenido, en cualquier orden.
        let juntas = tomar(todas(
            consulta
                .contenido
                .iter()
                .map(|w| docs_de(w))
                .collect(),
        ));

        // 3. Parecidas: cada palabra en cualquiera de sus formas o por un sinónimo.
        let conjuntos_parecidos: Vec<Vec<u32>> = consulta
            .raices
            .iter()
            .enumerate()
            .map(|(i, conjunto_raices)| {
                let mut indices = Vec::new();
                for r in conjunto_raices {
                    if let Some(familia) = self.familias.get(r) {
                        indices.extend_from_slice(familia);
                    }
                }
                if consulta.contenido[i] == consulta.ultima {
                    indices.extend_from_slice(&palabras_ultima);
                }
                self.unir(&indices)
            })
            .collect();
        let parecidas = tomar(todas(conjuntos_parecidos));

        Coincidencias {
            exactas,
            palabras: juntas,
            parecidas,
        }
    }
}

// ---- Marcar lo encontrado ----

/// Tramos `[inicio, fin)` (en unidades UTF-16, compatibles con `String.prototype.slice` en la web)
/// del texto original que hay que resaltar para un resultado de ese nivel.
pub fn encontrar_marcas(texto: &str, consulta: &Consulta, nivel: NivelBusqueda) -> Vec<[usize; 2]> {
    if consulta.frase.is_empty() {
        return Vec::new();
    }
    let (plegado, mapa, caracteres) = plegar_con_mapa(texto);
    let mut tramos: Vec<(usize, usize)> = Vec::new();

    if nivel == NivelBusqueda::Exacta {
        // Solo donde la frase empieza en principio de palabra.
        let bytes = plegado.as_bytes();
        let mut desde = 0usize;
        while let Some(rel) = plegado[desde..].find(&consulta.frase) {
            let en = desde + rel;
            if en == 0 || bytes[en - 1] == b' ' {
                let fin = en + consulta.frase.len();
                if fin > en {
                    tramos.push((en, fin));
                }
            }
            desde = en + 1;
        }
    } else {
        let mut inicio = 0usize;
        for palabra in plegado.split(' ') {
            let fin = inicio + palabra.len();
            if fin > inicio {
                let coincide_ultima = !consulta.ultima.is_empty()
                    && palabra.starts_with(&consulta.ultima)
                    && consulta.contenido.iter().any(|w| w == &consulta.ultima);
                let coincide = match nivel {
                    NivelBusqueda::Palabras => {
                        consulta.contenido.iter().any(|w| w == palabra) || coincide_ultima
                    }
                    NivelBusqueda::Parecidas => {
                        consulta.todas_las_raices.contains(&raiz(palabra)) || coincide_ultima
                    }
                    NivelBusqueda::Exacta => false,
                };
                if coincide {
                    tramos.push((inicio, fin));
                }
            }
            inicio = fin + 1;
        }
    }

    // De posiciones en el texto plegado a posiciones en el original (una tilde suelta va con su letra).
    tramos
        .into_iter()
        .map(|(inicio, fin)| {
            let desde = mapa[inicio].0;
            let mut hasta = mapa[fin - 1].1;
            let idx = caracteres.partition_point(|&(ini, _, _)| ini < hasta);
            for &(_, fin_c, ch) in &caracteres[idx..] {
                if es_marca_combinante(ch) {
                    hasta = fin_c;
                } else {
                    break;
                }
            }
            [desde, hasta]
        })
        .collect()
}
