//! Módulo Medios (`server/modules/media/`): biblioteca de imágenes subidas,
//! categorías, orden a mano y tipo proyectable `image`. Los videos, audios y YouTube se sumarán aquí en las partes 5 y 6.

pub mod categorias;
pub mod imagenes;

use crate::{
    ahora_ms,
    almacen::Almacen,
    azar_hex,
    http::{json, leer, Ctx, HttpError},
    modulos::{
        imagenes::{extension, info_imagen},
        orden, proyeccion,
        tipos::{aplicar_vista, vista_inicial, Tipo},
    },
    tiempo_real::parametro,
    usuarios::limpiar_nombre,
    verdadero, App,
};
use axum::{
    extract::{Path, Request, State},
    http::header,
    response::Response,
    routing::post,
    Router,
};
use categorias::{
    agregar_categoria, mover_a_categoria, normalizar_categorias, ordenar_categorias,
    ordenar_elementos, quitar_categoria, quitar_item_de_categorias, renombrar_categoria,
};
use imagenes::{
    ajuste_valido, borrar_en_medios, es_ajuste_exacto, id_valido, marca_ms, punto,
    ruta_relativa_segura, url_imagen, url_thumb, vista_imagen, CARPETA_IMAGENES,
    LIMITE_IMAGEN, LIMITE_MINIATURA, NO_BORRAR_CARPETA, NO_EXISTE_IMAGEN, TIPOS_DECLARADOS,
};
use serde_json::{json as valor, Value};
use std::{
    cmp::Reverse,
    collections::HashSet,
    path::{Path as Ruta, PathBuf},
    sync::Arc,
};

pub struct Medios {
    guardado: Arc<Almacen>,
}

fn lista_mut<'a>(d: &'a mut Value, clave: &str) -> &'a mut Vec<Value> {
    let l = &mut d[clave];
    if !l.is_array() {
        *l = valor!([]);
    }
    match l {
        Value::Array(l) => l,
        _ => unreachable!("se acaba de poner una lista"),
    }
}

fn existe_en_datos(d: &Value, id: &str) -> bool {
    d["images"]
        .as_array()
        .is_some_and(|l| l.iter().any(|i| i["id"].as_str() == Some(id)))
}

impl Medios {
    pub fn buscar_imagen(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| {
            d["images"]
                .as_array()?
                .iter()
                .find(|i| i["id"].as_str() == Some(id))
                .cloned()
        })
    }

    pub fn publicar(&self, app: &App) {
        let (imagenes, categorias, orden_principal) = self.guardado.con(|d| {
            let mut imgs = d["images"].as_array().cloned().unwrap_or_default();
            // Las más recientes, primero.
            imgs.sort_by_key(|i| Reverse(marca_ms(&i["added"])));
            let imgs: Vec<Value> = imgs.iter().map(vista_imagen).collect();
            let cats: Vec<Value> = d["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    valor!({
                        "id": c["id"],
                        "name": c["name"],
                        "items": c["items"].as_array().cloned().unwrap_or_default(),
                    })
                })
                .collect();
            let principal = d["mainOrder"].as_array().cloned().unwrap_or_default();
            (imgs, cats, principal)
        });
        app.estado.poner(
            "media",
            valor!({
                "images": imagenes,
                "videos": [],
                "audios": [],
                "youtube": [],
                "categories": categorias,
                "mainOrder": orden_principal,
            }),
        );
    }

    /// Se llama siempre tras soltar el candado del almacén: refrescar vuelve a resolver el tipo.
    fn confirmar(&self, app: &App) {
        self.publicar(app);
        proyeccion::refrescar(app);
    }

    /// Quita un elemento de la biblioteca, borra sus archivos dentro de `data/media/` y poda orden y proyección.
    pub fn quitar(&self, app: &App, id: &str) -> Result<(), HttpError> {
        let (archivo, miniatura) = self.guardado.cambiar(|d| {
            let pos = d["images"]
                .as_array()
                .and_then(|l| l.iter().position(|i| i["id"].as_str() == Some(id)))
                .ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
            if d["images"][pos]["source"] == "folder" {
                return Err(HttpError::new(409, NO_BORRAR_CARPETA));
            }
            let archivo = d["images"][pos]["file"].as_str().map(String::from);
            let miniatura = d["images"][pos]["thumb"].as_str().map(String::from);
            if let Some(imgs) = d["images"].as_array_mut() {
                imgs.remove(pos);
            }
            quitar_item_de_categorias(lista_mut(d, "categories"), id);
            Ok((archivo, miniatura))
        })?;
        let dir_medios = app.datos.join("media");
        if let Some(rel) = archivo {
            borrar_en_medios(&dir_medios, &rel);
        }
        if let Some(rel) = miniatura {
            borrar_en_medios(&dir_medios, &rel);
        }
        self.confirmar(app);
        orden::podar(app);
        proyeccion::podar(app);
        Ok(())
    }

}

