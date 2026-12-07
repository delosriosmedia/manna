//! Quién usa la pantalla externa cuando en un mismo equipo corren Manna rust y Manna web: un archivo compartido,
//! `<oculta>/pantalla-externa.json` con `{ app, id, puerto, desde }`. El primero que abre la proyección lo escribe; el
//! segundo no la abre hasta que el primero lo borre. Si el primero se cae sin borrarlo, su `GET /api/ping` ya no
//! contesta (o contesta otro `id`) y el archivo se da por vacío. El mismo protocolo lo sigue Manna web.
use crate::{ahora_ms, red::pedir_ping};
use manna_datos::Entorno;
use serde_json::{json, Value};
use std::{
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::Duration,
};

const TOPE_PING: Duration = Duration::from_millis(1500);
const ESPERA_RELECTURA: Duration = Duration::from_millis(150);

#[derive(Clone, Debug)]
pub struct PantallaExterna {
    archivo: PathBuf,
    id: String,
    puerto: u16,
}

impl PantallaExterna {
    pub fn nuevo(oculta: &Path, id: &str, puerto: u16) -> Self {
        Self { archivo: oculta.join("pantalla-externa.json"), id: id.into(), puerto }
    }

    pub fn del_sistema(id: &str, puerto: u16) -> Self {
        Self::nuevo(&Entorno::del_sistema().oculta, id, puerto)
    }

    pub fn puerto(&self) -> u16 {
        self.puerto
    }

    /// Un archivo que falta o está dañado es lo mismo que uno libre.
    fn leer(&self) -> Option<Value> {
        serde_json::from_slice(&fs::read(&self.archivo).ok()?).ok()
    }

    fn id_del_archivo(&self) -> Option<String> {
        self.leer()?["id"].as_str().map(String::from)
    }

    /// El contenido del archivo si es de otro Manna que sigue vivo: contesta en su puerto y con ese mismo `id`.
    async fn dueno_vivo(&self) -> Option<Value> {
        let otro = self.leer()?;
        let id = otro["id"].as_str().filter(|i| *i != self.id)?;
        let puerto = u16::try_from(otro["puerto"].as_u64()?).ok()?;
        let ping = pedir_ping(Ipv4Addr::LOCALHOST, puerto, TOPE_PING).await?;
        (ping["id"].as_str() == Some(id)).then_some(otro)
    }

    /// Escribe a nombre de este Manna con un temporal y `rename`, para que nadie lea el archivo a medias.
    fn escribir(&self) -> std::io::Result<()> {
        let temporal = self.archivo.with_extension(format!("{}.tmp", std::process::id()));
        if let Some(carpeta) = self.archivo.parent() {
            fs::create_dir_all(carpeta)?;
        }
        let dato = json!({ "app": "Manna rust", "id": self.id, "puerto": self.puerto, "desde": ahora_ms() });
        fs::write(&temporal, dato.to_string())?;
        fs::rename(&temporal, &self.archivo).inspect_err(|_| drop(fs::remove_file(&temporal)))
    }

    /// `None`: la pantalla es de este Manna y puede abrir la ventana. `Some({ app, puerto })`: la tiene otro (o no se pudo
    /// escribir el archivo): no se abre y se reintenta en la vuelta siguiente.
    pub async fn tomar(&self) -> Option<Value> {
        let ocupada = |otro: Option<Value>| otro.map_or(json!({ "app": "Manna", "puerto": null }), |o| json!({ "app": o["app"], "puerto": o["puerto"] }));
        if let Some(otro) = self.dueno_vivo().await {
            return Some(ocupada(Some(otro)));
        }
        if let Err(e) = self.escribir() {
            eprintln!("No se pudo escribir {}: {e}", self.archivo.display());
            return Some(ocupada(None));
        }
        // Dos Manna que arrancan a la vez escriben los dos: gana el último, y el otro lo ve al releer.
        tokio::time::sleep(ESPERA_RELECTURA).await;
        (self.id_del_archivo().as_deref() != Some(&self.id)).then(|| ocupada(self.leer()))
    }

