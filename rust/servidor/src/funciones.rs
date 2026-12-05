//! Las funciones (roles) que puede elegir un dispositivo y sus permisos (`server/roles.js` de Manna web). Solo las del
//! equipo de la iglesia: las de la nube (`preparacion`, `administrar`, `superadmin`) vuelven con la nube.
#[derive(Debug)]
pub struct Funcion {
    pub id: &'static str,
    pub nombre: &'static str,
    pub descripcion: &'static str,
    pub ruta: &'static str,
    pub requiere_pin: bool,
    /// `*` es todo. Un módulo nuevo añade aquí sus permisos a la función que corresponda.
    pub permisos: &'static [&'static str],
}

pub const FUNCIONES: [Funcion; 5] = [
    Funcion {
        id: "control",
        nombre: "Control total",
        descripcion: "Biblia, himnario, medios, textos, páginas, el orden del culto y los ajustes.",
        ruta: "/control",
        requiere_pin: true,
        permisos: &["*"],
    },
    Funcion {
        id: "alabanza",
        nombre: "Alabanza",
        descripcion: "Himnario, medios, orden y Biblia, con el volumen siempre a la vista.",
        ruta: "/alabanza",
        requiere_pin: true,
        permisos: &["projection.control", "order.edit", "media.edit", "slides.edit", "jobs.manage", "hymns.favorite", "hymns.read"],
    },
    // Se llamó Presentador hasta la 1.61 (decisión 69): conserva su identificador, así los usuarios no cambian.
    Funcion {
        id: "presentador",
        nombre: "Orador completo",
        descripcion: "Pasa su presentación, sus versículos y sus textos, señala con el dedo y acerca lo que haga falta.",
        ruta: "/orador",
        requiere_pin: true,
        permisos: &["projection.control", "slides.edit", "hymns.read"],
    },
    Funcion {
        id: "orador-sencillo",
        nombre: "Orador sencillo",
        descripcion: "Siguiente y Anterior bien grandes, por cuál va y un versículo cuando haga falta.",
        ruta: "/orador-sencillo",
        requiere_pin: true,
        permisos: &["projection.control", "slides.edit", "hymns.read"],
    },
    Funcion {
        id: "proyeccion",
        nombre: "Pantalla de proyección",
        descripcion: "Para un televisor o una pantalla más: solo muestra.",
        ruta: "/proyeccion",
        requiere_pin: false,
        permisos: &[],
    },
];

/// Lo de Ajustes es solo del administrador de la iglesia, aunque la función lo permita (`ADMIN_ONLY`).
const SOLO_ADMIN: [&str; 4] = ["system.admin", "system.display", "projection.style", "users.manage"];

pub fn buscar(id: &str) -> Option<&'static Funcion> {
    FUNCIONES.iter().find(|f| f.id == id)
}

/// Si una función, con o sin administrador, puede hacer algo.
pub fn puede(funcion: &str, admin: bool, permiso: &str) -> bool {
    buscar(funcion).is_some_and(|f| f.permisos.iter().any(|p| *p == "*" || *p == permiso)) && (admin || !SOLO_ADMIN.contains(&permiso))
}
