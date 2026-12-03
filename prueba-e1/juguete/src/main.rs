// Servidor de juguete de la fase E1 (docs/plan-escritorio-rust.md, sección 13): sirve web/, un flujo de eventos
// (SSE, como GET /api/events) y una orden (POST /api/action, que se reenvía como «patch»). Solo para medir el
// piso de arranque y de memoria de un servidor en Rust. Desechable.
use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
    routing::{get, post},
    Json, Router,
};
use std::{convert::Infallible, time::Duration};
use tokio::sync::broadcast::Sender;
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let raiz = std::env::var("MANNA_WEB").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../..").into());
    let puerto = std::env::var("PORT").unwrap_or_else(|_| "8127".into());
    let (tx, _) = tokio::sync::broadcast::channel::<String>(64);
    let app = Router::new()
        .route("/api/events", get(eventos))
        .route("/api/action", post(orden))
        .fallback_service(ServeDir::new(format!("{raiz}/web")))
        .with_state(tx);
    let escucha = tokio::net::TcpListener::bind(format!("127.0.0.1:{puerto}")).await.expect("puerto ocupado");
    println!("juguete escuchando en {puerto}");
    axum::serve(escucha, app).await.unwrap();
}

async fn eventos(State(tx): State<Sender<String>>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let inicio = tokio_stream::once(Ok(Event::default().event("state").data("{}")));
    let cambios = BroadcastStream::new(tx.subscribe()).filter_map(|m| m.ok().map(|d| Ok(Event::default().event("patch").data(d))));
    Sse::new(inicio.chain(cambios)).keep_alive(KeepAlive::new().interval(Duration::from_secs(10)).event(Event::default().event("ping").data("{}")))
}

async fn orden(State(tx): State<Sender<String>>, Json(orden): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let _ = tx.send(orden.to_string());
    Json(serde_json::json!({ "ok": true }))
}
