//! Revisión del cortafuegos y perfil de red en Windows (`docs/plan-escritorio-rust.md`, sección 8, punto 10).
use crate::App;
use serde_json::{json as valor, Value};
use tokio::task::JoinHandle;

#[cfg(windows)]
use std::{
    ffi::OsString,
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
#[cfg(windows)]
use tokio::sync::Notify;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const TIMEOUT: Duration = Duration::from_secs(15);
#[cfg(windows)]
const ESPERA_SONDEO: Duration = Duration::from_millis(50);
#[cfg(windows)]
const TOPE_SALIDA: u64 = 1024 * 1024;

// Guion fijo: la ruta del programa llega solo por MANNA_PROGRAMA y los enumerados salen como texto en UTF-8.
#[cfg(windows)]
// Las reglas se leen con el objeto COM del cortafuegos: Get-NetFirewallApplicationFilter no devuelve nada sin
// administrador, y Manna corre como usuario normal (visto en el PC de Leidy, 2026-12-05).
const GUION: &str = "\
$ErrorActionPreference = 'Stop'; \
$ProgressPreference = 'SilentlyContinue'; \
[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
$p = @(Get-NetFirewallProfile | ForEach-Object { @{ Name = [string]$_.Name; Enabled = [string]$_.Enabled } }); \
$fw = New-Object -ComObject HNetCfg.FwPolicy2; \
$r = if ($env:MANNA_PROGRAMA) { @($fw.Rules | Where-Object { $_.ApplicationName -and ($_.ApplicationName -ieq $env:MANNA_PROGRAMA) } | ForEach-Object { $pf = [int]$_.Profiles; @{ Enabled = [string]$_.Enabled; Direction = $(if ($_.Direction -eq 1) { 'Inbound' } else { 'Outbound' }); Action = $(if ($_.Action -eq 1) { 'Allow' } else { 'Block' }); Profile = $(if ($pf -eq 2147483647) { 'Any' } else { (@(@('Domain', 1), @('Private', 2), @('Public', 4)) | Where-Object { $pf -band $_[1] } | ForEach-Object { $_[0] }) -join ', ' }) } }) } else { @() }; \
$n = @(Get-NetConnectionProfile -ErrorAction SilentlyContinue | ForEach-Object { @{ Name = [string]$_.Name; InterfaceAlias = [string]$_.InterfaceAlias; NetworkCategory = [string]$_.NetworkCategory } }); \
@{ profiles = $p; rules = $r; networks = $n } | ConvertTo-Json -Depth 4 -Compress";

/// Avisa al vigilante del cortafuegos cuando cambian las redes reales.
#[cfg(windows)]
pub struct Vigia(Arc<Notify>);

#[cfg(not(windows))]
pub struct Vigia;

impl Vigia {
    pub fn revisar(&self) {
        #[cfg(windows)]
        self.0.notify_one();
    }
}

/// Deja `system.firewall` en `null` fuera de Windows; en Windows lo revisa al arrancar y en cada aviso.
pub fn iniciar(app: &App) -> (Vigia, Option<JoinHandle<()>>) {
    publicar(app, Value::Null);
    #[cfg(windows)]
    {
        let aviso = Arc::new(Notify::new());
        let aviso_tarea = aviso.clone();
        let app = app.clone();
        let tarea = tokio::spawn(async move {
            loop {
                revisar_y_publicar(&app).await;
                aviso_tarea.notified().await;
            }
        });
        (Vigia(aviso), Some(tarea))
    }
    #[cfg(not(windows))]
    {
        (Vigia, None)
    }
}

fn publicar(app: &App, nuevo: Value) {
    let actual = app.estado.leer("system");
    if actual.get("firewall") != Some(&nuevo) {
        app.estado.poner("system", valor!({ "firewall": nuevo }));
    }
}

#[cfg(windows)]
async fn revisar_y_publicar(app: &App) {
    let resultado = tokio::task::spawn_blocking(consultar).await;
    let estado = match resultado {
        Ok(Ok(estado)) => estado,
        Ok(Err(motivo)) => {
            eprintln!("No se pudo revisar el cortafuegos de Windows: {motivo}");
            valor!({ "checked": false })
        }
        Err(e) => {
            eprintln!("No se pudo revisar el cortafuegos de Windows: {e}");
            valor!({ "checked": false })
        }
    };
    publicar(app, estado);
}

#[cfg(windows)]
fn consultar() -> Result<Value, String> {
    let salida = ejecutar_guion()?;
    analizar_json(&salida)
}

#[cfg(windows)]
fn ruta_programa() -> Result<OsString, String> {
    let ruta = std::env::current_exe().map_err(|e| format!("no se obtuvo la ruta del programa: {e}"))?;
    if let Some(limpia) = ruta
        .to_str()
        .and_then(|t| t.strip_prefix(r"\\?\"))
        .filter(|t| !t.starts_with("UNC\\"))
    {
        return Ok(limpia.into());
    }
    Ok(ruta.into_os_string())
}

#[cfg(windows)]
fn ejecutar_guion() -> Result<String, String> {
    ejecutar_guion_con(TIMEOUT)
}

#[cfg(windows)]
fn ejecutar_guion_con(tope: Duration) -> Result<String, String> {
    let programa = ruta_programa()?;
    let mut orden = Command::new("powershell");
    orden
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            GUION,
        ])
        .env("MANNA_PROGRAMA", programa)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut hijo = orden.spawn().map_err(|e| format!("no se pudo iniciar PowerShell: {e}"))?;
    let stdout = hijo.stdout.take();
    let stderr = hijo.stderr.take();
    // Se leen salida y error en hilos aparte para no llenar la tubería antes de que termine.
    let leer_salida = std::thread::spawn(move || leer_tuberia(stdout));
    let leer_error = std::thread::spawn(move || leer_tuberia(stderr));

    let limite = Instant::now() + tope;
    let estado = loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => break estado,
            Ok(None) => {
                if Instant::now() >= limite {
                    let _ = hijo.kill();
                    let _ = hijo.wait();
                    return Err(format!("PowerShell tardó más de {} s", tope.as_secs()));
                }
                std::thread::sleep(ESPERA_SONDEO);
            }
            Err(e) => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return Err(format!("falló al esperar a PowerShell: {e}"));
            }
        }
    };

    let salida = leer_salida.join().unwrap_or_default();
    let error = leer_error.join().unwrap_or_default();
    if !estado.success() {
        let detalle = String::from_utf8_lossy(&error);
        let detalle = detalle.trim();
        return Err(if detalle.is_empty() {
            format!("PowerShell terminó con estado {estado}")
        } else {
            detalle.chars().take(300).collect()
        });
    }
    String::from_utf8(salida).map_err(|e| format!("la salida de PowerShell no es UTF-8: {e}"))
}

