//! Biblioteca de biblias: escanea la carpeta de versiones, carga cada archivo al primer uso
//! y ofrece lectura por posición, paso de versículos, búsqueda por niveles y soporte para citas.

use crate::busqueda::{encontrar_marcas, preparar_consulta, IndiceTexto, NivelBusqueda};
use crate::canon::{buscar_libro, normalizar};
use crate::citas::{detectar_citas, revisar_citas, FuenteCitas, ResultadoDeteccion, RevisionCitas};
use crate::formatos::{leer_biblia, Libro, Versiculo};
use crate::referencia::{analizar_referencia, formatear_referencia, Referencia, ReferenciaCita};
use crate::versiones::{describir_version, Version};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Instant, SystemTime};

const VERSION_BUSQUEDA: &str = "RVR1960";
const ULTIMO_LIBRO_AT: u32 = 39; // Malaquías: hasta aquí, Antiguo Testamento.

/// Resumen de un libro disponible en una versión (`GET /api/bible/:id/books`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenLibro {
    pub n: u32,
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "abbr")]
    pub abreviatura: String,
    #[serde(rename = "chapters")]
    pub capitulos: Vec<u32>,
}

/// Capítulo listo para lectura (`GET /api/bible/:id/chapter/:book/:chapter`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapituloLectura {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "name")]
    pub nombre: String,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "verses")]
    pub versiculos: Vec<Versiculo>,
}

/// Pasaje resuelto por posición, listo para proyectar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pasaje {
    #[serde(rename = "versionId")]
    pub id_version: String,
    pub version: String,
    #[serde(rename = "ref")]
    pub referencia: Referencia,
    #[serde(rename = "reference")]
    pub cita: String,
    #[serde(rename = "verses")]
    pub versiculos: Vec<Versiculo>,
}

/// En qué parte de la Biblia se busca texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum Alcance {
    #[serde(rename = "all")]
    #[default]
    Todo,
    #[serde(rename = "ot")]
    Antiguo,
    #[serde(rename = "nt")]
    Nuevo,
}


impl Alcance {
    /// Convierte el parámetro de consulta (`all`, `ot`, `nt`); cualquier otro valor busca en toda la Biblia.
    pub fn desde_texto(s: &str) -> Self {
        match s {
            "ot" => Alcance::Antiguo,
            "nt" => Alcance::Nuevo,
            _ => Alcance::Todo,
        }
    }
}

/// Parámetros de búsqueda de texto en una versión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpcionesBusqueda {
    pub limite: usize,
    pub alcance: Alcance,
}

impl Default for OpcionesBusqueda {
    fn default() -> Self {
        Self {
            limite: 40,
            alcance: Alcance::Todo,
        }
    }
}

/// Tramo adicional cuando una cita rápida cruza de un capítulo a otro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PiezaCita {
    #[serde(rename = "ref")]
    pub referencia: Referencia,
    #[serde(rename = "reference")]
    pub etiqueta: String,
}

/// Un versículo encontrado en una búsqueda de texto, con sus marcas de resaltado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoVersiculo {
    #[serde(rename = "book")]
    pub libro: u32,
    #[serde(rename = "chapter")]
    pub capitulo: u32,
    #[serde(rename = "verse")]
    pub versiculo: u32,
    #[serde(rename = "reference")]
    pub cita: String,
    #[serde(rename = "text")]
    pub texto: String,
    #[serde(rename = "marks")]
    pub marcas: Vec<[usize; 2]>,
}

/// Resultados agrupados por un nivel de coincidencia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NivelResultados {
    pub id: NivelBusqueda,
    #[serde(rename = "label")]
    pub etiqueta: String,
    pub total: usize,
    #[serde(rename = "results")]
    pub resultados: Vec<ResultadoVersiculo>,
}

/// Respuesta de [`Biblioteca::buscar`]: una cita directa o resultados de texto por niveles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ResultadoBusqueda {
    #[serde(rename = "ref")]
    Cita {
        #[serde(rename = "ref")]
        referencia: ReferenciaCita,
        #[serde(rename = "reference")]
        etiqueta: String,
        #[serde(rename = "more", skip_serializing_if = "Vec::is_empty", default)]
        mas: Vec<PiezaCita>,
    },
    #[serde(rename = "text")]
    Texto {
        #[serde(rename = "levels")]
        niveles: Vec<NivelResultados>,
        total: usize,
        version: Version,
        #[serde(rename = "scope")]
        alcance: Alcance,
        ms: f64,
        #[serde(rename = "hint", skip_serializing_if = "Option::is_none", default)]
        pista: Option<String>,
    },
}

