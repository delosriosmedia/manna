//! Los datos de Manna rust (fase E3, parte 6; sección 11 del plan): encuentra la carpeta de datos de Manna web y
//! lee y escribe sus mismos archivos JSON, con la misma forma. Lo construye el encargo D; la firma de lo público no
//! cambia sin avisar al encargo A, que lo usa.
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Dónde están los datos y el contenido.
#[derive(Debug, Clone)]
pub struct Carpetas {
    pub datos: PathBuf,
    pub contenido: PathBuf,
}

impl Carpetas {
    /// `MANNA_DATA` si está; si no, la instalación de Manna web como la busca su instalador (`instalacion/ordenar.mjs`).
    // shortcut: solo MANNA_DATA o ./data; el encargo D busca la instalación y lee carpetas.json.
    pub fn encontrar() -> io::Result<Carpetas> {
        let datos = std::env::var_os("MANNA_DATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data"));
        fs::create_dir_all(&datos)?;
        Ok(Carpetas { contenido: datos.join("..").join("Contenido"), datos })
    }
}

/// Un archivo `<datos>/<nombre>.json`, como `app.storage(nombre, porDefecto)` de Manna web. Se trabaja sobre el
/// `Value` entero: así lo que Manna rust no conoce se conserva al volver a escribir.
pub struct Archivo {
    ruta: PathBuf,
    valor: Mutex<Value>,
}

impl Archivo {
    pub fn abrir(datos: &Path, nombre: &str, por_defecto: Value) -> Archivo {
        let ruta = datos.join(format!("{nombre}.json"));
        let valor = fs::read(&ruta).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(por_defecto);
        Archivo { ruta, valor: Mutex::new(valor) }
    }

    pub fn leer(&self) -> Value {
        self.valor.lock().unwrap().clone()
    }

    /// Lo deja guardado. // shortcut: escribe en el momento; el encargo D agrupa, escribe seguro y respalda antes.
    pub fn guardar(&self, valor: Value) -> io::Result<()> {
        let texto = serde_json::to_vec_pretty(&valor)?;
        *self.valor.lock().unwrap() = valor;
        fs::write(&self.ruta, texto)
    }

    /// Escribe lo pendiente; se llama al apagar.
    pub fn vaciar(&self) -> io::Result<()> {
        Ok(())
    }
}
