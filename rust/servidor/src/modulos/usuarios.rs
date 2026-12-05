//! El módulo de usuarios (`server/modules/users/`): el administrador los crea, cambia y quita en Ajustes → Usuarios.
//! Las cuentas y el PIN son del núcleo (`usuarios.rs`, `sesiones.rs`); aquí, sus órdenes y el espacio `users`, la
//! lista sin PIN.
use crate::{http::HttpError, modulos::orden::Orden, texto_js, usuarios::Usuario, App};
use axum::Router;
use serde_json::{json, Value};

pub fn registrar(app: &App) -> Router<App> {
    app.estado.registrar("users", json!({ "list": [] }));
    publicar(app);
    app.accion("users.create", Some("users.manage"), |app, _, d| async move {
        let u = app.sesiones.usuarios.crear(&d["name"], &texto_js(&d["pin"]), &d["functions"], d["admin"] == true)?;
        publicar(&app);
        Ok(json!({ "id": u.id }))
    });
    app.accion("users.update", Some("users.manage"), |app, _, d| async move {
        app.sesiones.usuarios.actualizar(d["id"].as_str(), d.get("name"), d.get("functions"), d.get("admin"))?;
        publicar(&app);
        Ok(Value::Null)
    });
    // Cambiar el PIN de alguien cierra sus sesiones (menos la de quien lo cambia) y lo destraba si se bloqueó.
    app.accion("users.setPin", Some("users.manage"), |app, ctx, d| async move {
        let id = d["id"].as_str();
        app.sesiones.usuarios.cambiar_pin(id, &texto_js(&d["pin"]))?;
        let id = id.unwrap_or_default();
        app.sesiones.cerrar_usuario(id, ctx.sesion.as_ref().map(|s| s.id.as_str()));
        app.sesiones.destrabar(id);
        Ok(Value::Null)
    });
    app.accion("users.remove", Some("users.manage"), |app, ctx, d| async move {
        let id = d["id"].as_str();
        if id.is_some_and(|id| !id.is_empty()) && id == ctx.sesion.as_ref().and_then(|s| s.usuario.as_ref()).map(|u| u.id.as_str()) {
            return Err(HttpError::new(409, "No puedes quitarte a ti mismo: pídeselo a otro administrador."));
        }
        app.sesiones.usuarios.quitar(id)?;
        app.sesiones.cerrar_usuario(id.unwrap_or_default(), None);
        // Sus órdenes pasan a quien lo quita (o al primer administrador), para que no queden sin dueño.
        let a = ctx.sesion.as_ref().and_then(|s| s.usuario.as_ref()).map(|u| u.id.clone()).or_else(|| app.sesiones.usuarios.primer_admin().map(|u| u.id));
        if let (Some(orden), Some(a)) = (app.servicio::<Orden>(), a) {
            orden.reasignar(&app, id.unwrap_or_default(), &a);
        }
        publicar(&app);
        Ok(Value::Null)
    });
    Router::new()
}

fn publicar(app: &App) {
    let lista: Vec<Value> = app.sesiones.usuarios.lista().iter().map(Usuario::vista).collect();
    app.estado.poner("users", json!({ "list": lista }));
}