struct IndiceBiblia {
    textos: Vec<String>,
    claves: Vec<u32>,
    indice: IndiceTexto,
}

struct BibliaCargada {
    libros: Vec<Libro>,
    por_numero: HashMap<u32, usize>,
    busqueda: OnceLock<IndiceBiblia>,
}

impl BibliaCargada {
    fn indice(&self) -> &IndiceBiblia {
        self.busqueda.get_or_init(|| {
            let mut textos = Vec::new();
            let mut claves = Vec::new();
            for libro in &self.libros {
                for cap in &libro.capitulos {
                    for verso in &cap.versiculos {
                        textos.push(verso.texto.clone());
                        claves.push(libro.n * 1_000_000 + cap.n * 1_000 + verso.n);
                    }
                }
            }
            let indice = IndiceTexto::crear(&textos);
            IndiceBiblia {
                textos,
                claves,
                indice,
            }
        })
    }
}

#[derive(Clone)]
struct MetaVersion {
    version: Version,
    archivo: PathBuf,
    modificado: Option<SystemTime>,
}

struct EstadoBiblioteca {
    carpeta: PathBuf,
    // Se conserva el orden de escaneo (por nombre de archivo), igual que el Map de Node.
    versiones: Vec<MetaVersion>,
    cargadas: HashMap<String, Arc<BibliaCargada>>,
    formas: HashMap<u32, Option<Vec<u32>>>,
    textos: HashMap<(u32, u32), Vec<Vec<String>>>,
}

/// Biblioteca de versiones bíblicas leídas de una carpeta.
pub struct Biblioteca {
    estado: RwLock<EstadoBiblioteca>,
}

fn clave_orden_es(texto: &str) -> String {
    // Orden alfabético español aproximado sin tildes y con la ñ tras la n.
    let mut salida = String::with_capacity(texto.len());
    for ch in texto.chars() {
        if matches!(ch, 'ñ' | 'Ñ') {
            salida.push('n');
            salida.push('\u{007f}');
        } else {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            salida.push_str(&normalizar(s));
        }
    }
    salida
}

fn es_extension_biblia(nombre: &str) -> bool {
    let Some(ext) = Path::new(nombre).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    ext.eq_ignore_ascii_case("xmm") || ext.eq_ignore_ascii_case("xml")
}

impl Biblioteca {
    /// Crea una biblioteca apuntando a `carpeta` (llama a [`Self::escanear`] para listar las versiones).
    pub fn nueva(carpeta: impl Into<PathBuf>) -> Self {
        Self {
            estado: RwLock::new(EstadoBiblioteca {
                carpeta: carpeta.into(),
                versiones: Vec::new(),
                cargadas: HashMap::new(),
                formas: HashMap::new(),
                textos: HashMap::new(),
            }),
        }
    }

    /// Cambia la carpeta de biblias y olvida lo cargado de la anterior; después conviene llamar a [`Self::escanear`].
    pub fn cambiar_carpeta(&self, carpeta: impl Into<PathBuf>) {
        let mut st = self.estado.write().unwrap_or_else(|e| e.into_inner());
        st.carpeta = carpeta.into();
        st.versiones.clear();
        st.cargadas.clear();
        st.formas.clear();
        st.textos.clear();
    }

