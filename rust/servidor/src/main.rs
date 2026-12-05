//! Manna rust: el servidor. Sin ventanas (como lo arranca el contrato, `test/contrato/arnes.mjs`) lee las mismas
//! variables de entorno que Manna web (`PORT`, `MANNA_DATA`, `MANNA_NAME`, `MANNA_WEB`…). El núcleo lo construye
//! el encargo A.
use axum::{routing::get, Json, Router};
use serde_json::json;

#[tokio::main]
async fn main() {
    let carpetas = manna_datos::Carpetas::encontrar().expect("no se pudo abrir la carpeta de datos");
    let app = Router::new().route("/api/ping", get(|| async { Json(json!({ "app": "manna" })) }));
    let puerto = std::env::var("PORT").ok().and_then(|p| p.parse().ok());
    let servidor = manna_borde::servir(app, manna_borde::Opciones { puerto, certificado: Some(carpetas.datos.join("certificado")), ..Default::default() })
        .await
        .expect("no se pudo abrir el puerto");
    println!("Manna rust en el puerto {}", servidor.puerto);
    tokio::signal::ctrl_c().await.ok();
    servidor.cerrar();
}