#[cfg(windows)]
fn leer_tuberia<R: Read>(tuberia: Option<R>) -> Vec<u8> {
    let Some(tuberia) = tuberia else { return Vec::new() };
    let mut buf = Vec::new();
    let _ = tuberia.take(TOPE_SALIDA).read_to_end(&mut buf);
    buf
}

/// Lee el JSON que escribe PowerShell y resume si el cortafuegos tiene regla y si hay redes Públicas.
pub fn analizar_json(texto: &str) -> Result<Value, String> {
    let limpio = texto.trim_start_matches('\u{feff}').trim();
    let datos: Value = serde_json::from_str(limpio).map_err(|e| format!("JSON del cortafuegos inválido: {e}"))?;
    if !datos.is_object() {
        return Err("la salida del cortafuegos no es un objeto JSON".into());
    }
    Ok(analizar(&datos))
}

/// Calcula `{ "rule", "public", "enabled" }` a partir del objeto ya leído.
pub fn analizar(datos: &Value) -> Value {
    let encendido = como_lista(&datos["profiles"]).iter().any(|p| es_encendido(&p["Enabled"]));
    let regla = como_lista(&datos["rules"]).iter().any(regla_permite_privada);
    let mut publicas: Vec<String> = Vec::new();
    for red in como_lista(&datos["networks"]) {
        if !es_publica(&red["NetworkCategory"]) {
            continue;
        }
        // El nombre de la red es el que la persona ve en Configuración; sin él, el de la tarjeta.
        let nombre = [&red["Name"], &red["InterfaceAlias"]].into_iter().find_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()));
        let Some(nombre) = nombre else {
            continue;
        };
        if !publicas.iter().any(|p| p.as_str() == nombre) {
            publicas.push(nombre.to_string());
        }
    }
    valor!({
        "rule": regla,
        "public": publicas,
        "enabled": encendido,
    })
}