    /// Lee la carpeta de biblias, actualiza la lista de versiones y devuelve las disponibles ordenadas por nombre.
    pub fn escanear(&self) -> Vec<Version> {
        let carpeta = {
            let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
            st.carpeta.clone()
        };

        // Si la carpeta falta un momento, no falla: devuelve lista vacía.
        let mut archivos: Vec<String> = match fs::read_dir(&carpeta) {
            Ok(entradas) => entradas
                .filter_map(|res| res.ok())
                .filter_map(|e| e.file_name().to_str().map(String::from))
                .filter(|nombre| !nombre.starts_with('.') && es_extension_biblia(nombre))
                .collect(),
            Err(_) => Vec::new(),
        };
        archivos.sort();

        let mut encontradas: Vec<MetaVersion> = Vec::new();
        let mut nombres: HashMap<String, usize> = HashMap::new();
        let mut ids_vistos: HashMap<String, ()> = HashMap::new();

        for nombre_archivo in archivos {
            let ruta = carpeta.join(&nombre_archivo);
            let Ok(mut f) = File::open(&ruta) else {
                continue;
            };
            let mut buf = [0u8; 2048];
            let Ok(leidos) = f.read(&mut buf) else {
                continue;
            };
            let cabecera = String::from_utf8_lossy(&buf[..leidos]);
            let modificado = fs::metadata(&ruta).ok().and_then(|m| m.modified().ok());

            let mut meta = describir_version(&nombre_archivo, &cabecera);
            if ids_vistos.contains_key(&meta.id) {
                continue;
            }
            // Dos archivos de la misma versión: el segundo se distingue con «(2)».
            let cuenta = nombres.entry(meta.nombre.clone()).or_insert(0);
            *cuenta += 1;
            if *cuenta > 1 {
                meta.nombre = format!("{} ({})", meta.nombre, *cuenta);
            }
            ids_vistos.insert(meta.id.clone(), ());
            encontradas.push(MetaVersion {
                version: meta,
                archivo: ruta,
                modificado,
            });
        }

        let mut st = self.estado.write().unwrap_or_else(|e| e.into_inner());
        let anteriores: HashMap<String, Option<SystemTime>> = st
            .versiones
            .iter()
            .map(|m| (m.version.id.clone(), m.modificado))
            .collect();
        let nuevas_mtime: HashMap<&str, Option<SystemTime>> = encontradas
            .iter()
            .map(|m| (m.version.id.as_str(), m.modificado))
            .collect();
        for (id, old_mtime) in anteriores {
            if nuevas_mtime.get(id.as_str()).copied() != Some(old_mtime) {
                st.cargadas.remove(&id);
            }
        }
        st.versiones = encontradas;
        st.formas.clear();
        st.textos.clear();
        drop(st);

        self.listar()
    }

    /// Lista de versiones disponibles ordenadas por nombre.
    pub fn listar(&self) -> Vec<Version> {
        let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
        let mut lista: Vec<Version> = st.versiones.iter().map(|m| m.version.clone()).collect();
        lista.sort_by(|a, b| {
            clave_orden_es(&a.nombre)
                .cmp(&clave_orden_es(&b.nombre))
                .then_with(|| a.nombre.cmp(&b.nombre))
        });
        lista
    }

    /// Metadatos de una versión por su identificador.
    pub fn version(&self, id: &str) -> Option<Version> {
        let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
        st.versiones
            .iter()
            .find(|m| m.version.id == id)
            .map(|m| m.version.clone())
    }

    fn cargar(&self, id: &str) -> Option<Arc<BibliaCargada>> {
        let meta = {
            let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
            if let Some(cargada) = st.cargadas.get(id) {
                return Some(Arc::clone(cargada));
            }
            st.versiones.iter().find(|m| m.version.id == id).cloned()?
        };

        // Un archivo dañado o ilegible no provoca pánico: esa versión queda como si no estuviera.
        let contenido = fs::read_to_string(&meta.archivo).ok()?;
        let biblia = leer_biblia(&contenido).ok()?;
        let por_numero: HashMap<u32, usize> = biblia
            .libros
            .iter()
            .enumerate()
            .map(|(i, b)| (b.n, i))
            .collect();
        let cargada = Arc::new(BibliaCargada {
            libros: biblia.libros,
            por_numero,
            busqueda: OnceLock::new(),
        });

        let mut st = self.estado.write().unwrap_or_else(|e| e.into_inner());
        if st
            .versiones
            .iter()
            .any(|m| m.version.id == id && m.modificado == meta.modificado)
        {
            st.cargadas.insert(id.to_string(), Arc::clone(&cargada));
        }
        Some(cargada)
    }

    /// Lista de libros de una versión con sus números de capítulo.
    pub fn libros(&self, id: &str) -> Option<Vec<ResumenLibro>> {
        let biblia = self.cargar(id)?;
        Some(
            biblia
                .libros
                .iter()
                .map(|b| ResumenLibro {
                    n: b.n,
                    nombre: b.nombre.clone(),
                    abreviatura: b.abreviatura.clone(),
                    capitulos: b.capitulos.iter().map(|c| c.n).collect(),
                })
                .collect(),
        )
    }

