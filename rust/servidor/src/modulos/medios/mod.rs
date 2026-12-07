//! Módulo Medios (`server/modules/media/`): imágenes, videos, audios y YouTube (subidos, descargados
//! y de `Contenido/Medios`), categorías, orden a mano, cola de conversiones, vistas previas y tipos
//! `image`, `video`, `audio` y `youtube`.

pub mod categorias;
pub mod clips;
pub mod conversion;
pub mod imagenes;
pub mod vista_previa;
pub mod youtube;

use crate::{
    ahora_ms,
    almacen::Almacen,
    azar_hex,
    http::{json, leer, Ctx, HttpError},
    modulos::{
        imagenes::{extension, info_imagen},
        orden, proyeccion,
        tipos::{aplicar_vista, vista_inicial, Reloj, Tipo},
    },
    texto_js,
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
use clips::{
    a_vtt, archivos_a_borrar_clip, archivos_derivados_clip, carpeta_clip, duracion_de,
    elegir_subtitulos, es_usable, es_visual, etiqueta_clip, extension_de, forma_de,
    id_archivo_carpeta, nombre_desde_archivo, plan_para, puede_original, quitar_extension,
    reloj_texto, reproduce_tal_cual, ruta_archivo_carpeta, sellado, subtitulos_de, tipo_clip,
    url_de_clip, url_local_clip, validar_extension_subida, vista_clip, AccionPlan, Plan,
    ERROR_EXT_NO_RECONOCIDA, ERROR_NECESITA_FFMPEG, ERROR_ORIGINAL_LOCAL,
    ERROR_SUBTITULOS_FORMATO, ERROR_SUBTITULOS_SOLO_VIDEO, LIMITE_AUDIO, LIMITE_SUBTITULO,
    LIMITE_VIDEO, MAX_DURACION, NO_EXISTE_CLIP, SUBTITULO_EXTENSIONES,
};
use conversion::{esta_sonando, Convertidor, TareaConversion};
use imagenes::{
    ajuste_valido, borrar_en_medios, es_ajuste_exacto, id_valido, marca_ms, punto,
    ruta_relativa_segura, url_imagen, url_thumb, vista_imagen, CARPETA_IMAGENES,
    LIMITE_IMAGEN, LIMITE_MINIATURA, NO_BORRAR_CARPETA, NO_EXISTE_IMAGEN, TIPOS_DECLARADOS,
};
use serde_json::{json as valor, Value};
use std::{
    cmp::Reverse,
    collections::HashSet,
    fs,
    path::{Path as Ruta, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncWriteExt, sync::broadcast};
use tokio_stream::StreamExt;
use vista_previa::VistasPrevias;
use youtube::{
    buscar_subtitulos, id_video_valido, limpiar_vtt, olvidar as olvidar_descarga, youtube_enlaces,
    youtube_id, AlInformar, Descargador, TareaDescarga, ERROR_ENLACE_INVALIDO, ERROR_INTERRUMPIDA,
    ERROR_MUCHOS_INVALIDO, LIMITE_ENLACES_BYTES, MUCHOS_YOUTUBE,
};

const MUY_GRANDE: &str = "El archivo o la petición es demasiado grande.";

pub struct Medios {
    guardado: Arc<Almacen>,
    convertidor: Convertidor,
    vistas_previas: VistasPrevias,
    descargador: Descargador,
    cerrado: AtomicBool,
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
    let en = |clave: &str| {
        d[clave]
            .as_array()
            .is_some_and(|l| l.iter().any(|i| i["id"].as_str() == Some(id)))
    };
    en("images") || en("clips")
}

fn modificado_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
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

    pub fn buscar_clip(&self, id: &str) -> Option<Value> {
        self.guardado.con(|d| {
            d["clips"]
                .as_array()?
                .iter()
                .find(|c| c["id"].as_str() == Some(id))
                .cloned()
        })
    }

    pub fn buscar_por_video(&self, video_id: &str) -> Option<Value> {
        self.guardado.con(|d| {
            d["clips"]
                .as_array()?
                .iter()
                .find(|c| c["videoId"].as_str() == Some(video_id))
                .cloned()
        })
    }

    pub fn ruta_entrada_clip(&self, app: &App, clip: &Value) -> Option<PathBuf> {
        let archivo = clip["file"].as_str().filter(|s| !s.is_empty())?;
        if clip["source"] == "folder" {
            ruta_archivo_carpeta(&app.contenido.borrow().medios, archivo)
        } else {
            ruta_relativa_segura(&app.datos.join("media"), archivo)
        }
    }

    pub fn archivo_vista_previa(&self, app: &App, datos: &Value) -> Option<PathBuf> {
        let clip = self.buscar_clip(datos["id"].as_str()?)?;
        if clip["kind"] == "audio" || !es_usable(&clip) {
            return None;
        }
        self.ruta_entrada_clip(app, &clip)
    }

    fn url_vista_previa(&self, app: &App, clip: &Value) -> Option<String> {
        if clip["kind"] == "audio" {
            return None;
        }
        let ruta = self.ruta_entrada_clip(app, clip)?;
        self.vistas_previas.url_para(&ruta)
    }

    pub fn publicar(&self, app: &App) {
        let (imagenes, videos, audios, youtube, categorias, orden_principal) = self.guardado.con(|d| {
            let mut imgs = d["images"].as_array().cloned().unwrap_or_default();
            // Las más recientes, primero.
            imgs.sort_by_key(|i| Reverse(marca_ms(&i["added"])));
            let imgs: Vec<Value> = imgs.iter().map(vista_imagen).collect();

            let clips = d["clips"].as_array().cloned().unwrap_or_default();
            let vistas_de = |kind: &str| -> Vec<Value> {
                let mut lista: Vec<&Value> = clips.iter().filter(|c| c["kind"] == kind).collect();
                lista.sort_by_key(|c| Reverse(marca_ms(&c["added"])));
                lista.into_iter().map(vista_clip).collect()
            };
            let videos = vistas_de("video");
            let audios = vistas_de("audio");
            let youtube = vistas_de("youtube");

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
            (imgs, videos, audios, youtube, cats, principal)
        });
        app.estado.poner(
            "media",
            valor!({
                "images": imagenes,
                "videos": videos,
                "audios": audios,
                "youtube": youtube,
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

    /// Quita un elemento de la biblioteca, cancela conversiones, borra sus archivos dentro de `data/media/` y poda orden y proyección.
    pub fn quitar(&self, app: &App, id: &str) -> Result<(), HttpError> {
        enum Quitado {
            Clip(Vec<String>),
            Imagen(Option<String>, Option<String>),
        }
        let quitado = self.guardado.cambiar(|d| {
            if let Some(pos) = d["clips"]
                .as_array()
                .and_then(|l| l.iter().position(|c| c["id"].as_str() == Some(id)))
            {
                if d["clips"][pos]["source"] == "folder" {
                    return Err(HttpError::new(409, NO_BORRAR_CARPETA));
                }
                let archivos = archivos_a_borrar_clip(&d["clips"][pos]);
                if let Some(clips) = d["clips"].as_array_mut() {
                    clips.remove(pos);
                }
                quitar_item_de_categorias(lista_mut(d, "categories"), id);
                return Ok(Quitado::Clip(archivos));
            }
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
            Ok(Quitado::Imagen(archivo, miniatura))
        })?;

        let dir_medios = app.datos.join("media");
        match quitado {
            Quitado::Clip(archivos) => {
                // Se cancela antes de borrar para que yt-dlp y ffmpeg no escriban más archivos de ese clip.
                self.descargador.cancelar(id);
                olvidar_descarga(app, id);
                self.convertidor.cancelar(id);
                for rel in archivos {
                    borrar_en_medios(&dir_medios, &rel);
                }
            }
            Quitado::Imagen(archivo, miniatura) => {
                if let Some(rel) = archivo {
                    borrar_en_medios(&dir_medios, &rel);
                }
                if let Some(rel) = miniatura {
                    borrar_en_medios(&dir_medios, &rel);
                }
            }
        }
        self.confirmar(app);
        orden::podar(app);
        proyeccion::podar(app);
        Ok(())
    }

    fn cerrar(&self) {
        self.cerrado.store(true, SeqCst);
        self.vistas_previas.cerrar();
        self.convertidor.cerrar();
        self.descargador.cerrar();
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
        if !d["clips"].is_array() {
            d["clips"] = valor!([]);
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

    let convertidor = Convertidor::nuevo(app);
    let vistas_previas = VistasPrevias::nuevo(dir_medios, convertidor.clone());
    let descargador = Descargador::nuevo(app);
    let m = Arc::new(Medios {
        guardado,
        convertidor,
        vistas_previas: vistas_previas.clone(),
        descargador,
        cerrado: AtomicBool::new(false),
    });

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

    let _ = fs::create_dir_all(&app.contenido.borrow().medios);
    let app_carpeta = app.clone();
    app.montar("/medios/", move || app_carpeta.contenido.borrow().medios.clone());

    m.publicar(app);

    app.dar_servicio(m.clone());
    app.dar_servicio(Arc::new(vistas_previas));
    app.tipo("image", Arc::new(TipoImagen(m.clone())));
    app.tipo("video", Arc::new(TipoClip { app: app.clone(), medios: m.clone(), kind: "video" }));
    app.tipo("audio", Arc::new(TipoClip { app: app.clone(), medios: m.clone(), kind: "audio" }));
    app.tipo("youtube", Arc::new(TipoClip { app: app.clone(), medios: m.clone(), kind: "youtube" }));

    accion(app, &m, "media.rename", |m, app, d| {
        let limpio = limpiar_nombre(&d["name"], 80);
        if limpio.is_empty() {
            return Err(HttpError::new(400, "Escribe un nombre."));
        }
        let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_IMAGEN))?;
        m.guardado.cambiar(|g| {
            if let Some(clip) = lista_mut(g, "clips")
                .iter_mut()
                .find(|c| c["id"].as_str() == Some(id))
            {
                clip["name"] = valor!(limpio);
                clip["named"] = valor!(true);
                return Ok(());
            }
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

    let m_yt = m.clone();
    app.accion("media.youtube", Some("media.edit"), move |app, _, d| {
        let m = m_yt.clone();
        async move { agregar_youtube(&app, &m, &texto_js(&d["link"])) }
    });

    let m_yt_muchos = m.clone();
    app.accion("media.youtubeMany", Some("media.edit"), move |app, _, d| {
        let m = m_yt_muchos.clone();
        async move { agregar_muchos_youtube(&app, &m, &d["videoIds"]) }
    });

    let m_retry = m.clone();
    app.accion("media.retry", Some("media.edit"), move |app, _, d| {
        let m = m_retry.clone();
        async move {
            let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
            let mut clip = m.buscar_clip(id).ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
            if !matches!(clip["status"].as_str(), Some("error" | "needs-ffmpeg")) {
                return Ok(Value::Null);
            }
            // Un video de YouTube que no llegó a bajar se descarga de nuevo.
            if clip["source"] == "youtube"
                && m.ruta_entrada_clip(&app, &clip).is_none_or(|p| !p.is_file())
            {
                let Some(video_id) = clip["videoId"]
                    .as_str()
                    .filter(|v| id_video_valido(v))
                    .map(String::from)
                else {
                    return Ok(Value::Null);
                };
                let nombre = m.guardado.cambiar(|g| {
                    let Some(actual) = lista_mut(g, "clips")
                        .iter_mut()
                        .find(|c| c["id"].as_str() == Some(id))
                    else {
                        return Ok::<_, HttpError>(None);
                    };
                    if !matches!(actual["status"].as_str(), Some("error" | "needs-ffmpeg")) {
                        return Ok(None);
                    }
                    actual["status"] = valor!("downloading");
                    actual["error"] = Value::Null;
                    Ok(Some(texto_js(&actual["name"])))
                })?;
                if let Some(nombre) = nombre {
                    iniciar_descarga(&app, &m, id, &video_id, &nombre);
                    m.confirmar(&app);
                }
                return Ok(Value::Null);
            }
            let resultado = analizar_clip(&app, &m, &mut clip).await;
            let pendiente = match resultado {
                ResultadoAnalisis::Invalido => {
                    clip["status"] = valor!("error");
                    clip["error"] = valor!("Manna no puede reproducir este archivo.");
                    None
                }
                ResultadoAnalisis::Listo => None,
                ResultadoAnalisis::Encolar(p) => Some(p),
            };
            let sigue = m.guardado.cambiar(|g| {
                let Some(actual) = lista_mut(g, "clips")
                    .iter_mut()
                    .find(|c| c["id"].as_str() == Some(id))
                else {
                    return Ok::<_, HttpError>(false);
                };
                for clave in ["kind", "duration", "width", "height", "direct", "status", "error", "original", "poster", "posterAt"] {
                    if let Some(v) = clip.get(clave) {
                        actual[clave] = v.clone();
                    }
                }
                Ok(true)
            })?;
            m.confirmar(&app);
            if sigue {
                if let Some(p) = pendiente {
                    encolar_conversion(&app, &m, p);
                }
            }
            Ok(Value::Null)
        }
    });

    accion(app, &m, "media.subtitlesRemove", |m, app, d| {
        let id = d["id"].as_str().ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
        let viejo = m.guardado.cambiar(|g| {
            let clip = lista_mut(g, "clips")
                .iter_mut()
                .find(|c| c["id"].as_str() == Some(id))
                .ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
            let viejo = clip["subtitles"].as_str().map(String::from);
            clip["subtitles"] = Value::Null;
            clip["subtitlesAt"] = valor!(0);
            Ok(viejo)
        })?;
        if let Some(rel) = viejo {
            borrar_en_medios(&app.datos.join("media"), &rel);
        }
        m.confirmar(app);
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
        let es_presentacion = item.is_some_and(|id| {
            app.servicio::<crate::modulos::presentaciones::Presentaciones>()
                .is_some_and(|p| p.tiene(id))
        });
        m.guardado.cambiar(|g| {
            let existe_item = item.is_some_and(|id| existe_en_datos(g, id) || es_presentacion);
            mover_a_categoria(lista_mut(g, "categories"), item, destino, |_| existe_item)
        })?;
        m.confirmar(app);
        Ok(Value::Null)
    });

    accion(app, &m, "media.order", |m, app, d| {
        let categoria = verdadero(&d["category"]).then(|| d["category"].as_str().unwrap_or(""));
        let ids_pres = app
            .servicio::<crate::modulos::presentaciones::Presentaciones>()
            .map(|p| p.ids())
            .unwrap_or_default();
        m.guardado.cambiar(|g| {
            let existentes: HashSet<String> = g["images"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(g["clips"].as_array().into_iter().flatten())
                .filter_map(|i| i["id"].as_str().map(String::from))
                .collect();
            let mut categorias = g["categories"].as_array().cloned().unwrap_or_default();
            let mut principal = g["mainOrder"].as_array().cloned().unwrap_or_default();
            ordenar_elementos(&mut categorias, &mut principal, categoria, &d["items"], |id| {
                existentes.contains(id) || ids_pres.contains(id)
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

    let m_cierre = m.clone();
    app.al_cerrar(move |_| {
        m_cierre.cerrar();
    });

    // Suscrito antes de lanzar la vigilancia para no perder cambios al arrancar.
    let cambios_estado = app.estado.suscribir();
    tokio::spawn(vigilar(app.clone(), m, cambios_estado));

    Router::new()
        .route("/api/media/images", post(subir_imagen))
        .route("/api/media/images/{id}/thumb", post(subir_miniatura))
        .route("/api/media/clips", post(subir_clip))
        .route("/api/media/clips/{id}/thumb", post(subir_miniatura_clip))
        .route("/api/media/clips/{id}/subtitles", post(subir_subtitulos_clip))
        .route("/api/media/clips/{id}/original", post(informar_original))
        .route("/api/media/youtube/enlaces", post(buscar_enlaces_youtube))
}

// ---- Análisis, conversiones y vigilancia de Contenido/Medios ----

struct ConversionPendiente {
    id: String,
    nombre: String,
    entrada: PathBuf,
    salida_rel: String,
    salida: PathBuf,
    forma: &'static str,
    plan: Plan,
    duracion: Option<f64>,
    ancho: u32,
}

enum ResultadoAnalisis {
    Invalido,
    Listo,
    Encolar(ConversionPendiente),
}

async fn asegurar_miniatura(app: &App, medios: &Medios, clip: &mut Value) -> bool {
    if !es_visual(clip) || verdadero(&clip["poster"]) {
        return false;
    }
    let Some(id) = clip["id"].as_str().filter(|id| id_valido(id)) else {
        return false;
    };
    let rel = format!("miniaturas/{id}.jpg");
    let dir_medios = app.datos.join("media");
    let Some(salida) = ruta_relativa_segura(&dir_medios, &rel) else {
        return false;
    };
    let _ = fs::create_dir_all(dir_medios.join("miniaturas"));
    let fuente = clip["converted"]
        .as_str()
        .filter(|s| !s.is_empty())
        .and_then(|c| ruta_relativa_segura(&dir_medios, c))
        .or_else(|| medios.ruta_entrada_clip(app, clip));
    let Some(fuente) = fuente else {
        return false;
    };
    let en_seg = (duracion_de(clip).unwrap_or(0.0) / 4.0).min(2.0);
    if medios.convertidor.miniatura(app, &fuente, &salida, en_seg).await {
        clip["poster"] = valor!(rel);
        clip["posterAt"] = valor!(ahora_ms());
        true
    } else {
        false
    }
}

async fn analizar_clip(app: &App, medios: &Medios, clip: &mut Value) -> ResultadoAnalisis {
    let Some(entrada) = medios.ruta_entrada_clip(app, clip) else {
        return ResultadoAnalisis::Invalido;
    };
    match medios.convertidor.sondear(app, &entrada).await {
        None => {
            // Sin ffmpeg no se puede mirar dentro: se confía en la extensión.
            let directo = reproduce_tal_cual(&extension_de(clip["file"].as_str().unwrap_or("")));
            clip["direct"] = valor!(directo);
            if directo {
                clip["status"] = valor!("ready");
                clip["error"] = Value::Null;
            } else {
                clip["status"] = valor!("needs-ffmpeg");
                clip["error"] = valor!(ERROR_NECESITA_FFMPEG);
            }
            ResultadoAnalisis::Listo
        }
        Some(None) => ResultadoAnalisis::Invalido,
        Some(Some(info)) => {
            if (clip["kind"] == "audio" && info.audio.is_none())
                || (clip["kind"] == "youtube" && info.video.is_none())
            {
                return ResultadoAnalisis::Invalido;
            }
            if clip["kind"] == "video" && info.video.is_none() {
                clip["kind"] = valor!("audio");
            }
            if let Some(d) = info.duracion {
                clip["duration"] = valor!(d);
            }
            let ancho = info.video.as_ref().map_or(0, |v| v.ancho);
            let alto = info.video.as_ref().map_or(0, |v| v.alto);
            clip["width"] = valor!(ancho);
            clip["height"] = valor!(alto);
            let forma = forma_de(clip);
            let plan = plan_para(&info, forma);
            if plan.accion == AccionPlan::Directo {
                clip["direct"] = valor!(true);
                clip["status"] = valor!("ready");
                clip["error"] = Value::Null;
                asegurar_miniatura(app, medios, clip).await;
                return ResultadoAnalisis::Listo;
            }
            if !puede_original(&info, forma) {
                clip["original"] = valor!("no");
            } else if clip["original"] == "no" {
                clip["original"] = Value::Null;
            }
            asegurar_miniatura(app, medios, clip).await;
            let Some(id) = clip["id"].as_str().filter(|id| id_valido(id)).map(String::from) else {
                return ResultadoAnalisis::Invalido;
            };
            let ext_conv = if es_visual(clip) { ".mp4" } else { ".m4a" };
            let salida_rel = format!("convertidos/{id}{ext_conv}");
            let dir_medios = app.datos.join("media");
            let Some(salida) = ruta_relativa_segura(&dir_medios, &salida_rel) else {
                return ResultadoAnalisis::Invalido;
            };
            let _ = fs::create_dir_all(dir_medios.join("convertidos"));
            clip["direct"] = valor!(false);
            clip["status"] = valor!("converting");
            clip["error"] = Value::Null;
            ResultadoAnalisis::Encolar(ConversionPendiente {
                id,
                nombre: texto_js(&clip["name"]),
                entrada,
                salida_rel,
                salida,
                forma,
                plan,
                duracion: duracion_de(clip),
                ancho,
            })
        }
    }
}

fn encolar_conversion(app: &App, medios: &Arc<Medios>, pend: ConversionPendiente) {
    let app_fin = app.clone();
    let medios_fin = medios.clone();
    let id = pend.id.clone();
    let salida_rel = pend.salida_rel;
    medios.convertidor.encolar(
        app,
        TareaConversion {
            id: pend.id,
            nombre: pend.nombre,
            entrada: pend.entrada,
            salida: pend.salida,
            forma: pend.forma,
            plan: pend.plan,
            duracion: pend.duracion,
            ancho: pend.ancho,
            callada: false,
            al_terminar: Box::new(move |res| {
                tokio::spawn(async move {
                    let Some(mut clip) = medios_fin.buscar_clip(&id) else {
                        borrar_en_medios(&app_fin.datos.join("media"), &salida_rel);
                        return;
                    };
                    if res.ok {
                        clip["converted"] = valor!(salida_rel);
                        clip["status"] = valor!("ready");
                        clip["error"] = Value::Null;
                        let poster_nuevo = asegurar_miniatura(&app_fin, &medios_fin, &mut clip).await;
                        let huerfanos = medios_fin.guardado.cambiar(|g| {
                            if let Some(actual) = lista_mut(g, "clips")
                                .iter_mut()
                                .find(|c| c["id"].as_str() == Some(id.as_str()))
                            {
                                actual["converted"] = clip["converted"].clone();
                                actual["status"] = valor!("ready");
                                actual["error"] = Value::Null;
                                if poster_nuevo {
                                    actual["poster"] = clip["poster"].clone();
                                    actual["posterAt"] = clip["posterAt"].clone();
                                }
                                return Ok::<_, HttpError>(Vec::new());
                            }
                            let mut borrar = Vec::new();
                            if let Some(rel) = clip["converted"].as_str() {
                                borrar.push(rel.to_string());
                            }
                            if poster_nuevo {
                                if let Some(rel) = clip["poster"].as_str() {
                                    borrar.push(rel.to_string());
                                }
                            }
                            Ok(borrar)
                        });
                        if let Ok(lista) = huerfanos {
                            let dir_medios = app_fin.datos.join("media");
                            for rel in lista {
                                borrar_en_medios(&dir_medios, &rel);
                            }
                        }
                    } else if !res.cancelada {
                        let _ = medios_fin.guardado.cambiar(|g| {
                            if let Some(actual) = lista_mut(g, "clips")
                                .iter_mut()
                                .find(|c| c["id"].as_str() == Some(id.as_str()))
                            {
                                actual["status"] = valor!("error");
                                actual["error"] = valor!("No se pudo convertir este archivo. Puede estar dañado o tener un formato poco común.");
                            }
                            Ok::<_, HttpError>(())
                        });
                    }
                    medios_fin.confirmar(&app_fin);
                });
            }),
        },
    );
}

fn subtitulos_hermanos(dir_carpeta: &Ruta, dir_medios: &Ruta, clip: &mut Value) -> bool {
    let Some(nombre) = clip["file"].as_str().filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(id) = clip["id"].as_str().filter(|id| id_valido(id)) else {
        return false;
    };
    let base = quitar_extension(nombre);
    for ext in SUBTITULO_EXTENSIONES {
        let candidato = format!("{base}{ext}");
        let Some(origen) = ruta_archivo_carpeta(dir_carpeta, &candidato) else {
            continue;
        };
        let Ok(meta) = fs::metadata(&origen) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mod_ms = modificado_ms(&meta);
        if verdadero(&clip["subtitles"]) && marca_ms(&clip["subtitlesAt"]) >= mod_ms {
            return false;
        }
        if meta.len() > LIMITE_SUBTITULO as u64 {
            return false;
        }
        let Ok(texto) = fs::read_to_string(&origen) else {
            return false;
        };
        let vtt = a_vtt(&texto);
        if !vtt.contains("-->") {
            return false;
        }
        let rel = format!("subtitulos/{id}.vtt");
        let Some(destino) = ruta_relativa_segura(dir_medios, &rel) else {
            return false;
        };
        let _ = fs::create_dir_all(dir_medios.join("subtitulos"));
        if fs::write(&destino, vtt).is_ok() {
            clip["subtitles"] = valor!(rel);
            clip["subtitlesAt"] = valor!(mod_ms);
            return true;
        }
        return false;
    }
    false
}

struct ArchivoCarpeta {
    nombre: String,
    tamano: u64,
    modificado: u64,
    kind: &'static str,
}

fn listar_carpeta_medios(dir: &Ruta) -> Vec<ArchivoCarpeta> {
    let mut nombres: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name().to_string_lossy().into_owned();
            (!nombre.starts_with('.') && tipo_clip(&nombre).is_some()).then_some(nombre)
        })
        .collect();
    nombres.sort();
    nombres
        .into_iter()
        .filter_map(|nombre| {
            let kind = tipo_clip(&nombre)?;
            let ruta = ruta_archivo_carpeta(dir, &nombre)?;
            let meta = fs::metadata(&ruta).ok()?;
            meta.is_file().then(|| ArchivoCarpeta {
                nombre,
                tamano: meta.len(),
                modificado: modificado_ms(&meta),
                kind,
            })
        })
        .collect()
}

async fn escanear(app: &App, medios: &Arc<Medios>) {
    let dir_carpeta = app.contenido.borrow().medios.clone();
    let dir_medios = app.datos.join("media");
    let _ = fs::create_dir_all(&dir_carpeta);
    let archivos = listar_carpeta_medios(&dir_carpeta);
    let mut presentes = HashSet::with_capacity(archivos.len());
    let mut pendientes: Vec<ConversionPendiente> = Vec::new();

    for archivo in archivos {
        if medios.cerrado.load(SeqCst) {
            return;
        }
        let id = id_archivo_carpeta(&archivo.nombre);
        presentes.insert(id.clone());
        let existente = medios.buscar_clip(&id);
        let igual = existente.as_ref().is_some_and(|c| {
            marca_ms(&c["bytes"]) == archivo.tamano && marca_ms(&c["modified"]) == archivo.modificado
        });
        let mut clip = if igual {
            match existente {
                Some(c) => c,
                None => continue,
            }
        } else {
            let mut c = match existente {
                Some(mut viejo) => {
                    medios.convertidor.cancelar(&id);
                    for rel in archivos_derivados_clip(&viejo) {
                        borrar_en_medios(&dir_medios, &rel);
                    }
                    viejo["converted"] = Value::Null;
                    viejo["poster"] = Value::Null;
                    viejo["subtitles"] = Value::Null;
                    viejo["tracks"] = valor!([]);
                    viejo["original"] = Value::Null;
                    viejo["originalBy"] = Value::Null;
                    viejo
                }
                None => valor!({
                    "id": id,
                    "kind": archivo.kind,
                    "name": nombre_desde_archivo(&archivo.nombre),
                    "source": "folder",
                    "file": archivo.nombre,
                    "added": archivo.modificado,
                    "width": 0,
                    "height": 0,
                    "status": "ready",
                    "direct": false,
                    "converted": null,
                    "poster": null,
                    "subtitles": null,
                    "error": null,
                }),
            };
            c["bytes"] = valor!(archivo.tamano);
            c["modified"] = valor!(archivo.modificado);
            c["duration"] = Value::Null;
            match analizar_clip(app, medios, &mut c).await {
                ResultadoAnalisis::Invalido => {
                    c["status"] = valor!("error");
                    c["error"] = valor!("Manna no puede reproducir este archivo.");
                }
                ResultadoAnalisis::Listo => {}
                ResultadoAnalisis::Encolar(p) => pendientes.push(p),
            }
            c
        };
        let sub_cambio = clip["kind"] == "video" && subtitulos_hermanos(&dir_carpeta, &dir_medios, &mut clip);
        if !igual || sub_cambio {
            let _ = medios.guardado.cambiar(|g| {
                let lista = lista_mut(g, "clips");
                if let Some(actual) = lista.iter_mut().find(|c| c["id"].as_str() == Some(id.as_str())) {
                    *actual = clip;
                } else {
                    lista.push(clip);
                }
                Ok::<_, HttpError>(())
            });
        }
    }

    // Los archivos que salieron de Contenido/Medios pierden sus derivados y salen de la lista.
    let desaparecidos: Vec<(String, Vec<String>)> = medios.guardado.con(|g| {
        g["clips"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["source"] == "folder" && c["id"].as_str().is_some_and(|id| !presentes.contains(id)))
            .map(|c| (texto_js(&c["id"]), archivos_derivados_clip(c)))
            .collect()
    });
    if !desaparecidos.is_empty() {
        for (id, archivos) in &desaparecidos {
            medios.convertidor.cancelar(id);
            for rel in archivos {
                borrar_en_medios(&dir_medios, rel);
            }
        }
        let _ = medios.guardado.cambiar(|g| {
            lista_mut(g, "clips").retain(|c| {
                c["source"] != "folder" || c["id"].as_str().is_some_and(|id| presentes.contains(id))
            });
            Ok::<_, HttpError>(())
        });
    }

    medios.confirmar(app);
    for p in pendientes {
        encolar_conversion(app, medios, p);
    }
}

/// Retoma conversiones pendientes al arrancar o cuando se instala ffmpeg, y escanea `Contenido/Medios`.
async fn retomar(app: &App, medios: &Arc<Medios>) {
    let dir_medios = app.datos.join("media");
    let _ = medios.guardado.cambiar(|g| {
        lista_mut(g, "clips").retain(|clip| {
            clip["source"] == "folder"
                || verdadero(&clip["atChurch"])
                || (clip["source"] == "youtube" && clip["status"] != "ready")
                || clip["file"]
                    .as_str()
                    .and_then(|f| ruta_relativa_segura(&dir_medios, f))
                    .is_some_and(|p| p.is_file())
        });
        Ok::<_, HttpError>(())
    });

    let copia: Vec<Value> = medios
        .guardado
        .con(|g| g["clips"].as_array().cloned().unwrap_or_default());
    let tiene_ffmpeg = app.programas.tiene("ffmpeg");
    let mut pendientes: Vec<ConversionPendiente> = Vec::new();

    for mut clip in copia {
        if medios.cerrado.load(SeqCst) {
            return;
        }
        let Some(id) = clip["id"].as_str().map(String::from) else {
            continue;
        };
        if clip["status"] == "downloading" && !medios.descargador.ocupado(&id) {
            let _ = medios.guardado.cambiar(|g| {
                if let Some(c) = lista_mut(g, "clips").iter_mut().find(|c| c["id"].as_str() == Some(id.as_str())) {
                    c["status"] = valor!("error");
                    c["error"] = valor!(ERROR_INTERRUMPIDA);
                }
                Ok::<_, HttpError>(())
            });
            continue;
        }
        let perdida = clip["status"] == "ready"
            && clip["converted"]
                .as_str()
                .filter(|s| !s.is_empty())
                .is_some_and(|c| ruta_relativa_segura(&dir_medios, c).is_none_or(|p| !p.is_file()));
        let esperando = clip["status"] == "needs-ffmpeg" && tiene_ffmpeg;
        let a_medias = clip["status"] == "converting" && !medios.convertidor.ocupado(&id);
        if a_medias || perdida || esperando {
            if perdida {
                clip["converted"] = Value::Null;
            }
            match analizar_clip(app, medios, &mut clip).await {
                ResultadoAnalisis::Invalido => {
                    clip["status"] = valor!("error");
                    clip["error"] = valor!("Manna no puede reproducir este archivo.");
                }
                ResultadoAnalisis::Listo => {}
                ResultadoAnalisis::Encolar(p) => pendientes.push(p),
            }
            let _ = medios.guardado.cambiar(|g| {
                if let Some(c) = lista_mut(g, "clips").iter_mut().find(|c| c["id"].as_str() == Some(id.as_str())) {
                    *c = clip;
                }
                Ok::<_, HttpError>(())
            });
        } else if clip["status"] == "ready" && asegurar_miniatura(app, medios, &mut clip).await {
            let _ = medios.guardado.cambiar(|g| {
                if let Some(c) = lista_mut(g, "clips").iter_mut().find(|c| c["id"].as_str() == Some(id.as_str())) {
                    c["poster"] = clip["poster"].clone();
                    c["posterAt"] = clip["posterAt"].clone();
                }
                Ok::<_, HttpError>(())
            });
        }
    }

    medios.confirmar(app);
    for p in pendientes {
        encolar_conversion(app, medios, p);
    }
    escanear(app, medios).await;
}

type FirmaArchivo = (String, u64, Option<SystemTime>);

fn firma_carpeta(dir: &Ruta) -> Vec<FirmaArchivo> {
    let mut lista: Vec<FirmaArchivo> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok()))
        })
        .collect();
    lista.sort();
    lista
}

async fn vigilar(
    app: App,
    medios: Arc<Medios>,
    mut cambios_estado: broadcast::Receiver<Arc<crate::estado::Cambio>>,
) {
    // Espera al escaneo inicial para no clasificar archivos sin saber si hay ffmpeg.
    app.programas.esperar_escaneo_inicial().await;
    if medios.cerrado.load(SeqCst) {
        return;
    }
    let mut tenia_ffmpeg = app.programas.tiene("ffmpeg");
    medios
        .convertidor
        .ceder(esta_sonando(&app.estado.leer("projection"), &app.estado.leer("live")));
    retomar(&app, &medios).await;
    let mut contenido = app.contenido.subscribe();
    let mut antes = firma_carpeta(&app.contenido.borrow().medios);
    medios.vistas_previas.revisar_pronto(&app, &medios);

    let mut tic = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            cambio = contenido.changed() => {
                if cambio.is_err() || medios.cerrado.load(SeqCst) {
                    return;
                }
                let dir = contenido.borrow_and_update().medios.clone();
                escanear(&app, &medios).await;
                antes = firma_carpeta(&dir);
            }
            aviso = cambios_estado.recv() => {
                let (ceder, revisar_tools, revisar_previas) = match aviso {
                    Ok(c) => (
                        c.ns == "live" || c.ns == "projection",
                        c.ns == "tools",
                        c.ns == "order" || c.ns == "projection" || c.ns == "tools",
                    ),
                    Err(broadcast::error::RecvError::Lagged(_)) => (true, true, true),
                    Err(broadcast::error::RecvError::Closed) => return,
                };
                if ceder {
                    medios
                        .convertidor
                        .ceder(esta_sonando(&app.estado.leer("projection"), &app.estado.leer("live")));
                }
                if revisar_tools {
                    let tiene = app.programas.tiene("ffmpeg");
                    if tiene != tenia_ffmpeg {
                        tenia_ffmpeg = tiene;
                        if tenia_ffmpeg {
                            retomar(&app, &medios).await;
                        }
                    }
                }
                if revisar_previas {
                    medios.vistas_previas.revisar_pronto(&app, &medios);
                }
            }
            _ = tic.tick() => {
                if medios.cerrado.load(SeqCst) {
                    return;
                }
                let dir = app.contenido.borrow().medios.clone();
                let ahora = firma_carpeta(&dir);
                if ahora != antes {
                    antes = ahora;
                    escanear(&app, &medios).await;
                }
            }
        }
    }
}

// ---- Rutas HTTP ----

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

/// Guarda una subida grande directo a disco sin cargarla en memoria (videos de hasta 8 GB).
async fn guardar_cuerpo_en_medios(
    req: Request,
    dir_medios: &Ruta,
    rel: &str,
    limite: u64,
) -> Result<u64, HttpError> {
    let destino = ruta_relativa_segura(dir_medios, rel)
        .ok_or_else(|| HttpError::new(400, "Ruta de archivo no válida."))?;
    let largo = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if largo.is_some_and(|l| l > limite) {
        return Err(HttpError::new(413, "El archivo o la petición es demasiado grande."));
    }
    let padre = destino.parent().ok_or_else(|| HttpError::interno("sin carpeta padre"))?;
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    tokio::fs::create_dir_all(padre).await.map_err(HttpError::interno)?;
    let mut archivo = tokio::fs::File::create(&parcial).await.map_err(HttpError::interno)?;
    let mut flujo = req.into_body().into_data_stream();
    let mut tamano = 0u64;
    while let Some(trozo) = flujo.next().await {
        let trozo = match trozo {
            Ok(t) => t,
            Err(_) => {
                drop(archivo);
                let _ = tokio::fs::remove_file(&parcial).await;
                return Err(HttpError::new(400, "La subida se interrumpió."));
            }
        };
        tamano = tamano.saturating_add(trozo.len() as u64);
        if tamano > limite {
            drop(archivo);
            let _ = tokio::fs::remove_file(&parcial).await;
            return Err(HttpError::new(413, "El archivo o la petición es demasiado grande."));
        }
        if let Err(e) = archivo.write_all(&trozo).await {
            drop(archivo);
            let _ = tokio::fs::remove_file(&parcial).await;
            return Err(HttpError::interno(e));
        }
    }
    if let Err(e) = archivo.flush().await {
        drop(archivo);
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    drop(archivo);
    if tamano == 0 {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    if let Err(e) = tokio::fs::rename(&parcial, &destino).await {
        let _ = tokio::fs::remove_file(&parcial).await;
        return Err(HttpError::interno(e));
    }
    Ok(tamano)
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
    guardar_imagen(&app, &cuerpo, formato, ancho, alto, nombre_param).await.map(json)
}

/// Lo que hace una subida de imagen ya reconocida: el archivo en `data/media/imagenes/` y su ficha.
async fn guardar_imagen(app: &App, cuerpo: &[u8], formato: &str, ancho: u32, alto: u32, nombre: Option<String>) -> Result<Value, HttpError> {
    let id = azar_hex(6);
    let archivo = format!("{CARPETA_IMAGENES}/{id}{}", extension(formato));
    let dir_medios = app.datos.join("media");
    escribir_en_medios(&dir_medios, &archivo, cuerpo).await?;
    let limpio = limpiar_nombre(&nombre.map_or(Value::Null, Value::String), 80);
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
    let medios = servicio(app)?;
    medios.guardado.cambiar(|d| {
        lista_mut(d, "images").push(ficha.clone());
        Ok::<_, HttpError>(())
    })?;
    medios.confirmar(app);
    Ok(vista_imagen(&ficha))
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

async fn subir_clip(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    let ext_param = parametro(req.uri().query(), "ext").unwrap_or_default();
    let Some((ext, kind)) = validar_extension_subida(&ext_param) else {
        return Err(HttpError::new(415, ERROR_EXT_NO_RECONOCIDA));
    };
    let nombre_param = parametro(req.uri().query(), "name");
    let duracion_param = parametro(req.uri().query(), "duration")
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0 && *d < MAX_DURACION)
        .map(|d| (d * 1000.0).round() / 1000.0);

    let id = azar_hex(6);
    let archivo = format!("{}/{id}{ext}", carpeta_clip(kind));
    let limite = if kind == "audio" { LIMITE_AUDIO } else { LIMITE_VIDEO };
    let dir_medios = app.datos.join("media");
    let bytes = guardar_cuerpo_en_medios(req, &dir_medios, &archivo, limite).await?;
    guardar_clip(&app, id, archivo, kind, bytes, nombre_param, duracion_param).await.map(json)
}

/// Lo que hace una subida de video o audio ya escrita en `data/media/`: mirarlo por dentro, su ficha y, si hace falta,
/// su conversión. Si no es lo que dice ser, se borra.
async fn guardar_clip(app: &App, id: String, archivo: String, kind: &str, bytes: u64, nombre_param: Option<String>, duracion_param: Option<f64>) -> Result<Value, HttpError> {
    let dir_medios = app.datos.join("media");
    let limpio = limpiar_nombre(&nombre_param.map_or(Value::Null, Value::String), 80);
    let nombre = if limpio.is_empty() { etiqueta_clip(kind).into() } else { limpio };
    let mut clip = valor!({
        "id": id,
        "kind": kind,
        "name": nombre,
        "source": "upload",
        "file": archivo,
        "bytes": bytes,
        "added": ahora_ms(),
        "duration": duracion_param,
        "width": 0,
        "height": 0,
        "status": "ready",
        "direct": false,
        "converted": null,
        "poster": null,
        "subtitles": null,
        "error": null,
    });

    let medios = servicio(app)?;
    let pendiente = match analizar_clip(app, &medios, &mut clip).await {
        ResultadoAnalisis::Invalido => {
            borrar_en_medios(&dir_medios, &archivo);
            let msg = if kind == "video" {
                "Ese archivo no contiene un video que Manna pueda reproducir."
            } else {
                "Ese archivo no contiene sonido que Manna pueda reproducir."
            };
            return Err(HttpError::new(415, msg));
        }
        ResultadoAnalisis::Listo => None,
        ResultadoAnalisis::Encolar(p) => Some(p),
    };
    medios.guardado.cambiar(|d| {
        lista_mut(d, "clips").push(clip.clone());
        Ok::<_, HttpError>(())
    })?;
    medios.confirmar(app);
    // Se encola después de guardar la ficha para que `al_terminar` siempre la encuentre.
    if let Some(p) = pendiente {
        encolar_conversion(app, &medios, p);
    }
    Ok(vista_clip(&clip))
}

/// Abre para leer un archivo ya resuelto, comprobando que sea de verdad el que se resolvió: un archivo normal y no un
/// enlace puesto en su lugar entre resolverlo y abrirlo (compara el abierto con lo que hay ahora en esa ruta).
pub fn abrir_validado(ruta: &Ruta) -> std::io::Result<fs::File> {
    // Antes de abrir: abrir una tubería se queda esperando, y abrir un enlace toca (y en Windows descarga) lo que apunta.
    let ahora = fs::symlink_metadata(ruta)?;
    if !ahora.is_file() {
        return Err(std::io::Error::other("no es un archivo normal"));
    }
    let archivo = fs::File::open(ruta)?;
    let abierto = archivo.metadata()?;
    if !abierto.is_file() || !es_el_mismo(&ahora, &abierto) {
        return Err(std::io::Error::other("el archivo cambió mientras se abría"));
    }
    Ok(archivo)
}

#[cfg(unix)]
fn es_el_mismo(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}

// shortcut: en Windows no hay identificador de archivo sin código inseguro; el tamaño y la fecha, más no ser un enlace, bastan.
#[cfg(not(unix))]
fn es_el_mismo(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

/// Lee de `origen` hasta `limite` bytes; si hay más (el archivo creció después de medirlo), 413.
pub fn leer_hasta(origen: impl std::io::Read, limite: u64) -> Result<Vec<u8>, HttpError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    origen.take(limite + 1).read_to_end(&mut bytes).map_err(HttpError::interno)?;
    if bytes.len() as u64 > limite {
        return Err(HttpError::new(413, MUY_GRANDE));
    }
    Ok(bytes)
}

/// Copia `origen` a `destino` por un `.parcial`, hasta `limite` bytes (413 si hay más); el `.parcial` no queda nunca, ni
/// con error. Devuelve cuántos bytes copió.
pub async fn copiar_acotado(origen: fs::File, destino: &Ruta, limite: u64) -> Result<u64, HttpError> {
    use tokio::io::AsyncReadExt;
    let parcial = destino.with_extension("parcial");
    tokio::fs::create_dir_all(destino.parent().ok_or_else(|| HttpError::interno("sin carpeta padre"))?).await.map_err(HttpError::interno)?;
    let copiado = async {
        let mut salida = tokio::fs::File::create(&parcial).await.map_err(HttpError::interno)?;
        let copiados = tokio::io::copy(&mut tokio::fs::File::from_std(origen).take(limite + 1), &mut salida).await.map_err(HttpError::interno)?;
        if copiados > limite {
            return Err(HttpError::new(413, MUY_GRANDE));
        }
        salida.flush().await.map_err(HttpError::interno)?;
        // Se cierra antes de renombrar: en Windows no se renombra lo que sigue abierto.
        drop(salida);
        tokio::fs::rename(&parcial, destino).await.map_err(HttpError::interno)?;
        Ok(copiados)
    }
    .await;
    if copiado.is_err() {
        let _ = tokio::fs::remove_file(&parcial).await;
    }
    copiado
}

/// Lleva a Medios un archivo de este equipo (una descarga del navegador) por el mismo camino que una subida: se reconoce
/// por su contenido, nunca por su nombre, y se copia; el original no se toca.
pub async fn importar(app: &App, ruta: &Ruta, nombre: &str) -> Result<Value, HttpError> {
    enum Leido {
        Imagen { cuerpo: Vec<u8>, formato: &'static str, ancho: u32, alto: u32 },
        Clip { archivo: fs::File, ext: &'static str, kind: &'static str },
    }
    // Se abre una sola vez y todo sale de ese archivo abierto: lo que se mira es lo que se copia, y si crece, el tope lo corta.
    let ruta_abre = ruta.to_path_buf();
    let leido = tokio::task::spawn_blocking(move || -> Result<Leido, HttpError> {
        use std::io::{Read, Seek};
        let mut archivo = abrir_validado(&ruta_abre).map_err(|_| HttpError::new(404, "Ese archivo ya no está."))?;
        let mut cabecera = Vec::new();
        // 1 MB como en una subida: las fotos de cámara llevan metadatos grandes antes de sus medidas.
        (&archivo).take(1 << 20).read_to_end(&mut cabecera).map_err(HttpError::interno)?;
        (&archivo).rewind().map_err(HttpError::interno)?;
        if let Some((formato, ancho, alto)) = info_imagen(&cabecera) {
            let cuerpo = leer_hasta(&mut archivo, LIMITE_IMAGEN as u64)?;
            return Ok(Leido::Imagen { cuerpo, formato, ancho, alto });
        }
        let Some((ext, kind)) = clips::reconocer(&cabecera) else {
            return Err(HttpError::new(415, "Ese archivo no es una imagen, un video ni un audio que Manna conozca."));
        };
        Ok(Leido::Clip { archivo, ext, kind })
    })
    .await
    .map_err(HttpError::interno)??;
    let nombre = Some(quitar_extension(nombre).to_string());
    match leido {
        Leido::Imagen { cuerpo, formato, ancho, alto } => guardar_imagen(app, &cuerpo, formato, ancho, alto, nombre).await,
        Leido::Clip { archivo, ext, kind } => {
            let id = azar_hex(6);
            let rel = format!("{}/{id}{ext}", carpeta_clip(kind));
            let destino = ruta_relativa_segura(&app.datos.join("media"), &rel).ok_or_else(|| HttpError::new(400, "Ruta de archivo no válida."))?;
            let bytes = copiar_acotado(archivo, &destino, if kind == "audio" { LIMITE_AUDIO } else { LIMITE_VIDEO }).await?;
            guardar_clip(app, id, rel, kind, bytes, nombre, None).await
        }
    }
}

async fn subir_miniatura_clip(
    State(app): State<App>,
    ctx: Ctx,
    Path(id): Path<String>,
    req: Request,
) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    if !id_valido(&id) {
        return Err(HttpError::new(404, NO_EXISTE_CLIP));
    }
    let medios = servicio(&app)?;
    let clip = medios.buscar_clip(&id).ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
    if verdadero(&clip["poster"]) {
        return Ok(json(vista_clip(&clip)));
    }
    let cuerpo = leer(req, LIMITE_MINIATURA).await?;
    if cuerpo.is_empty() {
        return Err(HttpError::new(400, "El archivo está vacío."));
    }
    if !matches!(info_imagen(&cuerpo[..cuerpo.len().min(1 << 20)]), Some(("jpeg", ..))) {
        return Err(HttpError::new(415, "La miniatura debe ser un JPG."));
    }
    let archivo = format!("miniaturas/{id}.jpg");
    let dir_medios = app.datos.join("media");
    escribir_en_medios(&dir_medios, &archivo, &cuerpo).await?;
    let actualizado = medios.guardado.cambiar(|d| {
        let clip = lista_mut(d, "clips")
            .iter_mut()
            .find(|c| c["id"].as_str() == Some(id.as_str()))
            .ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
        clip["poster"] = valor!(archivo);
        clip["posterAt"] = valor!(ahora_ms());
        Ok(clip.clone())
    });
    let clip = match actualizado {
        Ok(c) => c,
        Err(err) => {
            borrar_en_medios(&dir_medios, &archivo);
            return Err(err);
        }
    };
    medios.confirmar(&app);
    Ok(json(vista_clip(&clip)))
}

async fn subir_subtitulos_clip(
    State(app): State<App>,
    ctx: Ctx,
    Path(id): Path<String>,
    req: Request,
) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    if !id_valido(&id) {
        return Err(HttpError::new(404, NO_EXISTE_CLIP));
    }
    let medios = servicio(&app)?;
    let clip = medios.buscar_clip(&id).ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
    if !es_visual(&clip) {
        return Err(HttpError::new(400, ERROR_SUBTITULOS_SOLO_VIDEO));
    }
    let cuerpo = leer(req, LIMITE_SUBTITULO).await?;
    let texto = String::from_utf8_lossy(&cuerpo);
    let vtt = a_vtt(&texto);
    if !vtt.contains("-->") {
        return Err(HttpError::new(415, ERROR_SUBTITULOS_FORMATO));
    }
    let archivo = format!("subtitulos/{id}.vtt");
    let dir_medios = app.datos.join("media");
    escribir_en_medios(&dir_medios, &archivo, vtt.as_bytes()).await?;
    let actualizado = medios.guardado.cambiar(|d| {
        let clip = lista_mut(d, "clips")
            .iter_mut()
            .find(|c| c["id"].as_str() == Some(id.as_str()))
            .ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
        clip["subtitles"] = valor!(archivo);
        clip["subtitlesAt"] = valor!(ahora_ms());
        Ok(clip.clone())
    });
    let clip = match actualizado {
        Ok(c) => c,
        Err(err) => {
            borrar_en_medios(&dir_medios, &archivo);
            return Err(err);
        }
    };
    medios.confirmar(&app);
    Ok(json(vista_clip(&clip)))
}

// ---- YouTube ----

fn necesita_herramientas_youtube(app: &App) -> Result<(), HttpError> {
    for herramienta in ["yt-dlp", "ffmpeg"] {
        if !app.programas.tiene(herramienta) {
            return Err(HttpError::new(
                409,
                format!("Falta {herramienta} en el equipo principal: hace falta para descargar de YouTube. Se instala desde Ajustes, en «Programas del equipo principal»."),
            ));
        }
    }
    Ok(())
}

fn ficha_youtube(id: &str, video_id: &str) -> Value {
    valor!({
        "id": id,
        "kind": "youtube",
        "name": "Video de YouTube",
        "source": "youtube",
        "videoId": video_id,
        "file": format!("youtube/{id}.mp4"),
        "bytes": 0,
        "added": ahora_ms(),
        "duration": null,
        "width": 0,
        "height": 0,
        "status": "downloading",
        "direct": false,
        "converted": null,
        "poster": null,
        "subtitles": null,
        "tracks": [],
        "error": null,
    })
}

fn agregar_youtube(app: &App, medios: &Arc<Medios>, enlace: &str) -> Result<Value, HttpError> {
    let video_id = youtube_id(enlace).ok_or_else(|| HttpError::new(400, ERROR_ENLACE_INVALIDO))?;
    if let Some(ya) = medios.buscar_por_video(&video_id) {
        return Ok(valor!({ "id": ya["id"], "already": true }));
    }
    necesita_herramientas_youtube(app)?;
    let (id, ya_estaba) = medios.guardado.cambiar(|g| {
        let lista = lista_mut(g, "clips");
        if let Some(ya) = lista.iter().find(|c| c["videoId"].as_str() == Some(video_id.as_str())) {
            return Ok::<_, HttpError>((texto_js(&ya["id"]), true));
        }
        let id = azar_hex(6);
        lista.push(ficha_youtube(&id, &video_id));
        Ok((id, false))
    })?;
    if !ya_estaba {
        iniciar_descarga(app, medios, &id, &video_id, "Video de YouTube");
        medios.confirmar(app);
    }
    Ok(valor!({ "id": id, "already": ya_estaba }))
}

fn agregar_muchos_youtube(app: &App, medios: &Arc<Medios>, valor_ids: &Value) -> Result<Value, HttpError> {
    let lista = valor_ids
        .as_array()
        .filter(|l| !l.is_empty() && l.len() <= MUCHOS_YOUTUBE)
        .ok_or_else(|| HttpError::new(400, ERROR_MUCHOS_INVALIDO))?;
    let mut unicos: Vec<String> = Vec::with_capacity(lista.len());
    let mut vistos: HashSet<String> = HashSet::with_capacity(lista.len());
    for v in lista {
        let Some(vid) = v.as_str().filter(|s| id_video_valido(s)) else {
            return Err(HttpError::new(400, ERROR_MUCHOS_INVALIDO));
        };
        if vistos.insert(vid.to_string()) {
            unicos.push(vid.to_string());
        }
    }
    necesita_herramientas_youtube(app)?;
    let nuevos = medios.guardado.cambiar(|g| {
        let clips = lista_mut(g, "clips");
        let mut creados: Vec<(String, String)> = Vec::new();
        for video_id in unicos {
            if clips.iter().any(|c| c["videoId"].as_str() == Some(video_id.as_str())) {
                continue;
            }
            let id = azar_hex(6);
            clips.push(ficha_youtube(&id, &video_id));
            creados.push((id, video_id));
        }
        Ok::<_, HttpError>(creados)
    })?;
    let ids: Vec<String> = nuevos.iter().map(|(id, _)| id.clone()).collect();
    for (id, video_id) in &nuevos {
        iniciar_descarga(app, medios, id, video_id, "Video de YouTube");
    }
    medios.confirmar(app);
    Ok(valor!({ "ids": ids }))
}

async fn buscar_enlaces_youtube(State(app): State<App>, ctx: Ctx, req: Request) -> Result<Response, HttpError> {
    ctx.exigir(Some("media.edit"))?;
    let cuerpo = leer(req, LIMITE_ENLACES_BYTES).await?;
    let texto = String::from_utf8_lossy(&cuerpo);
    let (encontrados, saltados) = youtube_enlaces(&texto);
    let mas = encontrados.len().saturating_sub(MUCHOS_YOUTUBE);
    let medios = servicio(&app)?;
    let items: Vec<Value> = encontrados
        .into_iter()
        .take(MUCHOS_YOUTUBE)
        .map(|f| {
            let ya = medios
                .buscar_por_video(&f.video_id)
                .map(|c| valor!({ "id": c["id"], "name": c["name"] }));
            valor!({
                "videoId": f.video_id,
                "link": f.enlace,
                "label": f.etiqueta,
                "times": f.veces,
                "already": ya,
            })
        })
        .collect();
    let skipped: Vec<Value> = saltados
        .into_iter()
        .map(|s| valor!({ "link": s.enlace, "why": s.motivo }))
        .collect();
    Ok(json(valor!({ "items": items, "more": mas, "skipped": skipped })))
}

fn borrar_carpeta_temp(dir: &Ruta) {
    for intento in 0..3 {
        match fs::remove_dir_all(dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) if intento < 2 => std::thread::sleep(Duration::from_millis(150)),
            Err(_) => return,
        }
    }
}

fn mover_a_medios(origen: &Ruta, dir_medios: &Ruta, rel: &str) -> std::io::Result<()> {
    let destino = ruta_relativa_segura(dir_medios, rel)
        .ok_or_else(|| std::io::Error::other("ruta de destino no válida"))?;
    let padre = destino
        .parent()
        .ok_or_else(|| std::io::Error::other("sin carpeta padre"))?;
    fs::create_dir_all(padre)?;
    for intento in 0..3 {
        match fs::rename(origen, &destino) {
            Ok(()) => return Ok(()),
            Err(_) if intento < 2 => std::thread::sleep(Duration::from_millis(150)),
            Err(_) => break,
        }
    }
    // Respaldo atómico si el archivo temporal está en otro volumen.
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    if let Err(e) = fs::copy(origen, &parcial) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    if let Err(e) = fs::rename(&parcial, &destino) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    let _ = fs::remove_file(origen);
    Ok(())
}

fn escribir_texto_en_medios(dir_medios: &Ruta, rel: &str, contenido: &str) -> std::io::Result<()> {
    let destino = ruta_relativa_segura(dir_medios, rel)
        .ok_or_else(|| std::io::Error::other("ruta de destino no válida"))?;
    let padre = destino
        .parent()
        .ok_or_else(|| std::io::Error::other("sin carpeta padre"))?;
    fs::create_dir_all(padre)?;
    let mut nombre_parcial = destino.as_os_str().to_os_string();
    nombre_parcial.push(".parcial");
    let parcial = PathBuf::from(nombre_parcial);
    fs::write(&parcial, contenido)?;
    if let Err(e) = fs::rename(&parcial, &destino) {
        let _ = fs::remove_file(&parcial);
        return Err(e);
    }
    Ok(())
}

struct ArchivosDescargados {
    bytes: u64,
    poster: Option<String>,
    tracks: Vec<Value>,
    colocados: Vec<String>,
}

fn colocar_descarga(dir_temp: &Ruta, dir_medios: &Ruta, id: &str, archivo_rel: &str) -> Result<ArchivosDescargados, Vec<String>> {
    let mut colocados = Vec::new();
    let video_temp = dir_temp.join("video.mp4");
    if mover_a_medios(&video_temp, dir_medios, archivo_rel).is_err() {
        return Err(colocados);
    }
    colocados.push(archivo_rel.to_string());
    let bytes = ruta_relativa_segura(dir_medios, archivo_rel)
        .and_then(|p| fs::metadata(p).ok())
        .map_or(0, |m| m.len());

    let mut poster = None;
    let imagen_temp = dir_temp.join("video.jpg");
    if imagen_temp.is_file() {
        let rel = format!("miniaturas/{id}.jpg");
        if mover_a_medios(&imagen_temp, dir_medios, &rel).is_ok() {
            colocados.push(rel.clone());
            poster = Some(rel);
        }
    }

    let mut tracks = Vec::new();
    for (lang, label, ruta_sub) in buscar_subtitulos(dir_temp) {
        let Ok(crudo) = fs::read(&ruta_sub) else {
            continue;
        };
        let texto = String::from_utf8_lossy(&crudo);
        let limpio = limpiar_vtt(&texto);
        let rel = format!("subtitulos/{id}.{lang}.vtt");
        if escribir_texto_en_medios(dir_medios, &rel, &limpio).is_ok() {
            colocados.push(rel.clone());
            tracks.push(valor!({ "lang": lang, "label": label, "file": rel }));
        }
    }

    Ok(ArchivosDescargados { bytes, poster, tracks, colocados })
}

fn iniciar_descarga(app: &App, medios: &Arc<Medios>, id: &str, video_id: &str, nombre: &str) {
    if !id_valido(id) || !id_video_valido(video_id) {
        return;
    }
    let dir = app.datos.join("tmp").join(format!("youtube-{id}"));
    let app_info = app.clone();
    let medios_info = medios.clone();
    let id_info = id.to_string();
    let al_informar: AlInformar = Arc::new(move |info| {
        let nombre_actual = medios_info
            .guardado
            .cambiar(|g| {
                let Some(clip) = lista_mut(g, "clips")
                    .iter_mut()
                    .find(|c| c["id"].as_str() == Some(id_info.as_str()))
                else {
                    return Ok::<_, HttpError>(None);
                };
                if let Some(titulo) = info.titulo.as_deref() {
                    if !titulo.is_empty() && !verdadero(&clip["named"]) {
                        let limpio = limpiar_nombre(&valor!(titulo), 80);
                        if !limpio.is_empty() {
                            clip["name"] = valor!(limpio);
                        }
                    }
                }
                if let Some(dur) = info.duracion.filter(|d| d.is_finite() && *d > 0.0) {
                    clip["duration"] = valor!(dur);
                }
                Ok(Some(texto_js(&clip["name"])))
            })
            .ok()
            .flatten()?;
        medios_info.confirmar(&app_info);
        Some(nombre_actual)
    });

    let app_fin = app.clone();
    let medios_fin = medios.clone();
    let id_fin = id.to_string();
    let dir_fin = dir.clone();
    medios.descargador.descargar(
        app,
        TareaDescarga {
            id: id.to_string(),
            video_id: video_id.to_string(),
            nombre: nombre.to_string(),
            dir,
            al_informar,
            al_terminar: Box::new(move |res| {
                tokio::spawn(async move {
                    let dir_medios = app_fin.datos.join("media");
                    if res.ok {
                        let Some(mut clip) = medios_fin.buscar_clip(&id_fin) else {
                            let _ = tokio::task::spawn_blocking(move || borrar_carpeta_temp(&dir_fin)).await;
                            return;
                        };
                        let archivo_rel = texto_js(&clip["file"]);
                        let dir_m_bloque = dir_medios.clone();
                        let id_bloque = id_fin.clone();
                        let movido = tokio::task::spawn_blocking(move || {
                            let r = colocar_descarga(&dir_fin, &dir_m_bloque, &id_bloque, &archivo_rel);
                            borrar_carpeta_temp(&dir_fin);
                            r
                        })
                        .await;
                        let mut descargados = match movido {
                            Ok(Ok(d)) => d,
                            otro => {
                                if let Ok(Err(parciales)) = otro {
                                    for rel in parciales {
                                        borrar_en_medios(&dir_medios, &rel);
                                    }
                                }
                                let _ = medios_fin.guardado.cambiar(|g| {
                                    if let Some(actual) = lista_mut(g, "clips")
                                        .iter_mut()
                                        .find(|c| c["id"].as_str() == Some(id_fin.as_str()))
                                    {
                                        actual["status"] = valor!("error");
                                        actual["error"] = valor!("No se pudo descargar este video.");
                                    }
                                    Ok::<_, HttpError>(())
                                });
                                medios_fin.confirmar(&app_fin);
                                return;
                            }
                        };
                        clip["bytes"] = valor!(descargados.bytes);
                        if let Some(poster) = descargados.poster {
                            clip["poster"] = valor!(poster);
                            clip["posterAt"] = valor!(ahora_ms());
                        }
                        clip["tracks"] = valor!(descargados.tracks);
                        let pendiente = match analizar_clip(&app_fin, &medios_fin, &mut clip).await {
                            ResultadoAnalisis::Invalido => {
                                clip["status"] = valor!("error");
                                clip["error"] = valor!("Lo que se descargó no es un video que Manna pueda reproducir.");
                                None
                            }
                            ResultadoAnalisis::Listo => None,
                            ResultadoAnalisis::Encolar(p) => Some(p),
                        };
                        if let Some(poster) = clip["poster"].as_str() {
                            if !descargados.colocados.iter().any(|x| x == poster) {
                                descargados.colocados.push(poster.to_string());
                            }
                        }
                        let sigue = medios_fin
                            .guardado
                            .cambiar(|g| {
                                let Some(actual) = lista_mut(g, "clips")
                                    .iter_mut()
                                    .find(|c| c["id"].as_str() == Some(id_fin.as_str()))
                                else {
                                    return Ok::<_, HttpError>(false);
                                };
                                for clave in [
                                    "bytes", "poster", "posterAt", "tracks", "kind", "duration",
                                    "width", "height", "direct", "status", "error", "original",
                                ] {
                                    if let Some(v) = clip.get(clave) {
                                        actual[clave] = v.clone();
                                    }
                                }
                                Ok(true)
                            })
                            .unwrap_or(false);
                        if sigue {
                            medios_fin.confirmar(&app_fin);
                            if let Some(p) = pendiente {
                                encolar_conversion(&app_fin, &medios_fin, p);
                            }
                            medios_fin.vistas_previas.revisar_pronto(&app_fin, &medios_fin);
                        } else {
                            for rel in descargados.colocados {
                                borrar_en_medios(&dir_medios, &rel);
                            }
                        }
                    } else {
                        let _ = tokio::task::spawn_blocking(move || borrar_carpeta_temp(&dir_fin)).await;
                        if !res.cancelada {
                            let sigue = medios_fin
                                .guardado
                                .cambiar(|g| {
                                    let Some(actual) = lista_mut(g, "clips")
                                        .iter_mut()
                                        .find(|c| c["id"].as_str() == Some(id_fin.as_str()))
                                    else {
                                        return Ok::<_, HttpError>(false);
                                    };
                                    actual["status"] = valor!("error");
                                    actual["error"] = res.error.map_or(Value::Null, |e| valor!(e));
                                    Ok(true)
                                })
                                .unwrap_or(false);
                            if sigue {
                                medios_fin.confirmar(&app_fin);
                            }
                        }
                    }
                });
            }),
        },
    );
}

async fn informar_original(
    State(app): State<App>,
    ctx: Ctx,
    Path(id): Path<String>,
    req: Request,
) -> Result<Response, HttpError> {
    if !ctx.local {
        return Err(HttpError::new(403, ERROR_ORIGINAL_LOCAL));
    }
    if !id_valido(&id) {
        return Err(HttpError::new(404, NO_EXISTE_CLIP));
    }
    let bytes = leer(req, 64 * 1024).await?;
    let cuerpo: Value = if bytes.is_empty() {
        valor!({})
    } else {
        serde_json::from_slice(&bytes).map_err(|_| HttpError::new(400, "JSON no válido."))?
    };
    let ok = verdadero(&cuerpo["ok"]);
    let quien = if cuerpo["by"] == "proyeccion" { "proyeccion" } else { "control" };
    let medios = servicio(&app)?;
    let (cambio, clip) = medios.guardado.cambiar(|d| {
        let clip = lista_mut(d, "clips")
            .iter_mut()
            .find(|c| c["id"].as_str() == Some(id.as_str()))
            .ok_or_else(|| HttpError::new(404, NO_EXISTE_CLIP))?;
        // Lo que informó la pantalla de proyección manda sobre lo que informó el control.
        if verdadero(&clip["direct"])
            || clip["original"] == "no"
            || (clip["originalBy"] == "proyeccion" && quien != "proyeccion")
        {
            return Ok((false, clip.clone()));
        }
        clip["original"] = valor!(ok);
        clip["originalBy"] = valor!(quien);
        Ok((true, clip.clone()))
    })?;
    if cambio {
        medios.confirmar(&app);
    }
    Ok(json(vista_clip(&clip)))
}

// ---- Tipos proyectables: `image`, `video`, `audio` y `youtube` ----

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

/// Tipos de contenido `video` y `audio` (`data = { id }`): reloj compartido, `local`/`url`, subtítulos y `unavailable`.
struct TipoClip {
    app: App,
    medios: Arc<Medios>,
    kind: &'static str,
}

impl Tipo for TipoClip {
    fn etiqueta(&self) -> &'static str {
        etiqueta_clip(self.kind)
    }

    fn describir(&self, datos: &Value) -> Option<Value> {
        let clip = self.medios.buscar_clip(datos["id"].as_str()?)?;
        let etq = etiqueta_clip(clip["kind"].as_str().unwrap_or(self.kind));
        let tiempo = reloj_texto(duracion_de(&clip));
        let subtitulo = if tiempo.is_empty() { etq.to_string() } else { format!("{etq} · {tiempo}") };
        Some(valor!({
            "title": clip["name"],
            "subtitle": subtitulo,
            "steps": 1,
            "data": { "id": clip["id"] },
        }))
    }

    fn resolver(&self, datos: &Value, _paso: Option<i64>) -> Option<Value> {
        let clip = self.medios.buscar_clip(datos["id"].as_str()?)?;
        let poster = sellado(clip["poster"].as_str(), &clip["posterAt"]);
        let duracion = duracion_de(&clip);
        if !es_usable(&clip) {
            let nombre = texto_js(&clip["name"]);
            let motivo = match clip["status"].as_str() {
                Some("converting") => format!("«{nombre}» aún se está convirtiendo. Estará listo en un momento."),
                Some("downloading") => format!("«{nombre}» aún se está descargando de YouTube."),
                _ => clip["error"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Este archivo no se puede reproducir.")
                    .to_string(),
            };
            return Some(valor!({
                "id": clip["id"],
                "title": clip["name"],
                "poster": poster,
                "duration": duracion,
                "unavailable": motivo,
            }));
        }
        let espera = match clip["status"].as_str() {
            Some("ready") => Value::Null,
            Some("converting") => valor!("Este video se verá aquí cuando termine de prepararse para este dispositivo."),
            _ => valor!("Este video solo se ve en la pantalla del equipo principal."),
        };
        Some(valor!({
            "id": clip["id"],
            "title": clip["name"],
            "poster": poster,
            "duration": duracion,
            "url": url_de_clip(&clip),
            "local": url_local_clip(&clip),
            "subtitles": subtitulos_de(&clip),
            "preview": self.medios.url_vista_previa(&self.app, &clip),
            "waiting": espera,
        }))
    }

    fn en_vivo(&self, contenido: &Value, previo: Option<(&Value, u64)>) -> Option<Value> {
        if let Some((e, at)) = previo {
            if e.get("clock").is_some_and(Value::is_object) {
                let mut reloj = e["clock"].clone();
                if !contenido["duration"].is_null() {
                    reloj["duration"] = contenido["duration"].clone();
                }
                let sub = elegir_subtitulos(e.get("subtitles"), contenido, &valor!(false));
                return Some(valor!({ "clock": Reloj::congelar(&reloj, at).valor(), "subtitles": sub }));
            }
        }
        let mut reloj = Reloj::nuevo(contenido["duration"].as_f64(), ahora_ms());
        reloj.playing = true;
        Some(valor!({ "clock": reloj.valor(), "subtitles": false }))
    }

    fn mandar(&self, estado: &Value, parche: &Value, contenido: &Value, ahora: u64) -> Result<Value, HttpError> {
        let mut reloj = Reloj::de(&estado["clock"]).unwrap_or_else(|| Reloj::nuevo(None, ahora));
        // En un equipo sin ffmpeg no se sabe cuánto dura hasta que una pantalla lo reproduce y lo informa.
        if reloj.duration.is_none() {
            if let Some(d) = parche["duration"].as_f64().filter(|d| d.is_finite() && *d > 0.0 && *d < MAX_DURACION) {
                let red = (d * 1000.0).round() / 1000.0;
                reloj.duration = Some(red);
                if let Some(id) = contenido["source"]["data"]["id"].as_str() {
                    let cambio = self.medios.guardado.cambiar(|g| {
                        if let Some(c) = lista_mut(g, "clips").iter_mut().find(|c| c["id"].as_str() == Some(id)) {
                            if c["duration"].is_null() {
                                c["duration"] = valor!(red);
                                return Ok::<_, HttpError>(true);
                            }
                        }
                        Ok(false)
                    });
                    if matches!(cambio, Ok(true)) {
                        self.medios.publicar(&self.app);
                        // Se refresca aparte para no volver a tomar el candado de proyección desde `mandar`.
                        let app_ref = self.app.clone();
                        tokio::spawn(async move {
                            proyeccion::refrescar(&app_ref);
                        });
                    }
                }
            }
        }
        let nuevo = reloj.aplicar(parche, ahora)?;
        let sub = elegir_subtitulos(parche.get("subtitles"), contenido, &estado["subtitles"]);
        Ok(valor!({ "clock": nuevo.valor(), "subtitles": sub }))
    }

    fn ocultar(&self, estado: &Value, _contenido: &Value, ahora: u64) -> Option<Value> {
        let reloj = Reloj::de(&estado["clock"])?.aplicar(&valor!({ "playing": false }), ahora).ok()?;
        let mut nuevo = estado.clone();
        nuevo["clock"] = reloj.valor();
        Some(nuevo)
    }

    fn termina(&self, estado: &Value) -> Option<f64> {
        let reloj = Reloj::de(&estado["clock"])?;
        let duracion = reloj.duration?;
        reloj.playing.then_some(reloj.at as f64 + (duracion - reloj.position) * 1000.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[tokio::test]
    async fn importar_reconoce_por_el_contenido_y_rechaza_lo_que_no_es_medio() {
        let dir = std::env::temp_dir().join(format!("manna-importar-{}", azar_hex(6)));
        let app = App::nuevo(dir.clone(), dir.join("Contenido"), dir.join("web"), "clave".into()).unwrap();
        let _ = registrar(&app);
        let png = [&b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..], &3u32.to_be_bytes(), &2u32.to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
        // El nombre no cuenta: una imagen que dice ser «.exe» entra como imagen, y un ejecutable que dice ser «.png», no.
        let (imagen, ejecutable) = (dir.join("foto.exe"), dir.join("programa.png"));
        fs::write(&imagen, &png).unwrap();
        fs::write(&ejecutable, b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0").unwrap();
        let ficha = importar(&app, &imagen, "Foto del culto.exe").await.unwrap();
        assert_eq!((ficha["name"].as_str(), ficha["width"].as_u64(), ficha["height"].as_u64()), (Some("Foto del culto"), Some(3), Some(2)));
        assert!(servicio(&app).unwrap().buscar_imagen(ficha["id"].as_str().unwrap()).is_some());
        assert!(imagen.exists(), "el original no se toca");
        let e = importar(&app, &ejecutable, "programa.png").await.unwrap_err();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (415, "Ese archivo no es una imagen, un video ni un audio que Manna conozca."));
        assert_eq!(importar(&app, &dir.join("no-esta"), "x").await.unwrap_err().0.as_u16(), 404);
        let _ = fs::remove_dir_all(dir);
    }

    /// Una foto de cámara lleva varios bloques de metadatos de 64 KB antes de las medidas: la cabecera que se mira no puede
    /// ser corta, o las fotos de verdad se rechazarían por «no es una imagen».
    #[tokio::test]
    async fn importar_una_foto_con_metadatos_grandes() {
        let dir = std::env::temp_dir().join(format!("manna-importar-{}", azar_hex(6)));
        let app = App::nuevo(dir.clone(), dir.join("Contenido"), dir.join("web"), "clave".into()).unwrap();
        let _ = registrar(&app);
        let mut jpg = vec![0xff, 0xd8];
        for _ in 0..3 {
            jpg.extend([0xff, 0xe1, 0xff, 0xff]);
            jpg.resize(jpg.len() + 65533, 0);
        }
        jpg.extend([0xff, 0xc0, 0, 17, 8, 0, 9, 0, 11, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        let foto = dir.join("camara.jpg");
        fs::write(&foto, &jpg).unwrap();
        let ficha = importar(&app, &foto, "camara.jpg").await.unwrap();
        assert_eq!((ficha["width"].as_u64(), ficha["height"].as_u64()), (Some(11), Some(9)));
        let _ = fs::remove_dir_all(dir);
    }

    fn temporal() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("manna-copia-{}", azar_hex(6)));
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn leer_hasta_rechaza_lo_que_creció_pasado_el_tope() {
        assert_eq!(leer_hasta(&[7u8; 10][..], 10).unwrap().len(), 10);
        let e = leer_hasta(&[7u8; 11][..], 10).unwrap_err();
        assert_eq!((e.0.as_u16(), e.1.as_str()), (413, "El archivo o la petición es demasiado grande."));
    }

    #[tokio::test]
    async fn copiar_acotado_no_pasa_del_tope_y_no_deja_restos() {
        let dir = temporal();
        fs::write(dir.join("origen"), [1u8; 100]).unwrap();
        let destino = dir.join("sub/copia.bin");
        assert_eq!(copiar_acotado(fs::File::open(dir.join("origen")).unwrap(), &destino, 100).await.unwrap(), 100);
        assert_eq!(fs::read(&destino).unwrap(), [1u8; 100]);
        // Un archivo más grande que el tope (por ejemplo, porque creció): 413, y ni la copia ni su `.parcial` quedan.
        let otro = dir.join("sub/otra.bin");
        let e = copiar_acotado(fs::File::open(dir.join("origen")).unwrap(), &otro, 99).await.unwrap_err();
        assert_eq!(e.0.as_u16(), 413);
        let mut nombres: Vec<_> = fs::read_dir(dir.join("sub")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        nombres.sort();
        assert_eq!(nombres, ["copia.bin"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Una tubería no se abre (abrirla espera a que alguien escriba): se rechaza al momento, también por un enlace.
    #[cfg(unix)]
    #[test]
    fn abrir_validado_no_se_cuelga_en_una_tuberia() {
        let dir = temporal();
        let tuberia = dir.join("tuberia.png");
        assert!(std::process::Command::new("mkfifo").arg(&tuberia).status().unwrap().success());
        std::os::unix::fs::symlink(&tuberia, dir.join("atajo.png")).unwrap();
        for ruta in [tuberia, dir.join("atajo.png")] {
            let (envia, recibe) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = envia.send(abrir_validado(&ruta).is_err());
            });
            assert_eq!(recibe.recv_timeout(std::time::Duration::from_secs(3)), Ok(true), "se quedó esperando en la tubería");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn abrir_validado_no_sigue_un_enlace_puesto_en_su_lugar() {
        use std::os::unix::fs::symlink;
        let dir = temporal();
        fs::write(dir.join("foto.png"), "x").unwrap();
        fs::write(dir.join("ajena.png"), "y").unwrap();
        let mut f = abrir_validado(&dir.join("foto.png")).unwrap();
        let mut texto = String::new();
        std::io::Read::read_to_string(&mut f, &mut texto).unwrap();
        assert_eq!(texto, "x");
        // La ruta ahora es un enlace a otro archivo: se rechaza, no se sigue.
        fs::remove_file(dir.join("foto.png")).unwrap();
        symlink(dir.join("ajena.png"), dir.join("foto.png")).unwrap();
        assert!(abrir_validado(&dir.join("foto.png")).is_err());
        // Ni una carpeta ni lo que no existe.
        assert!(abrir_validado(&dir).is_err() && abrir_validado(&dir.join("no-esta")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
