//! El borde de Manna rust (fase E3, parte 2): puertos, `http` y `https` por el mismo puerto con el certificado propio,
//! archivos por trozos, el nombre `manna.local` y el QR. Lo construye el encargo C; la firma de lo público no cambia
//! sin avisar al encargo A, que lo usa.
use axum::Router;
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
};
use tokio::{net::TcpListener, task::JoinHandle};

/// Cómo abrir los puertos. Lo que falte se decide como en Manna web (`server/core/app.js`, `portCandidates`).
#[derive(Debug, Default, Clone)]
pub struct Opciones {
    /// `PORT`; sin él, el 80 y, si no se puede, del 8000 en adelante.
    pub puerto: Option<u16>,
    /// `MANNA_HOST`; sin él, todas las direcciones.
    pub host: Option<IpAddr>,
    /// La carpeta del certificado (`<datos>/certificado`); sin ella, solo `http`.
    pub certificado: Option<PathBuf>,
}

/// Lo abierto. Cada petición llega al `Router` con `ConnectInfo<SocketAddr>` (quién llama: el equipo o la red).
pub struct Servidor {
    pub puerto: u16,
    tarea: JoinHandle<()>,
}

impl Servidor {
    pub fn cerrar(self) {
        self.tarea.abort();
    }
}

/// Atiende `app` en el puerto elegido.
// shortcut: solo http en un puerto, sin el 80 ni el 8000 ni https; el encargo C lo completa sin cambiar la firma.
pub async fn servir(app: Router, opciones: Opciones) -> io::Result<Servidor> {
    let host = opciones.host.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let escucha = TcpListener::bind((host, opciones.puerto.unwrap_or(0))).await?;
    let puerto = escucha.local_addr()?.port();
    let tarea = tokio::spawn(async move {
        let _ = axum::serve(escucha, app.into_make_service_with_connect_info::<SocketAddr>()).await;
    });
    Ok(Servidor { puerto, tarea })
}