    /// Lectura de un capítulo completo por número de libro (1-66) y capítulo.
    pub fn capitulo(&self, id: &str, libro: u32, capitulo: u32) -> Option<CapituloLectura> {
        let biblia = self.cargar(id)?;
        let &idx = biblia.por_numero.get(&libro)?;
        let b = biblia.libros.get(idx)?;
        let cap = b.capitulos.iter().find(|c| c.n == capitulo)?;
        Some(CapituloLectura {
            libro: b.n,
            nombre: b.nombre.clone(),
            capitulo: cap.n,
            versiculos: cap.versiculos.clone(),
        })
    }

    /// Resuelve una referencia a un pasaje listo para proyectar, ajustando el rango a lo que exista.
    pub fn pasaje(&self, id: &str, referencia: Referencia) -> Option<Pasaje> {
        let meta = self.version(id)?;
        let datos = self.capitulo(id, referencia.libro, referencia.capitulo)?;
        let inicio = if referencia.versiculo_inicio > 0 {
            referencia.versiculo_inicio
        } else {
            datos.versiculos.first()?.n
        };
        let fin = if referencia.versiculo_fin > 0 {
            referencia.versiculo_fin.max(inicio)
        } else {
            inicio
        };
        let versiculos: Vec<Versiculo> = datos
            .versiculos
            .into_iter()
            .filter(|v| v.n >= inicio && v.n <= fin)
            .collect();
        let primer_n = versiculos.first()?.n;
        let ultimo_n = versiculos.last()?.n;
        let ajustada = Referencia {
            libro: datos.libro,
            capitulo: datos.capitulo,
            versiculo_inicio: primer_n,
            versiculo_fin: ultimo_n,
        };
        let etiqueta_version = if meta.sigla.is_empty() {
            meta.nombre
        } else {
            meta.sigla
        };
        Some(Pasaje {
            id_version: id.to_string(),
            version: etiqueta_version,
            referencia: ajustada,
            cita: formatear_referencia(ajustada, Some(&datos.nombre)),
            versiculos,
        })
    }

    /// Versículo siguiente (`delta > 0`) o anterior (`delta <= 0`), cruzando capítulos y libros.
    pub fn paso(&self, id: &str, referencia: Referencia, delta: i32) -> Option<Referencia> {
        let biblia = self.cargar(id)?;
        let mut bi = *biblia.por_numero.get(&referencia.libro)?;
        let libro = biblia.libros.get(bi)?;
        let mut ci = libro
            .capitulos
            .iter()
            .position(|c| c.n == referencia.capitulo)?;
        let versiculos = &libro.capitulos[ci].versiculos;

        let vi = if delta > 0 {
            versiculos.iter().position(|v| v.n > referencia.versiculo_fin)
        } else {
            versiculos
                .iter()
                .rposition(|v| v.n < referencia.versiculo_inicio)
        };

        let vi = match vi {
            Some(v) => v,
            None => {
                if delta > 0 {
                    ci += 1;
                    if ci >= biblia.libros[bi].capitulos.len() {
                        bi += 1;
                        if bi >= biblia.libros.len() {
                            return None;
                        }
                        ci = 0;
                    }
                    0
                } else {
                    if ci == 0 {
                        if bi == 0 {
                            return None;
                        }
                        bi -= 1;
                        ci = biblia.libros[bi].capitulos.len().checked_sub(1)?;
                    } else {
                        ci -= 1;
                    }
                    biblia.libros[bi].capitulos[ci]
                        .versiculos
                        .len()
                        .checked_sub(1)?
                }
            }
        };

        let b = biblia.libros.get(bi)?;
        let c = b.capitulos.get(ci)?;
        let n = c.versiculos.get(vi)?.n;
        Some(Referencia {
            libro: b.n,
            capitulo: c.n,
            versiculo_inicio: n,
            versiculo_fin: n,
        })
    }

    /// Cantidad de versículos por capítulo de `libro`, tomando el mayor entre todas las versiones instaladas.
    pub fn forma(&self, libro: u32) -> Option<Vec<u32>> {
        let ids: Vec<String> = {
            let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
            if let Some(cache) = st.formas.get(&libro) {
                return cache.clone();
            }
            st.versiones.iter().map(|m| m.version.id.clone()).collect()
        };

        let mut mejor: Option<Vec<u32>> = None;
        for id in ids {
            let Some(biblia) = self.cargar(&id) else {
                continue;
            };
            let Some(&idx) = biblia.por_numero.get(&libro) else {
                continue;
            };
            let cuentas: Vec<u32> = biblia.libros[idx]
                .capitulos
                .iter()
                .map(|c| c.versiculos.len() as u32)
                .collect();
            mejor = match mejor {
                None => Some(cuentas),
                Some(mut actual) => {
                    for (i, &c) in cuentas.iter().enumerate() {
                        if i < actual.len() {
                            if c > actual[i] {
                                actual[i] = c;
                            }
                        } else {
                            actual.push(c);
                        }
                    }
                    Some(actual)
                }
            };
        }

        let mut st = self.estado.write().unwrap_or_else(|e| e.into_inner());
        st.formas.insert(libro, mejor.clone());
        mejor
    }