fn como_lista(valor: &Value) -> &[Value] {
    match valor {
        Value::Array(lista) => lista.as_slice(),
        // PowerShell 5.1 escribe una lista vacía dentro de un objeto como `{}` (visto en el PC de Leidy, 2026-12-05).
        Value::Object(o) if o.is_empty() => &[],
        Value::Object(_) => std::slice::from_ref(valor),
        _ => &[],
    }
}

fn es_encendido(valor: &Value) -> bool {
    match valor {
        Value::Bool(b) => *b,
        // En PowerShell 5.1, Enabled sale como 1 cuando está encendido (0 o 2 cuando no).
        Value::Number(n) => n.as_u64() == Some(1),
        Value::String(s) => {
            let limpio = s.trim();
            limpio.eq_ignore_ascii_case("true") || limpio == "1"
        }
        _ => false,
    }
}

fn es_entrada(valor: &Value) -> bool {
    match valor {
        Value::Number(n) => n.as_u64() == Some(1),
        Value::String(s) => {
            let limpio = s.trim();
            limpio.eq_ignore_ascii_case("inbound") || limpio == "1"
        }
        _ => false,
    }
}

fn permite(valor: &Value) -> bool {
    match valor {
        Value::Number(n) => n.as_u64() == Some(2),
        Value::String(s) => {
            let limpio = s.trim();
            limpio.eq_ignore_ascii_case("allow") || limpio == "2"
        }
        _ => false,
    }
}

fn vale_para_privada(valor: &Value) -> bool {
    match valor {
        // Banderas de NetSecurity: 0 es todos (Any) y el bit 2 es Privado.
        Value::Number(n) => n.as_u64().is_some_and(|bits| bits == 0 || (bits & 2) != 0),
        Value::String(s) => {
            let limpio = s.trim();
            if let Ok(bits) = limpio.parse::<u64>() {
                return bits == 0 || (bits & 2) != 0;
            }
            limpio
                .split(',')
                .map(str::trim)
                .any(|p| p.eq_ignore_ascii_case("private") || p.eq_ignore_ascii_case("any"))
        }
        _ => false,
    }
}

fn regla_permite_privada(regla: &Value) -> bool {
    es_encendido(&regla["Enabled"])
        && es_entrada(&regla["Direction"])
        && permite(&regla["Action"])
        && vale_para_privada(&regla["Profile"])
}

