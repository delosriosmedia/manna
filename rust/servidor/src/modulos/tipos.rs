//! Los tipos de contenido proyectable (`app.kind` de Manna web), el reloj de reproducción (`server/core/playback.js`)
//! y la vista de una imagen (`server/core/view.js`). Un módulo registra el suyo con `app.tipo("nombre", Arc::new(T))`;
//! solo `describir` y `resolver` son obligatorios.
use crate::{ahora_ms, http::HttpError, verdadero};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{future::Future, pin::Pin};

pub const SIN_MANDOS: &str = "Lo que está en pantalla no tiene mandos.";

pub type Paso<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

pub trait Tipo: Send + Sync {
    /// El nombre del tipo (`label`).
    fn etiqueta(&self) -> &'static str;
    /// Puede ir en una capa (`layer`).
    fn capa(&self) -> bool {
        false
    }
    /// Solo va en una capa: ni se proyecta ni va al orden (`onlyLayer`).
    fn solo_capa(&self) -> bool {
        false
    }
    /// `{ title, subtitle, steps, data }` para el orden del culto, o `None` si ya no existe.
    fn describir(&self, datos: &Value) -> Option<Value>;
    /// Lo que se proyecta: con `paso` `None`, el elemento entero; con `Some(0..n-1)`, uno de sus pasos.
    fn resolver(&self, datos: &Value, paso: Option<i64>) -> Option<Value>;
    /// Qué sigue al avanzar fuera del orden del culto (`d` es 1 o -1): sus datos y su paso.
    fn vecino(&self, _datos: &Value, _paso: Option<i64>, _d: i64) -> Option<(Value, Option<i64>)> {
        None
    }
    /// Qué es cada paso (`stepIds`): sin esto, `projection.swap` no lo cambia por otro.
    fn ids_pasos(&self, _contenido: &Value) -> Option<Vec<Value>> {
        None
    }
    /// El estado inicial de sus mandos en vivo, o `None` si no tiene. `previo`: los que tenía y cuándo se guardaron.
    fn en_vivo(&self, _contenido: &Value, _previo: Option<(&Value, u64)>) -> Option<Value> {
        None
    }
    /// El estado nuevo tras una orden de sus mandos (`control`): valida el parche.
    fn mandar(&self, _estado: &Value, _parche: &Value, _contenido: &Value, _ahora: u64) -> Result<Value, HttpError> {
        Err(HttpError::new(409, SIN_MANDOS))
    }
    /// El estado nuevo al dejar de verse («Negro», «Solo fondo»): lo que suena se pausa (`hide`).
    fn ocultar(&self, _estado: &Value, _contenido: &Value, _ahora: u64) -> Option<Value> {
        None
    }
    /// En qué instante (ms) termina lo que se reproduce (`endsAt`): al llegar, la proyección pasa a «Solo fondo».
    fn termina(&self, _estado: &Value) -> Option<f64> {
        None
    }
    /// Qué pondrá «Siguiente» si lo decide el propio tipo (`peek`: con DeckCraft, `{ animation: true }`).
    fn siguiente(&self, _item: &Value) -> Option<Value> {
        None
    }
    /// `true` si el tipo dio él mismo «Anterior» o «Siguiente» (`step`: DeckCraft pasa las animaciones).
    fn dar_paso<'a>(&'a self, _item: &'a Value, _d: i64) -> Paso<'a> {
        Box::pin(async { false })
    }
}

/// El reloj compartido de lo que suena: el servidor no reproduce nada, solo guarda en qué punto iba (`position`, en
/// segundos, en el instante `at`, en ms) y si corre. Cada pantalla calcula la posición con eso.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reloj {
    pub playing: bool,
    pub position: f64,
    pub at: u64,
    /// Segundos, o `None` si no tiene final (un cronómetro).
    pub duration: Option<f64>,
}

impl Reloj {
    pub fn nuevo(duracion: Option<f64>, ahora: u64) -> Reloj {
        Reloj { playing: false, position: 0.0, at: ahora, duration: duracion.filter(|d| *d > 0.0) }
    }

    /// En qué segundo va en `ahora`. Al llegar al final se queda ahí.
    pub fn posicion(&self, ahora: u64) -> f64 {
        let corrido = if self.playing { ahora.saturating_sub(self.at) as f64 / 1000.0 } else { 0.0 };
        let p = self.position + corrido;
        self.duration.map_or(p, |d| p.min(d))
    }

    pub fn termino(&self, ahora: u64) -> bool {
        self.duration.is_some_and(|d| self.posicion(ahora) >= d)
    }