type Manejo = fn(&Medios, &App, Value) -> Result<Value, HttpError>;

fn accion(app: &App, m: &Arc<Medios>, tipo: &str, f: Manejo) {
    let m = m.clone();
    app.accion(tipo, Some("media.edit"), move |app, _, datos| {
        let m = m.clone();
        async move { f(&m, &app, datos) }
    });
}

pub fn registrar(app: &App) -> Router<App> {
    let guardado = app.almacen("medios", valor!({ "images": [] }));
    let dir_medios = app.datos.join("media");
    let cambio_inicio = guardado.con(|d| {
        if !d["images"].is_array() {
            d["images"] = valor!([]);
        }
        normalizar_categorias(d);
        let antes = d["images"].as_array().map_or(0, Vec::len);
        // Fichas cuyo archivo subido ya no está se quitan al arrancar.
        if let Some(imgs) = d["images"].as_array_mut() {
            imgs.retain(|img| {
                img["source"] == "folder"
                    || verdadero(&img["atChurch"])
                    || img["file"]
                        .as_str()
                        .and_then(|f| ruta_relativa_segura(&dir_medios, f))
                        .is_some_and(|p| p.is_file())
            });
        }
        d["images"].as_array().map_or(0, Vec::len) != antes
    });
    if cambio_inicio {
        let _ = guardado.cambiar(|_| Ok::<_, HttpError>(()));
    }

    let m = Arc::new(Medios { guardado });

    app.estado.registrar(
        "media",
        valor!({
            "images": [],
            "videos": [],
            "audios": [],
            "youtube": [],
            "categories": [],
            "mainOrder": [],
        }),
    );

    m.publicar(app);

    app.dar_servicio(m.clone());
    app.tipo("image", Arc::new(TipoImagen(m.clone())));

    accion(app, &m, "media.rename", |m, app, d| {
        let limpio = limpiar_nombre(&d["name"], 80);
        if limpio.is_empty() {
            return Err(HttpError::new(400, "Escribe un nombre."));
        }
        let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
        m.guardado.cambiar(|g| {
            let img = lista_mut(g, "images")
                .iter_mut()
                .find(|i| i["id"].as_str() == Some(id))
                .ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
            img["name"] = valor!(limpio);
            Ok(())
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.fit", |m, app, d| {
        let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
        m.guardado.cambiar(|g| {
            let img = lista_mut(g, "images")
                .iter_mut()
                .find(|i| i["id"].as_str() == Some(id))
                .ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
            if !es_ajuste_exacto(&d["fit"]) {
                return Err(HttpError::new(400, "Ajuste no válido."));
            }
            let fit = ajuste_valido(&d["fit"]);
            img["fit"] = valor!(fit);
            if d.get("x").is_some() {
                let vista = aplicar_vista(
                    &vista_inicial(&valor!(fit), None),
                    &valor!({ "x": d["x"], "y": d["y"] }),
                );
                if let Some((nx, ny)) = punto(&vista) {
                    img["x"] = valor!(nx);
                    img["y"] = valor!(ny);
                }
            }
            Ok(())
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.remove", |m, app, d| {
        let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
        m.quitar(app, id)?;
        Ok(Value::Null)
    });

    accion(app, &m, "media.categoryAdd", |m, app, d| {
        let id = m.guardado.cambiar(|g| {
            agregar_categoria(lista_mut(g, "categories"), azar_hex(4), &d["name"])
        })?;
        m.confirmar(app);
        Ok(valor!({ "id": id }))
    });

    accion(app, &m, "media.categoryRename", |m, app, d| {
        let id = d["id"].as_str().unwrap_or("");
        m.guardado.cambiar(|g| {
            renombrar_categoria(lista_mut(g, "categories"), id, &d["name"])
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.categoryRemove", |m, app, d| {
        let id = d["id"].as_str().unwrap_or("");
        m.guardado.cambiar(|g| quitar_categoria(lista_mut(g, "categories"), id))?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.categoryMove", |m, app, d| {
        let destino = verdadero(&d["to"]).then(|| d["to"].as_str().unwrap_or(""));
        let item = d["item"].as_str();
        m.guardado.cambiar(|g| {
            let existe_item = item.is_some_and(|id| existe_en_datos(g, id));
            mover_a_categoria(lista_mut(g, "categories"), item, destino, |_| existe_item)
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.order", |m, app, d| {
        let categoria = verdadero(&d["category"]).then(|| d["category"].as_str().unwrap_or(""));
        m.guardado.cambiar(|g| {
            let existentes: HashSet<String> = g["images"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| i["id"].as_str().map(String::from))
                .collect();
            let mut categorias = g["categories"].as_array().cloned().unwrap_or_default();
            let mut principal = g["mainOrder"].as_array().cloned().unwrap_or_default();
            ordenar_elementos(&mut categorias, &mut principal, categoria, &d["items"], |id| {
                existentes.contains(id)
            })?;
            g["categories"] = valor!(categorias);
            g["mainOrder"] = valor!(principal);
            Ok(())
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.categoryOrder", |m, app, d| {
        m.guardado.cambiar(|g| ordenar_categorias(lista_mut(g, "categories"), &d["ids"]))?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    Router::new()
        .route("/api/media/images", post(subir_imagen))
        .route("/api/media/images/{id}/thumb", post(subir_miniatura))
}

fn servicio(app: &App) -> Result<Arc<Medios>, HttpError> {
    app.servicio::<Medios>().ok_or_else(|| HttpError::interno("sin medios"))
}

async fn escribir_en_medios(dir_medios: &Ruta, rel: &str, bytes: &[u8]) -> Result<(), HttpError> {
    let destino = ruta_relativa_segura(dir_medios, rel)
        .ok_or_else(|| HttpError::new(400, "Ruta de archivo no válida."))?;
    let padre = destino.parent().ok_or_else(|| HttpError::interno("sin carpeta padre"))?;
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    tokio::fs::create_dir_all(padre).await.map_err(HttpError::interno)?;
    tokio::fs::write(&parcial, bytes).await.map_err(HttpError::interno)?;
    if let Err(e) = tokio::fs::rename(&parcial, &destino).await {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    Ok(())
}

async fn subir_imagen(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    let tipo = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if !TIPOS_DECLARADOS.contains(&tipo.as_str()) {
        return Err(HttpError::new(415, "Usa una imagen JPG, PNG, WebP o GIF."));
    }
    let nombre_param = parametro(req.uri().query(), "name");
    let cuerpo = leer(req, LIMITE_IMAGEN).await?;
    if cuerpo.is_empty() {
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    // Se reconoce el formato real por su cabecera, nunca por lo que declaró quien sube.
    let Some((formato, ancho, alto)) = info_imagen(&cuerpo[..cuerpo.len().min(1 << 20)]) else {
        return Err(HttpError::new(
            415,
            "Ese archivo no es una imagen que Manna pueda mostrar. Usa JPG, PNG, WebP o GIF.",
        ));
    };
    let id = azar_hex(6);
    let archivo = format!("{CARPETA_IMAGENES}/{id}{}", extension(formato));
    let dir_medios = app.datos.join("media");
    escribir_en_medios(&dir_medios, &archivo, &cuerpo).await?;
    let limpio = limpiar_nombre(&nombre_param.map_or(Value::Null, Value::String), 80);
    let nombre = if limpio.is_empty() { "Imagen".into() } else { limpio };
    let ficha = valor!({
        "id": id,
        "file": archivo,
        "thumb": null,
        "bytes": cuerpo.len() as u64,
        "width": ancho,
        "height": alto,
        "name": nombre,
        "fit": "contain",
        "added": ahora_ms(),
    });
    let medios = servicio(&app)?;
    medios.guardado.cambiar(|d| {
        lista_mut(d, "images").push(ficha.clone());
        Ok::<_, HttpError>(())
    })?;
    medios.confirmar(&app);
    Ok(json(vista_imagen(&ficha)))
}

async fn subir_miniatura(
    State(app): State<App>,
    ctx: Ctx,
    Path(id): Path<String>,
    req: Request,
) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    if !id_valido(&id) {
        return Err(HttpError::new(404, NO_EXISTE_IMAGEN));
    }
    let medios = servicio(&app)?;
    if medios.buscar_imagen(&id).is_none() {
        return Err(HttpError::new(404, NO_EXISTE_IMAGEN));
    }
    let cuerpo = leer(req, LIMITE_MINIATURA).await?;
    if cuerpo.is_empty() {
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    if !matches!(info_imagen(&cuerpo[..cuerpo.len().min(1 << 20)]), Some(("jpeg", ..))) {
        return Err(HttpError::new(415, "La miniatura debe ser un JPG."));
    }
    let archivo = format!("{CARPETA_IMAGENES}/{id}.mini.jpg");
    let dir_medios = app.datos.join("media");
    escribir_en_medios(&dir_medios, &archivo, &cuerpo).await?;
    let actualizada = medios.guardado.cambiar(|d| {
        let img = lista_mut(d, "images")
            .iter_mut()
            .find(|i| i["id"].as_str() == Some(id.as_str()))
            .ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
        img["thumb"] = valor!(archivo);
        Ok(img.clone())
    });
    let img = match actualizada {
        Ok(img) => img,
        Err(err) => {
            borrar_en_medios(&dir_medios, &archivo);
            return Err(err);
        }
    };
    medios.confirmar(&app);
    Ok(json(vista_imagen(&img)))
}

/// Tipo de contenido `image` (`data = { id, fit, x?, y? }`): ajuste, zoom y punto central al aire.
struct TipoImagen(Arc<Medios>);

impl Tipo for TipoImagen {
    fn etiqueta(&self) -> &'static str {
        "Imagen"
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let img = self.0.buscar_imagen(datos["id"].as_str()?)?;
        let fit = ajuste_valido(if datos["fit"].is_null() { &img["fit"] } else { &datos["fit"] });
        let x = if datos["x"].is_null() { &img["x"] } else { &datos["x"] };
        let y = if datos["y"].is_null() { &img["y"] } else { &datos["y"] };
        let mut d = valor!({ "id": img["id"], "fit": fit });
        if let Some((px, py)) = punto(&valor!({ "x": x, "y": y })) {
            d["x"] = valor!(px);
            d["y"] = valor!(py);
        }
        let ancho = marca_ms(&img["width"]);
        let alto = marca_ms(&img["height"]);
        Some(valor!({
            "title": img["name"],
            "subtitle": format!("Imagen · {ancho} × {alto}"),
            "steps": 1,
            "data": d,
        }))
    }

    fn resolver(&self, datos: &Value, _paso: Option<i64>) -> Option<Value> {
        let img = self.0.buscar_imagen(datos["id"].as_str()?)?;
        let fit = ajuste_valido(if datos["fit"].is_null() { &img["fit"] } else { &datos["fit"] });
        let x = if datos["x"].is_null() { &img["x"] } else { &datos["x"] };
        let y = if datos["y"].is_null() { &img["y"] } else { &datos["y"] };
        let mut res = valor!({
            "title": img["name"],
            "url": url_imagen(&img),
            "width": img["width"],
            "height": img["height"],
            "fit": fit,
        });
        if let Some(thumb) = url_thumb(&img) {
            res["thumb"] = valor!(thumb);
        }
        if let Some((px, py)) = punto(&valor!({ "x": x, "y": y })) {
            res["x"] = valor!(px);
            res["y"] = valor!(py);
        }
        Some(res)
    }

    fn en_vivo(&self, contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        let inicial = match previo {
            Some((estado, _)) if !estado.is_null() => Some(estado.clone()),
            _ => punto(contenido).map(|(x, y)| valor!({ "x": x, "y": y })),
        };
        Some(vista_inicial(&contenido["fit"], inicial.as_ref()))
    }

    fn mandar(&self, estado: &Value, parche: &Value, _contenido: &Value, _ahora: u64) -> Result<Value, HttpError> {
        Ok(aplicar_vista(estado, parche))
    }
}