fn es_publica(valor: &Value) -> bool {
    match valor {
        Value::Number(n) => n.as_u64() == Some(0),
        Value::String(s) => {
            let limpio = s.trim();
            limpio.eq_ignore_ascii_case("public") || limpio == "0"
        }
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_salida_real_de_un_windows_11_con_y_sin_regla() {
        // Tal cual la dio el guion en el PC de Leidy (Windows 11, PowerShell 5.1), con la ruta en otra forma de mayúsculas.
        let con = r#"{"profiles":[{"Name":"Domain","Enabled":"True"},{"Name":"Private","Enabled":"True"},{"Name":"Public","Enabled":"True"}],"networks":[{"InterfaceAlias":"Tailscale","NetworkCategory":"Private"},{"InterfaceAlias":"Wi-Fi","NetworkCategory":"Private"}],"rules":[{"Profile":"Private, Public","Direction":"Inbound","Action":"Allow","Enabled":"True"},{"Profile":"Private, Public","Direction":"Inbound","Action":"Allow","Enabled":"True"}]}"#;
        let sin = con.replace(r#""rules":[{"Profile":"Private, Public","Direction":"Inbound","Action":"Allow","Enabled":"True"},{"Profile":"Private, Public","Direction":"Inbound","Action":"Allow","Enabled":"True"}]"#, r#""rules":{}"#);
        assert_eq!(analizar_json(con).unwrap(), serde_json::json!({ "rule": true, "public": [], "enabled": true }));
        assert_eq!(analizar_json(&sin).unwrap(), serde_json::json!({ "rule": false, "public": [], "enabled": true }));
        // Con el objeto COM, sin administrador y una sola regla: PowerShell la escribe como objeto suelto.
        let com = r#"{"profiles":[{"Name":"Domain","Enabled":"True"},{"Name":"Private","Enabled":"True"},{"Name":"Public","Enabled":"True"}],"networks":[{"InterfaceAlias":"Tailscale","NetworkCategory":"Private"},{"InterfaceAlias":"Wi-Fi","NetworkCategory":"Private"}],"rules":{"Profile":"Private","Direction":"Inbound","Action":"Allow","Enabled":"True"}}"#;
        assert_eq!(analizar_json(com).unwrap(), serde_json::json!({ "rule": true, "public": [], "enabled": true }));
        // La wifi pasada a Pública en el PC de Leidy (2026-12-06): se nombra la red que se ve en Configuración.
        let publica = r#"{"profiles":[{"Name":"Private","Enabled":"True"}],"networks":[{"Name":"Tailscale","InterfaceAlias":"Tailscale","NetworkCategory":"Private"},{"Name":"DLR_-5GHz 2","InterfaceAlias":"Wi-Fi","NetworkCategory":"Public"}],"rules":{}}"#;
        assert_eq!(analizar_json(publica).unwrap()["public"], serde_json::json!(["DLR_-5GHz 2"]));
    }

    #[test]
    fn lee_enumerados_en_texto_con_varios_elementos() {
        let json = r#"{
            "profiles": [
                { "Name": "Domain", "Enabled": "False" },
                { "Name": "Private", "Enabled": "True" },
                { "Name": "Public", "Enabled": "True" }
            ],
            "rules": [
                { "Enabled": "True", "Direction": "Outbound", "Action": "Allow", "Profile": "Private" },
                { "Enabled": "True", "Direction": "Inbound", "Action": "Block", "Profile": "Private" },
                { "Enabled": "False", "Direction": "Inbound", "Action": "Allow", "Profile": "Any" },
                { "Enabled": "True", "Direction": "Inbound", "Action": "Allow", "Profile": "Public" },
                { "Enabled": "True", "Direction": "Inbound", "Action": "Allow", "Profile": "Domain, Private" }
            ],
            "networks": [
                { "InterfaceAlias": "Ethernet", "NetworkCategory": "Private" },
                { "InterfaceAlias": "Oficina", "NetworkCategory": "DomainAuthenticated" }
            ]
        }"#;
        assert_eq!(
            analizar_json(json).unwrap(),
            valor!({ "rule": true, "public": [], "enabled": true })
        );
    }

    #[test]
    fn lee_enumerados_como_numeros_de_powershell_51() {
        let con_banderas = r#"{
            "profiles": [
                { "Name": "Domain", "Enabled": 0 },
                { "Name": "Private", "Enabled": 1 },
                { "Name": "Public", "Enabled": 0 }
            ],
            "rules": [
                { "Enabled": 2, "Direction": 1, "Action": 2, "Profile": 2 },
                { "Enabled": 1, "Direction": 1, "Action": 2, "Profile": 5 },
                { "Enabled": 1, "Direction": 1, "Action": 2, "Profile": 6 }
            ],
            "networks": [
                { "InterfaceAlias": "Wi-Fi", "NetworkCategory": 0 },
                { "InterfaceAlias": "Ethernet", "NetworkCategory": 1 },
                { "InterfaceAlias": "Trabajo", "NetworkCategory": 2 }
            ]
        }"#;
        assert_eq!(
            analizar_json(con_banderas).unwrap(),
            valor!({ "rule": true, "public": ["Wi-Fi"], "enabled": true })
        );

        // Profile 0 significa Any (todos los perfiles).
        let cualquier_perfil = r#"{
            "profiles": [{ "Name": "Private", "Enabled": 1 }],
            "rules": [{ "Enabled": 1, "Direction": 1, "Action": 2, "Profile": 0 }],
            "networks": []
        }"#;
        assert_eq!(
            analizar_json(cualquier_perfil).unwrap(),
            valor!({ "rule": true, "public": [], "enabled": true })
        );

        // Ninguna regla válida: apagada (2), saliente (2), bloqueo (4) o solo Dominio+Público (5).
        let sin_regla_valida = r#"{
            "profiles": [{ "Name": "Private", "Enabled": 1 }],
            "rules": [
                { "Enabled": 2, "Direction": 1, "Action": 2, "Profile": 0 },
                { "Enabled": 1, "Direction": 2, "Action": 2, "Profile": 2 },
                { "Enabled": 1, "Direction": 1, "Action": 4, "Profile": 2 },
                { "Enabled": 1, "Direction": 1, "Action": 2, "Profile": 5 }
            ],
            "networks": []
        }"#;
        assert_eq!(
            analizar_json(sin_regla_valida).unwrap(),
            valor!({ "rule": false, "public": [], "enabled": true })
        );
    }

    #[test]
    fn acepta_un_solo_elemento_en_lista_o_suelto() {
        let sueltos = "\u{feff}{\
            \"profiles\": { \"Name\": \"Private\", \"Enabled\": true },\
            \"rules\": { \"Enabled\": \"True\", \"Direction\": \"Inbound\", \"Action\": \"Allow\", \"Profile\": \"Any\" },\
            \"networks\": { \"InterfaceAlias\": \"Wi-Fi\", \"NetworkCategory\": \"Public\" }\
        }";
        assert_eq!(
            analizar_json(sueltos).unwrap(),
            valor!({ "rule": true, "public": ["Wi-Fi"], "enabled": true })
        );

        let en_lista = r#"{
            "profiles": [{ "Name": "Private", "Enabled": true }],
            "rules": [{ "Enabled": true, "Direction": "Inbound", "Action": "Allow", "Profile": "Private" }],
            "networks": [{ "InterfaceAlias": "Ethernet", "NetworkCategory": "Public" }]
        }"#;
        assert_eq!(
            analizar_json(en_lista).unwrap(),
            valor!({ "rule": true, "public": ["Ethernet"], "enabled": true })
        );
    }

    #[test]
    fn sin_reglas_con_cortafuegos_encendido_o_apagado_y_red_publica() {
        let sin_reglas = r#"{
            "profiles": [{ "Name": "Private", "Enabled": "True" }],
            "rules": [],
            "networks": [
                { "InterfaceAlias": "Wi-Fi", "NetworkCategory": "Public" },
                { "InterfaceAlias": "Wi-Fi", "NetworkCategory": "Public" },
                { "InterfaceAlias": "Ethernet 2", "NetworkCategory": 0 }
            ]
        }"#;
        assert_eq!(
            analizar_json(sin_reglas).unwrap(),
            valor!({ "rule": false, "public": ["Wi-Fi", "Ethernet 2"], "enabled": true })
        );

        let apagado = r#"{
            "profiles": [
                { "Name": "Domain", "Enabled": "False" },
                { "Name": "Private", "Enabled": 0 },
                { "Name": "Public", "Enabled": false }
            ],
            "rules": null,
            "networks": [{ "InterfaceAlias": "Wi-Fi", "NetworkCategory": "Private" }]
        }"#;
        assert_eq!(
            analizar_json(apagado).unwrap(),
            valor!({ "rule": false, "public": [], "enabled": false })
        );

        assert!(analizar_json("no es json").is_err());
        assert!(analizar_json("null").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn guion_real_en_windows_se_lee() {
        // En el Windows de GitHub, con las demás pruebas a la vez, PowerShell llegó a tardar más de 15 s en arrancar.
        let salida = ejecutar_guion_con(Duration::from_secs(90)).unwrap();
        let estado = analizar_json(&salida).unwrap();
        assert!(estado["rule"].is_boolean());
        assert!(estado["enabled"].is_boolean());
        assert!(estado["public"].is_array());
    }
}
