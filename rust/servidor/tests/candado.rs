//! Tres copias del ejecutable con los mismos datos, a la vez (como tres clics en el icono): queda una sola abierta.
use std::{
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

fn lanzar(datos: &std::path::Path, puerto: u16) -> Child {
    let web = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web");
    Command::new(env!("CARGO_BIN_EXE_manna"))
        .env("MANNA_DATA", datos)
        .env("MANNA_WEB", web)
        .env("PORT", puerto.to_string())
        .env("MANNA_NO_OPEN", "1")
        .env("MANNA_SIN_VENTANA", "1")
        .env("MANNA_SIN_HTTPS", "1")
        .env("MANNA_HOST", "127.0.0.1")
        .env("MANNA_NAME", format!("manna-candado-{puerto}"))
        .spawn()
        .expect("lanzar manna")
}

#[test]
fn tres_copias_con_los_mismos_datos_dejan_una_sola() {
    let datos = std::env::temp_dir().join(format!("manna-candado-{}", std::process::id()));
    let base = 19_300 + (std::process::id() % 300) as u16 * 3;
    let mut copias: Vec<Child> = (0..3u16).map(|i| lanzar(&datos, base + i)).collect();
    let hasta = Instant::now() + Duration::from_secs(40);
    let mut salidas = vec![None; 3];
    while Instant::now() < hasta && salidas.iter().filter(|s| s.is_some()).count() < 2 {
        for (i, c) in copias.iter_mut().enumerate() {
            if salidas[i].is_none() {
                salidas[i] = c.try_wait().expect("esperar").map(|e| e.code());
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    // Un momento más: si una tercera fuera a quedarse abierta por error, ya lo estaría.
    thread::sleep(Duration::from_millis(500));
    let abiertas: Vec<usize> = (0..3).filter(|&i| copias[i].try_wait().expect("esperar").is_none()).collect();
    for c in &mut copias {
        let _ = c.kill();
        let _ = c.wait();
    }
    let _ = std::fs::remove_dir_all(&datos);
    assert_eq!(abiertas.len(), 1, "quedaron abiertas {abiertas:?}; salidas {salidas:?}");
    assert!(salidas.iter().flatten().all(|c| *c == Some(0)), "las otras se cierran bien: {salidas:?}");
}