    /// Aplica `{ playing?, position?, restart? }`: lo que no venga, no cambia.
    pub fn aplicar(&self, parche: &Value, ahora: u64) -> Result<Reloj, HttpError> {
        let mut position = self.posicion(ahora);
        let mut playing = self.playing && !self.termino(ahora);
        if verdadero(&parche["restart"]) {
            position = 0.0;
        }
        if let Some(p) = parche.get("position") {
            let p = p.as_f64().filter(|p| p.is_finite() && *p >= 0.0).ok_or_else(|| HttpError::new(400, "Ese punto de la reproducción no es válido."))?;
            position = self.duration.map_or(p, |d| p.min(d));
        }
        if let Some(p) = parche.get("playing") {
            playing = verdadero(p);
            // «Reproducir» con el final alcanzado vuelve a empezar.
            if playing && self.duration.is_some_and(|d| position >= d) {
                position = 0.0;
            }
        }
        Ok(Reloj { playing, position, at: ahora, ..self.clone() })
    }

    /// Tras un reinicio queda en pausa donde iba cuando se guardó (`guardado`), sin dar por reproducido el tiempo
    /// que estuvo apagado.
    pub fn congelar(reloj: &Value, guardado: u64) -> Reloj {
        match Reloj::de(reloj) {
            Some(r) => Reloj { playing: false, position: r.posicion(guardado), at: guardado, ..r },
            None => Reloj::nuevo(None, ahora_ms()),
        }
    }

    pub fn de(v: &Value) -> Option<Reloj> {
        serde_json::from_value(v.clone()).ok()
    }

    pub fn valor(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// La vista de una imagen al aire: `fit` (`contain`, completa; `cover`, llena la pantalla), `zoom` de 1 a 5 y el punto
/// de la imagen que queda en el centro (`x`, `y`, de 0 a 1). La misma cuenta está en `web/modules/projection/view.js`.
pub const AJUSTES: [&str; 2] = ["contain", "cover"];
pub const ZOOM_MAX: f64 = 5.0;

fn ajuste(v: &Value, si_no: &Value) -> Value {
    if v.as_str().is_some_and(|f| AJUSTES.contains(&f)) { v.clone() } else { si_no.clone() }
}

fn entre(v: &Value, min: f64, max: f64, si_no: &Value) -> f64 {
    v.as_f64().filter(|f| f.is_finite()).map_or_else(|| si_no.as_f64().unwrap_or(min), |f| f.clamp(min, max))
}

pub fn vista_inicial(fit: &Value, guardada: Option<&Value>) -> Value {
    let vista = json!({ "fit": ajuste(fit, &json!("contain")), "zoom": 1, "x": 0.5, "y": 0.5 });
    match guardada {
        Some(g) if g.is_object() || g.is_array() => aplicar_vista(&vista, g),
        _ => vista,
    }
}

/// Lo que no se entiende se ignora; lo que se sale, se ajusta.
pub fn aplicar_vista(estado: &Value, parche: &Value) -> Value {
    let fit = ajuste(&parche["fit"], &estado["fit"]);
    if verdadero(&parche["reset"]) {
        return json!({ "fit": fit, "zoom": 1, "x": 0.5, "y": 0.5 });
    }
    json!({
        "fit": fit,
        "zoom": (entre(&parche["zoom"], 1.0, ZOOM_MAX, &estado["zoom"]) * 100.0).round() / 100.0,
        "x": (entre(&parche["x"], 0.0, 1.0, &estado["x"]) * 1000.0).round() / 1000.0,
        "y": (entre(&parche["y"], 0.0, 1.0, &estado["y"]) * 1000.0).round() / 1000.0,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_reloj_como_playback_js() {
        let r = Reloj::nuevo(Some(10.0), 1_000);
        let corre = r.aplicar(&json!({ "playing": true }), 1_000).unwrap();
        assert_eq!(corre.posicion(4_000), 3.0);
        assert_eq!(corre.posicion(60_000), 10.0);
        assert!(corre.termino(60_000));
        // Reproducir con el final alcanzado vuelve a empezar.
        let otra = corre.aplicar(&json!({ "playing": true }), 60_000).unwrap();
        assert_eq!((otra.position, otra.playing), (0.0, true));
        assert!(r.aplicar(&json!({ "position": -1 }), 0).is_err());
        assert!(r.aplicar(&json!({ "position": null }), 0).is_err());
        assert_eq!(r.aplicar(&json!({ "position": 99 }), 0).unwrap().position, 10.0);
        let congelado = Reloj::congelar(&corre.valor(), 3_000);
        assert_eq!((congelado.playing, congelado.position, congelado.at), (false, 2.0, 3_000));
        assert_eq!(Reloj::congelar(&json!("roto"), 3_000).position, 0.0);
    }

    #[test]
    fn la_vista_como_view_js() {
        assert_eq!(vista_inicial(&json!("otro"), None), json!({ "fit": "contain", "zoom": 1, "x": 0.5, "y": 0.5 }));
        let v = aplicar_vista(&vista_inicial(&json!("cover"), None), &json!({ "zoom": 7, "x": 0.12345, "y": "no" }));
        assert_eq!(v, json!({ "fit": "cover", "zoom": 5.0, "x": 0.123, "y": 0.5 }));
        assert_eq!(aplicar_vista(&v, &json!({ "reset": true, "fit": "contain" })), json!({ "fit": "contain", "zoom": 1, "x": 0.5, "y": 0.5 }));
    }
}
