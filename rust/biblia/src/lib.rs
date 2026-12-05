//! La Biblia de Manna rust (fase E3, parte 5): lectura de biblias (`.xmm` y `.xml`),
//! canon y nombres de libros, cita rápida, búsqueda genérica por niveles y detector de citas.

// Estas ramas y bucles siguen la forma del JavaScript de Manna web, para poder compararlos línea a línea.
#![allow(clippy::if_same_then_else, clippy::needless_range_loop, clippy::type_complexity)]

pub mod biblioteca;
pub mod busqueda;
pub mod canon;
pub mod citas;
pub mod formatos;
pub mod referencia;
pub mod versiones;

pub use biblioteca::{
    Alcance, Biblioteca, CapituloLectura, NivelResultados, OpcionesBusqueda, Pasaje, PiezaCita,
    ResultadoBusqueda, ResultadoVersiculo, ResumenLibro,
};
pub use busqueda::{
    encontrar_marcas, plegar, preparar_consulta, raiz, Coincidencias, Consulta, IndiceTexto,
    NivelBusqueda,
};
pub use canon::{
    buscar_libro, es_de_un_capitulo, libro_canon, normalizar, ordinal_de, LibroCanon, CANON,
    FORMAS_LIBROS, LIBROS_UN_CAPITULO,
};
pub use citas::{
    detectar_citas, etiqueta_cita, referencias_orden, revisar_citas, CitaDetectada, Confianza,
    Contexto, Descartada, DescartadaRevision, ElementoRevision, FuenteCitas, OpcionRevision,
    RefCita, ResultadoDeteccion, RevisionCitas, Sugerencia,
};
pub use formatos::{leer_biblia, limpiar_versiculo, Biblia, Capitulo, ErrorBiblia, Libro, Versiculo};
pub use referencia::{
    analizar_referencia, formatear_referencia, CitaAnalizada, Referencia, ReferenciaCita,
};
pub use versiones::{describir_version, Version};
