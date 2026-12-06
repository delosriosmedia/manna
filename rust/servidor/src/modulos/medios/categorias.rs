//! Categorías y orden a mano de Medios (`server/modules/media/index.js`): lógica pura sin tocar el disco.

use crate::{http::HttpError, usuarios::limpiar_nombre};
use serde_json::{json as valor, Value};
use std::collections::HashSet;

const MAX_ORDEN: usize = 2000;
const NO_CATEGORIA: &str = "Esa categoría ya no existe.";

/// Limpia las categorías guardadas: cada elemento queda en la primera donde aparece y sale el campo `videos` de antes.
pub fn normalizar_categorias(datos: &mut Value) {
    if !datos["categories"].is_array() {
        datos["categories"] = valor!([]);
    }
    let mut vistos: HashSet<String> = HashSet::new();
    let limpias: Vec<Value> = datos["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.is_object())
        .cloned()
        .map(|mut c| {
            let fuente = if c["items"].is_array() {
                c["items"].as_array()
            } else {
                c["videos"].as_array()
            };
            let items: Vec<Value> = fuente
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|id| vistos.insert((*id).to_string()))
                .map(|id| valor!(id))
                .collect();
            c["items"] = valor!(items);
            if let Some(m) = c.as_object_mut() {
                m.shift_remove("videos");
            }
            c
        })
        .collect();
    datos["categories"] = valor!(limpias);
}

pub fn limpiar_nombre_categoria(
    categorias: &[Value],
    nombre: &Value,
    salvo_id: Option<&str>,
) -> Result<String, HttpError> {
    let limpio = limpiar_nombre(nombre, 40);
    if limpio.is_empty() {
        return Err(HttpError::new(400, "Escribe un nombre para la categoría."));
    }
    let clave = limpio.to_lowercase();
    let repetida = categorias.iter().any(|c| {
        c["id"].as_str() != salvo_id && c["name"].as_str().unwrap_or("").to_lowercase() == clave
    });
    if repetida {
        return Err(HttpError::new(409, format!("Ya hay una categoría «{limpio}».")));
    }
    Ok(limpio)
}

pub fn agregar_categoria(
    categorias: &mut Vec<Value>,
    id: String,
    nombre: &Value,
) -> Result<String, HttpError> {
    let limpio = limpiar_nombre_categoria(categorias, nombre, None)?;
    categorias.push(valor!({ "id": id, "name": limpio, "items": [] }));
    Ok(id)
}

pub fn renombrar_categoria(
    categorias: &mut [Value],
    id: &str,
    nombre: &Value,
) -> Result<(), HttpError> {
    let pos = categorias
        .iter()
        .position(|c| c["id"].as_str() == Some(id))
        .ok_or_else(|| HttpError::new(404, NO_CATEGORIA))?;
    let limpio = limpiar_nombre_categoria(categorias, nombre, Some(id))?;
    categorias[pos]["name"] = valor!(limpio);
    Ok(())
}

/// Quita la categoría: al desaparecer, sus elementos vuelven solos a «Principal».
pub fn quitar_categoria(categorias: &mut Vec<Value>, id: &str) -> Result<(), HttpError> {
    let pos = categorias
        .iter()
        .position(|c| c["id"].as_str() == Some(id))
        .ok_or_else(|| HttpError::new(404, NO_CATEGORIA))?;
    categorias.remove(pos);
    Ok(())
}

/// Lleva un elemento a la categoría `destino` (o a «Principal» si es `None`).
pub fn mover_a_categoria(
    categorias: &mut [Value],
    item: Option<&str>,
    destino: Option<&str>,
    existe: impl Fn(&str) -> bool,
) -> Result<(), HttpError> {
    let indice = match destino {
        Some(id) => Some(
            categorias
                .iter()
                .position(|c| c["id"].as_str() == Some(id))
                .ok_or_else(|| HttpError::new(404, NO_CATEGORIA))?,
        ),
        None => None,
    };
    let item = item
        .filter(|id| existe(id))
        .ok_or_else(|| HttpError::new(404, "Eso ya no está en la biblioteca."))?;
    quitar_item_de_categorias(categorias, item);
    if let Some(items) = indice.and_then(|pos| categorias[pos]["items"].as_array_mut()) {
        items.push(valor!(item));
    }
    Ok(())
}

