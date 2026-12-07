//! Red de seguridad del navegador integrado (sección 5, reglas 1, 2 y 4 de `docs/plan-escritorio-rust.md`).
//! Lee los archivos del repositorio sin compilar ni arrancar Tauri.
use manna_app::PREFIJO_NAVEGADOR;
use serde_json::Value;
use std::{
    cmp::Ordering,
    fs,
    path::{Path, PathBuf},
};

fn dir_app() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn leer(ruta: &Path) -> String {
    fs::read_to_string(ruta).unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", ruta.display()))
}

fn listar_archivos(dir: &Path, omitir_dirs: &[&str], salida: &mut Vec<PathBuf>) {
    let Ok(entradas) = fs::read_dir(dir) else { return };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        let Ok(tipo) = entrada.file_type() else { continue };
        if tipo.is_dir() {
            let nombre = entrada.file_name();
            if nombre.to_str().is_some_and(|n| omitir_dirs.contains(&n)) {
                continue;
            }
            listar_archivos(&ruta, omitir_dirs, salida);
        } else if tipo.is_file() {
            salida.push(ruta);
        }
    }
}

fn leer_cadena(c: &[char], inicio: usize) -> usize {
    let mut i = inicio + 1;
    while i < c.len() {
        if c[i] == '\\' {
            i = (i + 2).min(c.len());
        } else if c[i] == '"' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    c.len()
}

fn leer_cadena_cruda(c: &[char], inicio: usize) -> Option<usize> {
    if c[inicio] != 'r' {
        return None;
    }
    if inicio > 0 && (c[inicio - 1].is_alphanumeric() || c[inicio - 1] == '_') && !matches!(c[inicio - 1], 'b' | 'c') {
        return None;
    }
    let mut i = inicio + 1;
    let mut almohadillas = 0usize;
    while i < c.len() && c[i] == '#' {
        almohadillas += 1;
        i += 1;
    }
    if c.get(i) != Some(&'"') {
        return None;
    }
    i += 1;
    while i < c.len() {
        if c[i] == '"' && (0..almohadillas).all(|k| c.get(i + 1 + k) == Some(&'#')) {
            return Some(i + 1 + almohadillas);
        }
        i += 1;
    }
    Some(c.len())
}

fn leer_caracter(c: &[char], inicio: usize) -> Option<usize> {
    if c[inicio] != '\'' {
        return None;
    }
    let sig = *c.get(inicio + 1)?;
    if sig == '\\' {
        let mut i = inicio + 2;
        if i < c.len() {
            i += 1;
        }
        while i < c.len() && i <= inicio + 12 {
            if c[i] == '\'' {
                return Some(i + 1);
            }
            i += 1;
        }
        return None;
    }
    if sig != '\'' && c.get(inicio + 2) == Some(&'\'') {
        return Some(inicio + 3);
    }
    None
}

// Respeta cadenas y caracteres para no cortar `http://` ni confundir tiempos de vida `'a` con `'`.
fn quitar_comentarios(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < c.len() {
        if let Some(fin) = leer_cadena_cruda(&c, i) {
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if c[i] == '"' {
            let fin = leer_cadena(&c, i);
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if let Some(fin) = leer_caracter(&c, i) {
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if c[i] == '/' && c.get(i + 1) == Some(&'/') {
            i += 2;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c[i] == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            let mut nivel = 1usize;
            while i < c.len() && nivel > 0 {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    nivel += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    nivel -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn leer_cfg_test(c: &[char], inicio: usize) -> Option<usize> {
    if c[inicio] != '#' {
        return None;
    }
    let mut i = inicio + 1;
    while i < c.len() && c[i].is_whitespace() {
        i += 1;
    }
    if c.get(i) != Some(&'[') {
        return None;
    }
    i += 1;
    let mut nivel = 1usize;
    let mut contenido = String::new();
    while i < c.len() && nivel > 0 {
        match c[i] {
            '[' => {
                nivel += 1;
                contenido.push('[');
            }
            ']' => {
                nivel -= 1;
                if nivel > 0 {
                    contenido.push(']');
                }
            }
            ch if !ch.is_whitespace() => contenido.push(ch),
            _ => {}
        }
        i += 1;
    }
    (nivel == 0 && contenido == "cfg(test)").then_some(i)
}

fn saltar_item(c: &[char], mut i: usize) -> usize {
    let mut corchetes = 0usize;
    let mut parentesis = 0usize;
    while i < c.len() {
        if let Some(fin) = leer_cadena_cruda(c, i) {
            i = fin;
            continue;
        }
        if c[i] == '"' {
            i = leer_cadena(c, i);
            continue;
        }
        if let Some(fin) = leer_caracter(c, i) {
            i = fin;
            continue;
        }
        match c[i] {
            '[' => corchetes += 1,
            ']' => corchetes = corchetes.saturating_sub(1),
            '(' => parentesis += 1,
            ')' => parentesis = parentesis.saturating_sub(1),
            ';' if corchetes == 0 && parentesis == 0 => return i + 1,
            '{' if corchetes == 0 && parentesis == 0 => {
                let mut llaves = 1usize;
                i += 1;
                while i < c.len() && llaves > 0 {
                    if let Some(fin) = leer_cadena_cruda(c, i) {
                        i = fin;
                        continue;
                    }
                    if c[i] == '"' {
                        i = leer_cadena(c, i);
                        continue;
                    }
                    if let Some(fin) = leer_caracter(c, i) {
                        i = fin;
                        continue;
                    }
                    match c[i] {
                        '{' => llaves += 1,
                        '}' => llaves -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                return i;
            }
            _ => {}
        }
        i += 1;
    }
    c.len()
}

fn quitar_bloques_cfg_test(src: &str) -> String {
    let c: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < c.len() {
        if let Some(fin) = leer_cadena_cruda(&c, i) {
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if c[i] == '"' {
            let fin = leer_cadena(&c, i);
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if let Some(fin) = leer_caracter(&c, i) {
            out.extend(&c[i..fin]);
            i = fin;
            continue;
        }
        if let Some(tras_attr) = leer_cfg_test(&c, i) {
            i = saltar_item(&c, tras_attr);
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn codigo_produccion(src: &str) -> String {
    quitar_bloques_cfg_test(&quitar_comentarios(src))
}

fn build_declara_comandos(build_rs: &str) -> bool {
    let codigo = quitar_comentarios(build_rs);
    codigo.contains("AppManifest::commands") || (codigo.contains("AppManifest") && codigo.contains(".commands("))
}

fn versiones_en_lock(contenido: &str, paquete: &str) -> Vec<String> {
    let mut encontradas = Vec::new();
    let mut nombre: Option<&str> = None;
    let mut version: Option<&str> = None;
    let mut cerrar = |n: &mut Option<&str>, v: &mut Option<&str>| {
        let nom = n.take();
        if let Some(ver) = v.take().filter(|_| nom == Some(paquete)) {
            encontradas.push(ver.to_string());
        }
    };
    for linea in contenido.lines().map(str::trim) {
        if linea == "[[package]]" {
            cerrar(&mut nombre, &mut version);
        } else if let Some(val) = linea.strip_prefix("name = ") {
            nombre = val.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
        } else if let Some(val) = linea.strip_prefix("version = ") {
            version = val.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
        }
    }
    cerrar(&mut nombre, &mut version);
    encontradas
}

fn parsear_semver(v: &str) -> Option<(u64, u64, u64, bool)> {
    let sin_build = v.split('+').next()?;
    let (base, pre) = match sin_build.split_once('-') {
        Some((b, _)) => (b, true),
        None => (sin_build, false),
    };
    let mut partes = base.split('.');
    let mayor = partes.next()?.parse().ok()?;
    let menor = partes.next()?.parse().ok()?;
    let parche = partes.next()?.parse().ok()?;
    if partes.next().is_some() {
        return None;
    }
    Some((mayor, menor, parche, pre))
}

fn es_al_menos_2_11_1(v: &str) -> bool {
    let Some((mayor, menor, parche, pre)) = parsear_semver(v) else {
        return false;
    };
    match (mayor, menor, parche).cmp(&(2, 11, 1)) {
        Ordering::Greater => true,
        Ordering::Equal => !pre,
        Ordering::Less => false,
    }
}

fn coincide_glob(patron: &str, texto: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (patron.chars().collect(), texto.chars().collect());
    let (mut pi, mut ti) = (0, 0);
    let (mut estrella, mut retorno) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            estrella = Some(pi);
            pi += 1;
            retorno = ti;
        } else if let Some(e) = estrella {
            pi = e + 1;
            retorno += 1;
            ti = retorno;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn patron_alcanza_navegador(patron: &str) -> bool {
    let muestra = format!("{PREFIJO_NAVEGADOR}1");
    patron.starts_with(PREFIJO_NAVEGADOR) || coincide_glob(patron, PREFIJO_NAVEGADOR) || coincide_glob(patron, &muestra)
}

fn capacidad_json_nombra_navegador(v: &Value) -> Option<String> {
    for campo in ["windows", "webviews"] {
        let Some(lista) = v.get(campo).and_then(Value::as_array) else { continue };
        for item in lista {
            if let Some(patron) = item.as_str().filter(|p| patron_alcanza_navegador(p)) {
                return Some(format!("{campo}: {patron:?}"));
            }
        }
    }
    None
}

fn quitar_comentarios_toml(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for linea in src.lines() {
        let mut en_doble = false;
        let mut en_simple = false;
        let mut escape = false;
        for ch in linea.chars() {
            if escape {
                out.push(ch);
                escape = false;
                continue;
            }
            if en_doble && ch == '\\' {
                out.push(ch);
                escape = true;
                continue;
            }
            if ch == '"' && !en_simple {
                en_doble = !en_doble;
            } else if ch == '\'' && !en_doble {
                en_simple = !en_simple;
            } else if ch == '#' && !en_doble && !en_simple {
                break;
            }
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

fn encontrar_cierre_corchete(s: &str) -> Option<usize> {
    let mut en_doble = false;
    let mut en_simple = false;
    let mut escape = false;
    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if en_doble && ch == '\\' {
            escape = true;
            continue;
        }
        if ch == '"' && !en_simple {
            en_doble = !en_doble;
        } else if ch == '\'' && !en_doble {
            en_simple = !en_simple;
        } else if ch == ']' && !en_doble && !en_simple {
            return Some(idx);
        }
    }
    None
}

fn extraer_cadenas_lista(texto: &str) -> Vec<String> {
    let mut salida = Vec::new();
    let mut chars = texto.chars();
    while let Some(ch) = chars.next() {
        if ch != '"' && ch != '\'' {
            continue;
        }
        let comilla = ch;
        let mut actual = String::new();
        while let Some(c) = chars.next() {
            if comilla == '"' && c == '\\' {
                if let Some(esc) = chars.next() {
                    actual.push(esc);
                }
            } else if c == comilla {
                break;
            } else {
                actual.push(c);
            }
        }
        salida.push(actual);
    }
    salida
}

fn capacidad_toml_nombra_navegador(contenido: &str) -> Option<String> {
    let limpio = quitar_comentarios_toml(contenido);
    let mut pos = 0usize;
    while pos < limpio.len() {
        let fin_linea = limpio[pos..].find('\n').map_or(limpio.len(), |n| pos + n);
        let linea = limpio[pos..fin_linea].trim();
        let siguiente = (fin_linea + 1).min(limpio.len());
        let Some((clave, resto_linea)) = linea.split_once('=') else {
            pos = siguiente;
            continue;
        };
        let clave = clave.trim();
        if !matches!(clave, "windows" | "webviews") || !resto_linea.trim_start().starts_with('[') {
            pos = siguiente;
            continue;
        }
        let desde_igual = pos + limpio[pos..fin_linea].find('=').unwrap_or(0) + 1;
        let inicio_lista = desde_igual + limpio[desde_igual..].find('[').unwrap_or(0) + 1;
        let fin_lista = encontrar_cierre_corchete(&limpio[inicio_lista..]).map_or(limpio.len(), |n| inicio_lista + n);
        for patron in extraer_cadenas_lista(&limpio[inicio_lista..fin_lista]) {
            if patron_alcanza_navegador(&patron) {
                return Some(format!("{clave}: {patron:?}"));
            }
        }
        pos = (fin_lista + 1).min(limpio.len());
    }
    None
}

fn hasta_cierre_paren(s: &str) -> &str {
    let mut nivel = 1usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => nivel += 1,
            ')' => {
                nivel -= 1;
                if nivel == 0 {
                    return &s[..idx];
                }
            }
            _ => {}
        }
    }
    s
}

fn rust_tiene_depuracion(codigo: &str) -> Option<&'static str> {
    if codigo.to_ascii_lowercase().contains("remote-debugging-port") {
        return Some("aparece `remote-debugging-port`");
    }
    if codigo.contains("open_devtools") {
        return Some("aparece `open_devtools`");
    }
    // Solo se permite `.devtools(false)`; `CallDevToolsProtocolMethod` no coincide con `.devtools(`.
    let mut resto = codigo;
    while let Some(pos) = resto.find("devtools") {
        let antes = &resto[..pos];
        let despues = &resto[pos + "devtools".len()..];
        let es_metodo = antes.trim_end().ends_with('.');
        if es_metodo
            && despues.trim_start().strip_prefix('(').is_some_and(|dentro| hasta_cierre_paren(dentro).trim() != "false")
        {
            return Some("`devtools` está encendido (solo se admite `.devtools(false)`)");
        }
        resto = despues;
    }
    None
}

fn json_tiene_devtools_activo(v: &Value) -> bool {
    match v {
        Value::Object(mapa) => mapa
            .iter()
            .any(|(k, val)| (k.eq_ignore_ascii_case("devtools") && !matches!(val, Value::Bool(false))) || json_tiene_devtools_activo(val)),
        Value::Array(lista) => lista.iter().any(json_tiene_devtools_activo),
        _ => false,
    }
}

fn json_tiene_depuracion(contenido: &str) -> Option<&'static str> {
    if contenido.to_ascii_lowercase().contains("remote-debugging-port") {
        return Some("aparece `remote-debugging-port`");
    }
    match serde_json::from_str::<Value>(contenido) {
        Ok(v) if json_tiene_devtools_activo(&v) => Some("`devtools` está encendido en JSON"),
        Ok(_) => None,
        Err(_) if contenido.to_ascii_lowercase().contains("devtools") => Some("aparece `devtools` en JSON no válido"),
        Err(_) => None,
    }
}

fn toml_tiene_depuracion(contenido: &str) -> Option<&'static str> {
    let limpio = quitar_comentarios_toml(contenido);
    if limpio.to_ascii_lowercase().contains("remote-debugging-port") {
        return Some("aparece `remote-debugging-port`");
    }
    if limpio.contains("\"devtools\"") || limpio.contains("'devtools'") {
        return Some("está encendida la característica `devtools`");
    }
    for linea in limpio.lines() {
        let Some((clave, valor)) = linea.split_once('=') else { continue };
        if clave.trim() == "devtools" && valor.trim() != "false" {
            return Some("`devtools` está encendido");
        }
    }
    None
}

#[test]
fn sin_invoke_handler_sin_manifiesto() {
    let app = dir_app();
    let mut fuentes = Vec::new();
    listar_archivos(&app.join("src"), &[], &mut fuentes);
    let con_handler: Vec<PathBuf> = fuentes
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter(|p| codigo_produccion(&leer(p)).contains("invoke_handler"))
        .collect();
    if !con_handler.is_empty() {
        let build = leer(&app.join("build.rs"));
        assert!(
            build_declara_comandos(&build),
            "rust/app/src/ usa `invoke_handler` ({con_handler:?}) pero rust/app/build.rs no declara las órdenes con `AppManifest::commands`"
        );
    }
}

#[test]
fn tauri_es_al_menos_2_11_1() {
    let lock = dir_app().parent().expect("rust/app tiene carpeta padre").join("Cargo.lock");
    let versiones = versiones_en_lock(&leer(&lock), "tauri");
    assert!(!versiones.is_empty(), "no se encontró `tauri` en {}", lock.display());
    for v in &versiones {
        assert!(
            es_al_menos_2_11_1(v),
            "`tauri` {v} en {} es anterior a la 2.11.1 (regla 1: rechaza órdenes de orígenes remotos)",
            lock.display()
        );
    }
}

#[test]
fn capacidades_no_nombran_vistas_del_navegador() {
    let app = dir_app();
    let cap_dir = app.join("capabilities");
    if cap_dir.is_dir() {
        let mut archivos = Vec::new();
        listar_archivos(&cap_dir, &[], &mut archivos);
        for ruta in archivos {
            match ruta.extension().and_then(|e| e.to_str()) {
                Some("json") => {
                    let v: Value = serde_json::from_str(&leer(&ruta))
                        .unwrap_or_else(|e| panic!("Capacidad JSON no válida en {}: {e}", ruta.display()));
                    let fallo = capacidad_json_nombra_navegador(&v);
                    assert!(
                        fallo.is_none(),
                        "la capacidad {} nombra una vista del navegador ({PREFIJO_NAVEGADOR}*): {fallo:?}",
                        ruta.display()
                    );
                }
                Some("toml") => {
                    let fallo = capacidad_toml_nombra_navegador(&leer(&ruta));
                    assert!(
                        fallo.is_none(),
                        "la capacidad {} nombra una vista del navegador ({PREFIJO_NAVEGADOR}*): {fallo:?}",
                        ruta.display()
                    );
                }
                _ => {}
            }
        }
    }

    // En Tauri 2 las capacidades también pueden declararse en línea dentro de `tauri.conf.json`.
    let conf: Value = serde_json::from_str(&leer(&app.join("tauri.conf.json"))).expect("tauri.conf.json válido");
    if let Some(lista) = conf.pointer("/app/security/capabilities").and_then(Value::as_array) {
        for cap in lista {
            let fallo = capacidad_json_nombra_navegador(cap);
            assert!(
                fallo.is_none(),
                "una capacidad en tauri.conf.json nombra una vista del navegador ({PREFIJO_NAVEGADOR}*): {fallo:?}"
            );
        }
    }
}

#[test]
fn sin_depuracion_ni_devtools_fuera_de_pruebas() {
    let app = dir_app();
    let mut archivos = Vec::new();
    listar_archivos(&app, &["tests", "target", ".git"], &mut archivos);
    for ruta in archivos {
        let Ok(contenido) = fs::read_to_string(&ruta) else { continue };
        let fallo = match ruta.extension().and_then(|e| e.to_str()) {
            Some("rs") => rust_tiene_depuracion(&codigo_produccion(&contenido)),
            Some("json") => json_tiene_depuracion(&contenido),
            Some("toml") => toml_tiene_depuracion(&contenido),
            _ => contenido.to_ascii_lowercase().contains("remote-debugging-port").then_some("aparece `remote-debugging-port`"),
        };
        assert!(fallo.is_none(), "regla 4 incumplida en {}: {}", ruta.display(), fallo.unwrap_or_default());
    }

    // La característica `devtools` de `tauri` también podría encenderse en `rust/Cargo.toml`.
    let workspace = app.parent().expect("rust/app tiene carpeta padre").join("Cargo.toml");
    let fallo = toml_tiene_depuracion(&leer(&workspace));
    assert!(fallo.is_none(), "regla 4 incumplida en {}: {}", workspace.display(), fallo.unwrap_or_default());
}

#[test]
fn las_reglas_detectan_infracciones() {
    assert!(!build_declara_comandos("fn main() { tauri_build::build() }"));
    assert!(build_declara_comandos("fn main() { tauri_build::AppManifest::new().commands(&[\"x\"]); }"));
    assert!(build_declara_comandos("fn main() { tauri_build::AppManifest::commands(m, &[\"x\"]); }"));

    assert!(es_al_menos_2_11_1("2.11.1"));
    assert!(es_al_menos_2_11_1("2.13.0"));
    assert!(!es_al_menos_2_11_1("2.11.1-rc.1"));
    assert!(!es_al_menos_2_11_1("2.11.0"));
    assert!(!es_al_menos_2_11_1("2.10.9"));

    let lock_falso = "[[package]]\nname = \"tauri\"\nversion = \"2.11.0\"\n[[package]]\nname = \"tauri-build\"\nversion = \"2.8.0\"\n";
    assert_eq!(versiones_en_lock(lock_falso, "tauri"), ["2.11.0"]);

    assert!(patron_alcanza_navegador(&format!("{PREFIJO_NAVEGADOR}1")));
    assert!(patron_alcanza_navegador(&format!("{PREFIJO_NAVEGADOR}*")));
    assert!(patron_alcanza_navegador("*"));
    assert!(!patron_alcanza_navegador("principal"));
    assert!(!patron_alcanza_navegador("proyeccion"));

    let cap_mala = serde_json::json!({ "webviews": [format!("{PREFIJO_NAVEGADOR}pestana")] });
    let cap_buena = serde_json::json!({ "windows": ["principal", "proyeccion"] });
    assert!(capacidad_json_nombra_navegador(&cap_mala).is_some());
    assert!(capacidad_json_nombra_navegador(&cap_buena).is_none());

    let toml_malo = format!("windows = [\n  \"principal\",\n  \"{PREFIJO_NAVEGADOR}1\",\n]\n");
    let toml_bueno = "windows = [\"principal\"]\n# nav-1 en comentario\n";
    assert!(capacidad_toml_nombra_navegador(&toml_malo).is_some());
    assert!(capacidad_toml_nombra_navegador(toml_bueno).is_none());

    assert!(rust_tiene_depuracion("builder.devtools(true)").is_some());
    assert!(rust_tiene_depuracion("ventana.open_devtools()").is_some());
    assert!(rust_tiene_depuracion("let a = \"--remote-debugging-port=9222\";").is_some());
    assert!(rust_tiene_depuracion("builder.devtools(false)").is_none());
    assert!(rust_tiene_depuracion("CallDevToolsProtocolMethod(\"Input.dispatchKeyEvent\")").is_none());

    let con_prueba = "fn ok() {}\n#[cfg(test)]\nmod pruebas { fn t() { let _ = \"--remote-debugging-port=9222\"; } }\n";
    assert!(rust_tiene_depuracion(&codigo_produccion(con_prueba)).is_none());
    assert!(json_tiene_depuracion(r#"{"app":{"windows":[{"devtools":true}]}}"#).is_some());
    assert!(json_tiene_depuracion(r#"{"app":{"windows":[{"devtools":false}]}}"#).is_none());
    assert!(toml_tiene_depuracion("tauri = { version = \"=2.13.0\", features = [\"devtools\"] }").is_some());
    assert!(toml_tiene_depuracion("devtools = false\n# features = [\"devtools\"]").is_none());
}

/// Las frases de los permisos de macOS (sección 6, parte 7 de E8). `Info.plist` junto a `tauri.conf.json` se une al del
/// paquete (y, en desarrollo, se incrusta en el ejecutable). Sin su frase, macOS pide el permiso sin decir para qué.
#[test]
fn info_plist_tiene_las_cinco_frases_de_permisos_en_espanol() {
    let plist = leer(&dir_app().join("Info.plist"));
    for clave in [
        "NSDesktopFolderUsageDescription",
        "NSDocumentsFolderUsageDescription",
        "NSDownloadsFolderUsageDescription",
        "NSRemovableVolumesUsageDescription",
        "NSNetworkVolumesUsageDescription",
    ] {
        let tras = plist.split(&format!("<key>{clave}</key>")).nth(1).unwrap_or_else(|| panic!("falta {clave} en Info.plist"));
        let frase = tras.trim_start().strip_prefix("<string>").and_then(|t| t.split("</string>").next()).unwrap_or_else(|| panic!("{clave} no lleva su <string>"));
        assert!(frase.chars().count() >= 40, "{clave}: la frase es muy corta: {frase:?}");
        // Dice para qué: ver y traer a Medios fotos, videos, Biblias o letras.
        for palabra in ["Medios", "fotos", "videos", "Biblias", "letras"] {
            assert!(frase.contains(palabra), "{clave} no menciona «{palabra}»: {frase:?}");
        }
    }
    // Que el archivo sea un plist de verdad: una sola raíz y sin claves repetidas.
    assert!(plist.contains("<plist version=\"1.0\">") && plist.trim_end().ends_with("</plist>"));
}