    /// Textos de cada versículo de `(libro, capitulo)` en todas las versiones instaladas (índice `versiculo - 1`).
    pub fn textos_versiculos(&self, libro: u32, capitulo: u32) -> Vec<Vec<String>> {
        let ids: Vec<String> = {
            let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
            if let Some(cache) = st.textos.get(&(libro, capitulo)) {
                return cache.clone();
            }
            st.versiones.iter().map(|m| m.version.id.clone()).collect()
        };

        let mut salida: Vec<Vec<String>> = Vec::new();
        for id in ids {
            if let Some(cap) = self.capitulo(&id, libro, capitulo) {
                for v in cap.versiculos {
                    if v.n == 0 {
                        continue;
                    }
                    let idx = (v.n - 1) as usize;
                    if salida.len() <= idx {
                        salida.resize_with(idx + 1, Vec::new);
                    }
                    salida[idx].push(v.texto);
                }
            }
        }

        let mut st = self.estado.write().unwrap_or_else(|e| e.into_inner());
        st.textos.insert((libro, capitulo), salida.clone());
        salida
    }

    /// Identificador de la versión en la que se busca texto (RVR1960 si está instalada; si no, `respaldo`).
    pub fn version_busqueda(&self, respaldo: Option<&str>) -> Option<String> {
        let st = self.estado.read().unwrap_or_else(|e| e.into_inner());
        if let Some(pref) = st
            .versiones
            .iter()
            .find(|m| m.version.sigla == VERSION_BUSQUEDA)
        {
            return Some(pref.version.id.clone());
        }
        respaldo.and_then(|id| {
            st.versiones
                .iter()
                .find(|m| m.version.id == id)
                .map(|m| m.version.id.clone())
        })
    }

    /// Prepara el índice de palabras de una versión una sola vez. Devuelve `false` si no existe.
    pub fn indexar(&self, id: &str) -> bool {
        let Some(biblia) = self.cargar(id) else {
            return false;
        };
        let _ = biblia.indice();
        true
    }