/// Ordena a mano un grupo en una categoría (sus elementos ocupan sus mismos puestos) o en «Principal»
/// (van juntos al final de `mainOrder`, así lo que no está en él —lo nuevo— se ve antes).
pub fn ordenar_elementos(
    categorias: &mut [Value],
    orden_principal: &mut Vec<Value>,
    categoria_id: Option<&str>,
    items: &Value,
    existe: impl Fn(&str) -> bool,
) -> Result<(), HttpError> {
    let lista = items
        .as_array()
        .filter(|l| !l.is_empty() && l.len() <= MAX_ORDEN)
        .ok_or_else(|| HttpError::new(400, "Ese orden no es válido."))?;
    let mut dados: Vec<String> = Vec::with_capacity(lista.len());
    let mut conjunto: HashSet<String> = HashSet::with_capacity(lista.len());
    for v in lista {
        let Some(s) = v.as_str().filter(|s| existe(s)) else {
            return Err(HttpError::new(400, "Ese orden no es válido."));
        };
        if !conjunto.insert(s.to_string()) {
            return Err(HttpError::new(400, "Ese orden no es válido."));
        }
        dados.push(s.to_string());
    }

    if let Some(id) = categoria_id {
        let pos = categorias
            .iter()
            .position(|c| c["id"].as_str() == Some(id))
            .ok_or_else(|| HttpError::new(404, NO_CATEGORIA))?;
        let actuales: Vec<String> = categorias[pos]["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        if !dados.iter().all(|x| actuales.contains(x)) {
            return Err(HttpError::new(409, "Algo de eso ya no está en esa categoría."));
        }
        let mut cola = dados.into_iter();
        let nuevo: Vec<Value> = actuales
            .into_iter()
            .map(|x| {
                if conjunto.contains(&x) {
                    valor!(cola.next().unwrap_or(x))
                } else {
                    valor!(x)
                }
            })
            .collect();
        categorias[pos]["items"] = valor!(nuevo);
    } else {
        let en_categoria = dados.iter().any(|x| {
            categorias.iter().any(|c| {
                c["items"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|v| v.as_str() == Some(x.as_str())))
            })
        });
        if en_categoria {
            return Err(HttpError::new(409, "Algo de eso ya está en una categoría."));
        }
        let mut nuevo: Vec<Value> = orden_principal
            .iter()
            .filter_map(Value::as_str)
            .filter(|x| !conjunto.contains(*x) && existe(x))
            .map(|x| valor!(x))
            .collect();
        nuevo.extend(dados.into_iter().map(|x| valor!(x)));
        *orden_principal = nuevo;
    }
    Ok(())
}

pub fn ordenar_categorias(categorias: &mut Vec<Value>, ids: &Value) -> Result<(), HttpError> {
    let lista = ids
        .as_array()
        .filter(|l| l.len() == categorias.len())
        .ok_or_else(|| HttpError::new(400, "Ese orden no tiene todas las categorías."))?;
    let mut vistos: HashSet<&str> = HashSet::with_capacity(lista.len());
    let mut ordenadas: Vec<Value> = Vec::with_capacity(lista.len());
    for v in lista {
        let Some(id) = v.as_str() else {
            return Err(HttpError::new(400, "Ese orden no tiene todas las categorías."));
        };
        if !vistos.insert(id) {
            return Err(HttpError::new(400, "Ese orden no tiene todas las categorías."));
        }
        let Some(cat) = categorias.iter().find(|c| c["id"].as_str() == Some(id)) else {
            return Err(HttpError::new(400, "Ese orden no tiene todas las categorías."));
        };
        ordenadas.push(cat.clone());
    }
    *categorias = ordenadas;
    Ok(())
}

pub fn quitar_item_de_categorias(categorias: &mut [Value], id: &str) {
    for c in categorias.iter_mut() {
        if let Some(items) = c["items"].as_array_mut() {
            items.retain(|v| v.as_str() != Some(id));
        }
    }
}