    /// Borra el archivo solo si es de este Manna.
    pub fn soltar(&self) {
        if self.id_del_archivo().as_deref() == Some(&self.id) {
            let _ = fs::remove_file(&self.archivo);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::azar_hex;
    use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};

    fn carpeta() -> PathBuf {
        std::env::temp_dir().join(format!("manna-pantalla-externa-{}", azar_hex(6)))
    }

    /// Un `GET /api/ping` de mentira que contesta siempre con ese `id`; devuelve su puerto.
    async fn ping_de_mentira(id: &'static str) -> u16 {
        let oyente = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let puerto = oyente.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut flujo, _)) = oyente.accept().await {
                // Se lee la consulta antes de cerrar: cerrar con datos sin leer manda un RST y se pierde la respuesta.
                let _ = flujo.read(&mut [0; 1024]).await;
                let cuerpo = json!({ "app": "manna", "id": id }).to_string();
                let _ = flujo.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{cuerpo}", cuerpo.len()).as_bytes()).await;
            }
        });
        puerto
    }

    /// Un puerto en el que no escucha nadie.
    async fn puerto_cerrado() -> u16 {
        TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port()
    }

    fn con_dueno(oculta: &Path, id: &str, puerto: u16) {
        fs::create_dir_all(oculta).unwrap();
        fs::write(oculta.join("pantalla-externa.json"), json!({ "app": "Manna web", "id": id, "puerto": puerto, "desde": 1 }).to_string()).unwrap();
    }

    #[tokio::test]
    async fn sin_archivo_la_toma_y_la_suelta_solo_si_es_suya() {
        let oculta = carpeta().join("no-existe-aun");
        let yo = PantallaExterna::nuevo(&oculta, "yo", 3000);
        assert_eq!(yo.tomar().await, None);
        let escrito = yo.leer().unwrap();
        assert_eq!((escrito["app"].as_str(), escrito["id"].as_str(), escrito["puerto"].as_u64()), (Some("Manna rust"), Some("yo"), Some(3000)));
        assert!(escrito["desde"].as_u64().unwrap() > 0);
        // Otro Manna no borra el candado de este.
        PantallaExterna::nuevo(&oculta, "otro", 3001).soltar();
        assert!(yo.archivo.exists());
        yo.soltar();
        assert!(!yo.archivo.exists());
        // Suelto otra vez, o sin archivo: no pasa nada.
        yo.soltar();
    }

    #[tokio::test]
    async fn si_el_dueno_contesta_la_pantalla_esta_ocupada_y_se_libera_cuando_suelta() {
        let oculta = carpeta();
        let puerto = ping_de_mentira("web").await;
        con_dueno(&oculta, "web", puerto);
        let yo = PantallaExterna::nuevo(&oculta, "yo", 3000);
        assert_eq!(yo.tomar().await, Some(json!({ "app": "Manna web", "puerto": puerto })));
        // No se pisó el archivo del otro.
        assert_eq!(yo.id_del_archivo().as_deref(), Some("web"));
        fs::remove_file(&yo.archivo).unwrap();
        assert_eq!(yo.tomar().await, None);
    }

    #[tokio::test]
    async fn el_candado_de_un_dueno_caido_esta_libre() {
        // No contesta nadie.
        let oculta = carpeta();
        con_dueno(&oculta, "web", puerto_cerrado().await);
        let yo = PantallaExterna::nuevo(&oculta, "yo", 3000);
        assert_eq!(yo.tomar().await, None);
        assert_eq!(yo.id_del_archivo().as_deref(), Some("yo"));
        // Contesta otro Manna en ese puerto (el del archivo se cerró y el puerto lo tomó otro).
        let oculta = carpeta();
        con_dueno(&oculta, "web", ping_de_mentira("otro").await);
        assert_eq!(PantallaExterna::nuevo(&oculta, "yo", 3000).tomar().await, None);
        // Archivo dañado.
        let oculta = carpeta();
        fs::create_dir_all(&oculta).unwrap();
        fs::write(oculta.join("pantalla-externa.json"), "{ no es json").unwrap();
        assert_eq!(PantallaExterna::nuevo(&oculta, "yo", 3000).tomar().await, None);
    }

    #[tokio::test]
    async fn si_otro_escribe_mientras_se_espera_la_relectura_queda_ocupada() {
        let oculta = carpeta();
        let (yo, otro) = (PantallaExterna::nuevo(&oculta, "yo", 3000), PantallaExterna::nuevo(&oculta, "otro", 3001));
        let (resultado, ()) = tokio::join!(yo.tomar(), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            otro.escribir().unwrap();
        });
        assert_eq!(resultado, Some(json!({ "app": "Manna rust", "puerto": 3001 })));
        assert_eq!(yo.id_del_archivo().as_deref(), Some("otro"));
    }
}