    /// Busca una cita rápida o texto por niveles en la versión elegida (el texto busca en RVR1960 si está).
    pub fn buscar(
        &self,
        id: &str,
        consulta: &str,
        opciones: OpcionesBusqueda,
    ) -> Option<ResultadoBusqueda> {
        let elegida = self.cargar(id)?;
        let mut pista: Option<String> = None;

        if let Some(cita) = analizar_referencia(consulta) {
            let libro_datos = elegida
                .por_numero
                .get(&cita.libro)
                .and_then(|&idx| elegida.libros.get(idx));
            let cap_fin = cita.capitulo_fin.unwrap_or(cita.capitulo);
            let mut capitulos: Vec<CapituloLectura> = Vec::new();
            if libro_datos.is_some() && cita.capitulo >= 1 && cap_fin >= cita.capitulo {
                for c in cita.capitulo..=cap_fin {
                    match self.capitulo(id, cita.libro, c) {
                        Some(ch) => capitulos.push(ch),
                        None => break,
                    }
                }
            }

            let esperados = if cita.capitulo >= 1 && cap_fin >= cita.capitulo {
                (cap_fin - cita.capitulo + 1) as usize
            } else {
                usize::MAX
            };

            if libro_datos.is_none() || cita.capitulo < 1 || capitulos.len() != esperados {
                if let Some(ld) = libro_datos {
                    let total = ld
                        .capitulos
                        .last()
                        .map(|c| c.n)
                        .filter(|&n| n > 0)
                        .unwrap_or(ld.capitulos.len() as u32);
                    let unidad = if total == 1 { "capítulo" } else { "capítulos" };
                    pista = Some(format!("{} tiene {total} {unidad}.", ld.nombre));
                }
            } else if cita.versiculo_inicio.is_none() {
                let ch = &capitulos[0];
                return Some(ResultadoBusqueda::Cita {
                    referencia: ReferenciaCita {
                        libro: cita.libro,
                        capitulo: cita.capitulo,
                        versiculo_inicio: None,
                        versiculo_fin: None,
                    },
                    etiqueta: format!("{} {}", ch.nombre, ch.capitulo),
                    mas: Vec::new(),
                });
            } else if let Some(v_ini) = cita.versiculo_inicio {
                let v_fin = cita.versiculo_fin.unwrap_or(v_ini);
                let primero_ch = &capitulos[0];
                let ultimo_ch = capitulos.last()?;
                let primer_ult = primero_ch.versiculos.last()?.n;
                let fin_ult = ultimo_ch.versiculos.last()?.n;

                if v_ini < 1 || v_ini > primer_ult {
                    let unidad = if primer_ult == 1 {
                        "versículo"
                    } else {
                        "versículos"
                    };
                    pista = Some(format!(
                        "{} {} tiene {primer_ult} {unidad}.",
                        primero_ch.nombre, primero_ch.capitulo
                    ));
                } else if cita.capitulo_fin.is_some() && v_fin < 1 {
                    let unidad = if fin_ult == 1 {
                        "versículo"
                    } else {
                        "versículos"
                    };
                    pista = Some(format!(
                        "{} {} tiene {fin_ult} {unidad}.",
                        ultimo_ch.nombre, ultimo_ch.capitulo
                    ));
                } else if cita.capitulo_fin.is_none() {
                    let ref_ok = Referencia {
                        libro: cita.libro,
                        capitulo: cita.capitulo,
                        versiculo_inicio: v_ini,
                        versiculo_fin: v_fin.min(primer_ult),
                    };
                    return Some(ResultadoBusqueda::Cita {
                        referencia: ReferenciaCita {
                            libro: ref_ok.libro,
                            capitulo: ref_ok.capitulo,
                            versiculo_inicio: Some(ref_ok.versiculo_inicio),
                            versiculo_fin: Some(ref_ok.versiculo_fin),
                        },
                        etiqueta: formatear_referencia(ref_ok, Some(&primero_ch.nombre)),
                        mas: Vec::new(),
                    });
                } else {
                    let mut piezas: Vec<PiezaCita> = Vec::with_capacity(capitulos.len());
                    let total_caps = capitulos.len();
                    for (i, ch) in capitulos.iter().enumerate() {
                        let vs = if i == 0 {
                            v_ini
                        } else {
                            ch.versiculos.first()?.n
                        };
                        let ch_ult = ch.versiculos.last()?.n;
                        let ve = if i + 1 == total_caps {
                            v_fin.min(ch_ult)
                        } else {
                            ch_ult
                        };
                        let r = Referencia {
                            libro: cita.libro,
                            capitulo: ch.capitulo,
                            versiculo_inicio: vs,
                            versiculo_fin: ve,
                        };
                        let etiqueta = formatear_referencia(r, Some(&ch.nombre));
                        piezas.push(PiezaCita {
                            referencia: r,
                            etiqueta,
                        });
                    }
                    let primera = piezas.remove(0);
                    return Some(ResultadoBusqueda::Cita {
                        referencia: ReferenciaCita {
                            libro: primera.referencia.libro,
                            capitulo: primera.referencia.capitulo,
                            versiculo_inicio: Some(primera.referencia.versiculo_inicio),
                            versiculo_fin: Some(primera.referencia.versiculo_fin),
                        },
                        etiqueta: primera.etiqueta,
                        mas: piezas,
                    });
                }
            }
        }

        let inicio = Instant::now();
        let id_busqueda = self.version_busqueda(Some(id))?;
        let biblia = self.cargar(&id_busqueda)?;
        let meta = self.version(&id_busqueda)?;
        let ind = biblia.indice();
        let preparada = preparar_consulta(consulta);
        let todos = ind.indice.buscar(&preparada);

        let filtrar = |docs: Vec<usize>| -> Vec<usize> {
            match opciones.alcance {
                Alcance::Todo => docs,
                Alcance::Antiguo => docs
                    .into_iter()
                    .filter(|&d| ind.claves[d] < (ULTIMO_LIBRO_AT + 1) * 1_000_000)
                    .collect(),
                Alcance::Nuevo => docs
                    .into_iter()
                    .filter(|&d| ind.claves[d] >= (ULTIMO_LIBRO_AT + 1) * 1_000_000)
                    .collect(),
            }
        };

        let por_nivel = [
            (NivelBusqueda::Exacta, filtrar(todos.exactas)),
            (NivelBusqueda::Palabras, filtrar(todos.palabras)),
            (NivelBusqueda::Parecidas, filtrar(todos.parecidas)),
        ];

        let mut niveles = Vec::new();
        for (nivel, docs) in por_nivel {
            let total = docs.len();
            if total == 0 {
                continue;
            }
            let resultados: Vec<ResultadoVersiculo> = docs
                .into_iter()
                .take(opciones.limite)
                .map(|doc| {
                    let clave = ind.claves[doc];
                    let libro = clave / 1_000_000;
                    let capitulo = (clave / 1_000) % 1_000;
                    let versiculo = clave % 1_000;
                    let nombre_libro = biblia
                        .por_numero
                        .get(&libro)
                        .and_then(|&idx| biblia.libros.get(idx))
                        .map_or("", |b| b.nombre.as_str());
                    let texto = ind.textos[doc].clone();
                    let marcas = encontrar_marcas(&texto, &preparada, nivel);
                    ResultadoVersiculo {
                        libro,
                        capitulo,
                        versiculo,
                        cita: format!("{nombre_libro} {capitulo}:{versiculo}"),
                        texto,
                        marcas,
                    }
                })
                .collect();
            niveles.push(NivelResultados {
                id: nivel,
                etiqueta: nivel.etiqueta().to_string(),
                total,
                resultados,
            });
        }

        // Un libro sin capítulo («1 reyes», «génesis») se abre en su capítulo 1 si el texto no dio nada
        // o si lleva ordinal («Primera Corintios», «Tercera de Juan»).
        if pista.is_none() {
            if let Some(libro) = buscar_libro(consulta) {
                if let Some(primero) = self.capitulo(id, libro, 1) {
                    let lleva_ordinal = primero.nombre.starts_with("1 ")
                        || primero.nombre.starts_with("2 ")
                        || primero.nombre.starts_with("3 ");
                    if niveles.is_empty() || lleva_ordinal {
                        return Some(ResultadoBusqueda::Cita {
                            referencia: ReferenciaCita {
                                libro,
                                capitulo: 1,
                                versiculo_inicio: None,
                                versiculo_fin: None,
                            },
                            etiqueta: format!("{} 1", primero.nombre),
                            mas: Vec::new(),
                        });
                    }
                }
            }
        }

        let total: usize = niveles.iter().map(|n| n.total).sum();
        let ms = (inicio.elapsed().as_secs_f64() * 10_000.0).round() / 10.0;
        Some(ResultadoBusqueda::Texto {
            niveles,
            total,
            version: meta,
            alcance: opciones.alcance,
            ms,
            pista,
        })
    }