/// Orden en que la interfaz muestra «Principal»: lo que no está en `mainOrder` (lo nuevo) va antes.
#[cfg(test)]
fn ordenar_principal_como_web<'a>(ids: &[&'a str], main_order: &[Value]) -> Vec<&'a str> {
    let orden: Vec<&str> = main_order.iter().filter_map(Value::as_str).collect();
    let mut con_indice: Vec<(&str, isize, usize)> = ids
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let pos = orden.iter().position(|&o| o == id).map_or(-1, |p| p as isize);
            (id, pos, i)
        })
        .collect();
    con_indice.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));
    con_indice.into_iter().map(|(id, _, _)| id).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ordenar_en_categoria_conserva_puestos_de_otros_grupos() {
        let mut cats = vec![valor!({ "id": "c1", "name": "Domingo", "items": ["img1", "vid1", "img2", "img3"] })];
        let mut main_order = Vec::new();
        let existen = ["img1", "img2", "img3", "vid1"];
        ordenar_elementos(
            &mut cats,
            &mut main_order,
            Some("c1"),
            &valor!(["img3", "img1", "img2"]),
            |id| existen.contains(&id),
        )
        .unwrap();
        assert_eq!(cats[0]["items"], valor!(["img3", "vid1", "img1", "img2"]));
    }

    #[test]
    fn ordenar_en_principal_deja_lo_nuevo_antes() {
        let mut cats = Vec::new();
        let mut main_order = vec![valor!("vieja")];
        let existen = ["img1", "img2", "img3"];
        // «vieja» ya no existe y sale; img2 e img1 van al final de mainOrder.
        ordenar_elementos(
            &mut cats,
            &mut main_order,
            None,
            &valor!(["img2", "img1"]),
            |id| existen.contains(&id),
        )
        .unwrap();
        assert_eq!(main_order, vec![valor!("img2"), valor!("img1")]);
        // img3 es nueva (no está en mainOrder), así que aparece antes que img2 e img1.
        assert_eq!(
            ordenar_principal_como_web(&["img1", "img2", "img3"], &main_order),
            vec!["img3", "img2", "img1"]
        );
    }

    #[test]
    fn mover_de_categoria_y_quitar_categoria_devuelve_a_principal() {
        let mut cats = Vec::new();
        agregar_categoria(&mut cats, "c1".into(), &valor!("Anuncios")).unwrap();
        agregar_categoria(&mut cats, "c2".into(), &valor!("Fondos")).unwrap();
        let existen = ["img1", "img2"];

        mover_a_categoria(&mut cats, Some("img1"), Some("c1"), |id| existen.contains(&id)).unwrap();
        mover_a_categoria(&mut cats, Some("img2"), Some("c1"), |id| existen.contains(&id)).unwrap();
        assert_eq!(cats[0]["items"], valor!(["img1", "img2"]));

        // Mover img1 de c1 a c2 la saca de c1.
        mover_a_categoria(&mut cats, Some("img1"), Some("c2"), |id| existen.contains(&id)).unwrap();
        assert_eq!(cats[0]["items"], valor!(["img2"]));
        assert_eq!(cats[1]["items"], valor!(["img1"]));

        // Quitar c2 deja a img1 fuera de todas las categorías (en «Principal»).
        quitar_categoria(&mut cats, "c2").unwrap();
        assert_eq!(cats.len(), 1);
        let en_alguna = |id: &str| {
            cats.iter().any(|c| {
                c["items"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|v| v.as_str() == Some(id)))
            })
        };
        assert!(!en_alguna("img1"));
        assert!(en_alguna("img2"));
    }

    #[test]
    fn normalizar_deja_cada_elemento_en_una_sola_categoria() {
        let mut datos = valor!({
            "categories": [
                { "id": "c1", "name": "A", "videos": ["x", "y"] },
                { "id": "c2", "name": "B", "items": ["y", "z"] }
            ]
        });
        normalizar_categorias(&mut datos);
        assert_eq!(datos["categories"][0]["items"], valor!(["x", "y"]));
        assert!(datos["categories"][0].get("videos").is_none());
        assert_eq!(datos["categories"][1]["items"], valor!(["z"]));
    }
}
