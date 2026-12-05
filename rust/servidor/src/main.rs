//! Manna rust sin ventanas: el servidor solo, como lo arranca el contrato (`test/contrato/arnes.mjs`).
#[tokio::main]
async fn main() {
    if let Err(e) = manna_servidor::arrancar().await {
        eprintln!("\nNo se pudo iniciar Manna: {e}");
        std::process::exit(1);
    }
}