    /// Resuelve una sigla mencionada en un documento («RV60», «RVR1960», «NVI»…) al `id` instalado.
    pub fn version_por_sigla(&self, sigla: &str) -> Option<String> {
        let buscada = match sigla {
            "RV60" | "RV1960" | "RVR" => "RVR1960",
            otra => otra,
        };
        self.listar()
            .into_iter()
            .find(|v| {
                let normal: String = v
                    .sigla
                    .to_uppercase()
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                normal == buscada
            })
            .map(|v| v.id)
    }

    /// Detecta las citas bíblicas de un texto libre usando las biblias instaladas en esta biblioteca.
    pub fn detectar_citas(&self, texto: &str) -> ResultadoDeteccion {
        detectar_citas(self, texto)
    }

    /// Genera la lista de revisión de citas (`POST /api/bible/citas`) con las biblias instaladas.
    pub fn revisar_citas(&self, texto: &str) -> RevisionCitas {
        revisar_citas(self, texto)
    }
}

impl FuenteCitas for Biblioteca {
    fn forma(&self, libro: u32) -> Option<Vec<u32>> {
        Biblioteca::forma(self, libro)
    }

    fn textos_versiculos(&self, libro: u32, capitulo: u32) -> Option<Vec<Vec<String>>> {
        Some(Biblioteca::textos_versiculos(self, libro, capitulo))
    }

    fn version_por_sigla(&self, sigla: &str) -> Option<String> {
        Biblioteca::version_por_sigla(self, sigla)
    }
}
