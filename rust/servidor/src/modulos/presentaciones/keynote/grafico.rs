//! Un gráfico de Keynote como formas sencillas, nítido a cualquier tamaño (`server/modules/slides/grafico.js`). Lógica pura:
//! dice qué dibujar, en puntos dentro del marco del gráfico. El marco de Keynote es la zona de dibujo: los nombres de abajo y
//! la leyenda quedan fuera de él. Lo demás (dispersión, burbujas, radar, mixtos, en 3D) sigue saliendo de la miniatura.

use super::{maximo, minimo, num, redondear};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clase {
    Columna,
    Barra,
    Linea,
    Area,
    Pastel,
}

#[derive(Clone, Copy, Debug)]
pub struct Forma {
    pub clase: Clase,
    pub apilado: bool,
    pub dona: bool,
}

pub fn tipo_grafico(tipo: Option<u64>) -> Option<Forma> {
    let (clase, apilado, dona) = match tipo? {
        1 => (Clase::Columna, false, false),
        2 => (Clase::Barra, false, false),
        3 => (Clase::Linea, false, false),
        4 => (Clase::Area, false, false),
        5 => (Clase::Pastel, false, false),
        6 => (Clase::Columna, true, false),
        7 => (Clase::Barra, true, false),
        8 => (Clase::Area, true, false),
        25 => (Clase::Pastel, false, true),
        _ => return None,
    };
    Some(Forma { clase, apilado, dona })
}

type Punto = (f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub enum Rol {
    Serie,
    Categoria,
    Titulo,
    Leyenda,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alinear {
    Centro,
    Inicio,
    Fin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Marca {
    Forma { serie: usize, puntos: Vec<Punto> },
    Regla { puntos: Vec<Punto> },
    Linea { serie: usize, puntos: Vec<Punto> },
    Punto { serie: usize, x: f64, y: f64 },
    Etiqueta { serie: usize, rol: Rol, x: f64, y: f64, texto: String, alinear: Alinear },
    Muestra { serie: usize, x: f64, y: f64, tam: f64 },
}

#[derive(Clone, Debug, Default)]
pub struct Serie {
    pub nombre: Option<String>,
    pub valores: Vec<Option<f64>>,
    pub etiquetas: bool,
    pub porcentaje: bool,
    pub explosion: Option<f64>,
    pub simbolo: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Leyenda {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct Especificacion {
    pub forma: Forma,
    pub w: f64,
    pub h: f64,
    pub categorias: Vec<String>,
    pub series: Vec<Serie>,
    pub dataset: u64,
    pub inicio: Option<f64>,
    pub interior: Option<f64>,
    pub sep_barras: Option<f64>,
    pub sep_juegos: Option<f64>,
    pub rejilla: bool,
    pub nombres: bool,
    pub titulo: String,
    pub leyenda: Option<Leyenda>,
    pub tam_valor: f64,
    pub tam_categoria: f64,
    pub tam_titulo: f64,
    pub tam_leyenda: f64,
}

// Las líneas de la rejilla no pasan de aquí: con un paso nulo (datos trucados) el bucle no acabaría.
const MAX_RAYAS: usize = 10_000;
// Y las porciones de una torta o las barras, por lo mismo: un dato no puede pedir más que el archivo que lo trae.

fn numero(v: f64) -> String {
    num(redondear(v * 100.0) / 100.0)
}

fn presente(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

fn pow10(e: f64) -> f64 {
    if e.is_nan() {
        f64::NAN
    } else if e == f64::NEG_INFINITY {
        0.0
    } else if e == f64::INFINITY {
        f64::INFINITY
    } else {
        // Un decimal leído da el redondeo exacto de 10^e, que es lo que da `10 ** e`.
        format!("1e{}", e as i64).parse().unwrap_or(f64::NAN)
    }
}

pub struct Escala {
    pub min: f64,
    pub max: f64,
    pub paso: f64,
}

/// El eje: cuatro divisiones de números redondos, desde cero (o por debajo, si hay negativos).
pub fn escala_bonita(bajo: f64, alto: f64) -> Escala {
    let span = {
        let s = maximo(alto, 0.0) - minimo(bajo, 0.0);
        if s == 0.0 || s.is_nan() {
            1.0
        } else {
            s
        }
    };
    let mag = pow10((span / 4.0).log10().floor());
    let paso = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .find(|n| **n * mag >= span / 4.0)
        .map_or(f64::NAN, |n| n * mag);
    Escala {
        min: (minimo(bajo, 0.0) / paso).floor() * paso,
        max: (maximo(alto, 0.0) / paso).ceil() * paso,
        paso,
    }
}

fn punto_en(w: f64, h: f64, radio: f64, grados: f64) -> Punto {
    (
        w / 2.0 + radio * (grados * std::f64::consts::PI / 180.0).sin(),
        h / 2.0 - radio * (grados * std::f64::consts::PI / 180.0).cos(),
    )
}

// Con líneas cortas: el arco de un .pptx no lo dibujan igual todos los programas.
fn arco(w: f64, h: f64, radio: f64, desde: f64, hasta: f64) -> Vec<Punto> {
    let pasos = maximo(1.0, ((hasta - desde).abs() / 2.0).ceil());
    if pasos.is_nan() {
        return Vec::new();
    }
    let n = pasos as usize;
    (0..=n).map(|i| punto_en(w, h, radio, desde + (hasta - desde) * i as f64 / pasos)).collect()
}

fn tarta(e: &Especificacion) -> Vec<Marca> {
    let (w, h) = (e.w, e.h);
    let r = minimo(w, h) / 2.0;
    let inicio = e.inicio.unwrap_or(0.0);
    let interior = e.interior.unwrap_or(0.5);
    let dataset = usize::try_from(e.dataset).unwrap_or(usize::MAX);
    let cuñas: Vec<(usize, &Serie, f64)> = e
        .series
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.valores.get(dataset).copied().flatten().filter(|v| *v > 0.0).map(|v| (i, s, v)))
        .collect();
    let total: f64 = cuñas.iter().map(|c| c.2).sum();
    let mut marcas = Vec::new();
    let mut angulo = inicio;
    for (indice, s, valor) in cuñas {
        let hasta = angulo + valor / total * 360.0;
        let puntos = if e.forma.dona {
            let mut p = arco(w, h, r, angulo, hasta);
            p.extend(arco(w, h, r * interior, hasta, angulo));
            p
        } else {
            let mut p = vec![(w / 2.0, h / 2.0)];
            p.extend(arco(w, h, r, angulo, hasta));
            p
        };
        marcas.push(Marca::Forma { serie: indice, puntos });
        if s.etiquetas {
            let radio = r * if e.forma.dona { (1.0 + interior) / 2.0 } else { s.explosion.unwrap_or(75.0) / 100.0 };
            let (x, y) = punto_en(w, h, radio, (angulo + hasta) / 2.0);
            let texto = if s.porcentaje { format!("{}%", num(redondear(valor / total * 100.0))) } else { numero(valor) };
            marcas.push(Marca::Etiqueta { serie: indice, rol: Rol::Serie, x, y, texto, alinear: Alinear::Centro });
        }
        angulo = hasta;
    }
    marcas
}

fn suma(series: &[Serie], j: usize, hasta: usize) -> f64 {
    series.iter().take(hasta).fold(0.0, |s, x| s + x.valores.get(j).copied().flatten().unwrap_or(0.0))
}

fn valor_en(marcas: &mut Vec<Marca>, x: f64, y: f64, texto: String, s: &Serie, indice: usize) {
    if s.etiquetas {
        marcas.push(Marca::Etiqueta { serie: indice, rol: Rol::Serie, x, y, texto, alinear: Alinear::Centro });
    }
}

fn ejes(e: &Especificacion) -> Vec<Marca> {
    let (w, h) = (e.w, e.h);
    let (clase, apilado) = (e.forma.clase, e.forma.apilado);
    let series = &e.series;
    let cuenta = series.iter().map(|s| s.valores.len()).fold(e.categorias.len(), usize::max);
    let todos: Vec<f64> = series
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            s.valores
                .iter()
                .enumerate()
                .map(move |(j, v)| if apilado { Some(suma(series, j, i + 1)) } else { *v })
        })
        .filter_map(presente)
        .collect();
    let esc = escala_bonita(todos.iter().fold(f64::INFINITY, |a, b| a.min(*b)), todos.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b)));
    let plano = clase == Clase::Barra; // las barras crecen hacia la derecha; lo demás, hacia arriba
    let a_lo_largo = if plano { w } else { h };
    let lugar = |v: f64| (v - esc.min) / (esc.max - esc.min) * a_lo_largo;
    let banda = (if plano { h } else { w }) / cuenta as f64;
    let mut marcas = Vec::new();
    if e.rejilla {
        let mut v = esc.min;
        let mut n = 0;
        while v <= esc.max + esc.paso / 2.0 && n < MAX_RAYAS {
            let p = lugar(v);
            marcas.push(Marca::Regla { puntos: if plano { vec![(p, 0.0), (p, h)] } else { vec![(0.0, h - p), (w, h - p)] } });
            v += esc.paso;
            n += 1;
        }
    }
    let sala = e.tam_valor;
    if clase == Clase::Columna || clase == Clase::Barra {
        let sep_barras = e.sep_barras.unwrap_or(0.08);
        let sep_juegos = e.sep_juegos.unwrap_or(0.6);
        let barras = if apilado { 1.0 } else { series.len() as f64 };
        let grueso = banda / (barras + (barras - 1.0) * sep_barras + sep_juegos);
        for (indice, s) in series.iter().enumerate() {
            for (j, v) in s.valores.iter().enumerate() {
                let Some(v) = presente(*v) else { continue };
                let desde = lugar(if apilado { suma(series, j, indice) } else { 0.0 });
                let hasta = lugar(if apilado { suma(series, j, indice + 1) } else { v });
                let lado = banda * j as f64 + grueso * sep_juegos / 2.0 + if apilado { 0.0 } else { indice as f64 * grueso * (1.0 + sep_barras) };
                let (a, b) = (lado, lado + grueso);
                marcas.push(Marca::Forma {
                    serie: indice,
                    puntos: if plano { vec![(desde, a), (hasta, a), (hasta, b), (desde, b)] } else { vec![(a, h - desde), (b, h - desde), (b, h - hasta), (a, h - hasta)] },
                });
                if plano {
                    valor_en(&mut marcas, hasta + sala * 1.2, (a + b) / 2.0, numero(v), s, indice);
                } else {
                    valor_en(&mut marcas, (a + b) / 2.0, h - hasta - sala * 0.8, numero(v), s, indice);
                }
            }
        }
    } else {
        let x_de = |j: usize| if clase == Clase::Area && cuenta > 1 { w * j as f64 / (cuenta - 1) as f64 } else { banda * (j as f64 + 0.5) };
        // Las áreas, de la última a la primera: la primera serie queda delante, como en Keynote.
        if clase == Clase::Area {
            for indice in (0..series.len()).rev() {
                let valores = &series[indice].valores;
                let arriba = valores.iter().enumerate().map(|(j, v)| (x_de(j), h - lugar(if apilado { suma(series, j, indice + 1) } else { v.unwrap_or(0.0) })));
                let abajo: Vec<Punto> = valores.iter().enumerate().map(|(j, _)| (x_de(j), h - lugar(if apilado { suma(series, j, indice) } else { 0.0 }))).rev().collect();
                let mut puntos: Vec<Punto> = arriba.collect();
                puntos.extend(abajo);
                marcas.push(Marca::Forma { serie: indice, puntos });
            }
        }
        for (indice, s) in series.iter().enumerate() {
            let puntos: Vec<Option<Punto>> = s
                .valores
                .iter()
                .enumerate()
                .map(|(j, v)| presente(*v).map(|v| (x_de(j), h - lugar(if apilado { suma(series, j, indice + 1) } else { v }))))
                .collect();
            if clase == Clase::Linea {
                // Un dato vacío corta la línea.
                let mut tramo: Vec<Punto> = Vec::new();
                for p in puntos.iter().copied().chain(std::iter::once(None)) {
                    if let Some(p) = p {
                        tramo.push(p);
                        continue;
                    }
                    if tramo.len() > 1 {
                        marcas.push(Marca::Linea { serie: indice, puntos: std::mem::take(&mut tramo) });
                    }
                    tramo.clear();
                }
                if s.simbolo {
                    for (x, y) in puntos.iter().flatten() {
                        marcas.push(Marca::Punto { serie: indice, x: *x, y: *y });
                    }
                }
            }
            for (j, p) in puntos.iter().enumerate() {
                if let Some((x, y)) = p {
                    valor_en(&mut marcas, *x, y - sala * 0.9, numero(s.valores.get(j).copied().flatten().unwrap_or(f64::NAN)), s, indice);
                }
            }
        }
    }
    if e.nombres {
        for (j, nombre) in e.categorias.iter().enumerate() {
            let tam = e.tam_categoria;
            let medio = if clase == Clase::Area && cuenta > 1 { w * j as f64 / (cuenta - 1) as f64 } else { banda * (j as f64 + 0.5) };
            marcas.push(if plano {
                Marca::Etiqueta { serie: 0, rol: Rol::Categoria, x: -tam / 2.0, y: medio, texto: nombre.clone(), alinear: Alinear::Fin }
            } else {
                Marca::Etiqueta { serie: 0, rol: Rol::Categoria, x: medio, y: h + tam * 1.1, texto: nombre.clone(), alinear: Alinear::Centro }
            });
        }
    }
    marcas
}

// La leyenda, en su sitio (Keynote la guarda desde el centro del gráfico); el título, encima.
fn extras(e: &Especificacion) -> Vec<Marca> {
    let (w, h) = (e.w, e.h);
    let mut marcas = Vec::new();
    if !e.titulo.is_empty() {
        marcas.push(Marca::Etiqueta { serie: 0, rol: Rol::Titulo, x: w / 2.0, y: -e.tam_titulo, texto: e.titulo.clone(), alinear: Alinear::Centro });
    }
    if let Some(leyenda) = e.leyenda {
        let tam = e.tam_leyenda;
        let ancho = |nombre: &str| tam * 1.5 + nombre.encode_utf16().count() as f64 * tam * 0.55 + tam;
        let usado = e.series.iter().fold(0.0, |s, x| s + ancho(x.nombre.as_deref().unwrap_or("")));
        let mut x = w / 2.0 + leyenda.x + (leyenda.w - usado) / 2.0;
        let y = h / 2.0 + leyenda.y + leyenda.h / 2.0;
        for (indice, s) in e.series.iter().enumerate() {
            let nombre = s.nombre.as_deref().unwrap_or("");
            marcas.push(Marca::Muestra { serie: indice, x, y, tam });
            marcas.push(Marca::Etiqueta { serie: 0, rol: Rol::Leyenda, x: x + tam * 1.5, y, texto: nombre.to_string(), alinear: Alinear::Inicio });
            x += ancho(nombre);
        }
    }
    marcas
}

pub fn disponer_grafico(e: &Especificacion) -> Vec<Marca> {
    let mut marcas = if e.forma.clase == Clase::Pastel { tarta(e) } else { ejes(e) };
    marcas.extend(extras(e));
    marcas
}

pub struct Tabla {
    pub categorias: Vec<String>,
    pub series: Vec<Serie>,
}

/// La tabla de un gráfico, en series: por columnas o por filas, según lo guarde (el dato vacío, `None`).
pub fn series_de(filas: &[Vec<Option<f64>>], nombres_filas: &[String], nombres_columnas: &[String], por_fila: bool) -> Tabla {
    if por_fila {
        return Tabla {
            categorias: nombres_columnas.to_vec(),
            series: filas
                .iter()
                .enumerate()
                .map(|(i, valores)| Serie { nombre: nombres_filas.get(i).cloned(), valores: valores.clone(), ..Serie::default() })
                .collect(),
        };
    }
    Tabla {
        categorias: nombres_filas.to_vec(),
        series: nombres_columnas
            .iter()
            .enumerate()
            .map(|(c, nombre)| Serie {
                nombre: Some(nombre.clone()),
                valores: filas.iter().map(|f| f.get(c).copied().flatten()).collect(),
                ..Serie::default()
            })
            .collect(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn aprox(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn escala_bonita_da_cuatro_divisiones_redondas() {
        let casos = [
            (0.0, 45.0, 0.0, 60.0, 20.0),
            (-3.0, 8.0, -5.0, 10.0, 5.0),
            (0.2, 0.9, 0.0, 1.0, 0.25),
            (0.0, 1000.0, 0.0, 1000.0, 250.0),
            (0.0, 0.003, 0.0, 0.003, 0.001),
            (5.0, 500_000.0, 0.0, 600_000.0, 200_000.0),
            // Sin datos (Infinity, -Infinity) o todos en cero: el tramo de 1.
            (f64::INFINITY, f64::NEG_INFINITY, 0.0, 0.0, 0.25),
            (0.0, 0.0, 0.0, 0.0, 0.25),
        ];
        for (bajo, alto, min, max, paso) in casos {
            let e = escala_bonita(bajo, alto);
            assert!(e.min == min && e.max == max && e.paso == paso, "{bajo} {alto}: {} {} {}", e.min, e.max, e.paso);
        }
    }

    #[test]
    fn series_de_por_columnas_y_por_filas() {
        let filas = vec![vec![Some(1.0), Some(8.0)], vec![Some(2.0)], vec![Some(3.0), Some(6.0)]];
        let nf = vec!["Ene".to_string(), "Feb".to_string(), "Mar".to_string()];
        let nc = vec!["A".to_string(), "B".to_string()];
        let t = series_de(&filas, &nf, &nc, false);
        assert_eq!(t.categorias, nf);
        assert_eq!(t.series[1].valores, vec![Some(8.0), None, Some(6.0)], "el hueco es un dato vacío");
        assert_eq!(t.series[0].nombre.as_deref(), Some("A"));
        let t = series_de(&filas, &nf, &nc, true);
        assert_eq!(t.categorias, nc);
        assert_eq!(t.series.len(), 3);
        assert_eq!(t.series[2].nombre.as_deref(), Some("Mar"));
        assert_eq!(t.series[1].valores, vec![Some(2.0)]);
    }

    fn especificacion(clase: Clase, series: Vec<Serie>, categorias: &[&str]) -> Especificacion {
        Especificacion {
            forma: Forma { clase, apilado: false, dona: false },
            w: 400.0,
            h: 200.0,
            categorias: categorias.iter().map(|c| c.to_string()).collect(),
            series,
            dataset: 0,
            inicio: None,
            interior: None,
            sep_barras: None,
            sep_juegos: None,
            rejilla: true,
            nombres: true,
            titulo: String::new(),
            leyenda: None,
            tam_valor: 12.0,
            tam_categoria: 12.0,
            tam_titulo: 18.0,
            tam_leyenda: 12.0,
        }
    }

    #[test]
    fn dispone_columnas_con_su_rejilla_sus_valores_y_sus_nombres() {
        let s = Serie { nombre: Some("A".into()), valores: vec![Some(10.0), Some(20.0)], etiquetas: true, ..Serie::default() };
        let marcas = disponer_grafico(&especificacion(Clase::Columna, vec![s], &["Uno", "Dos"]));
        let reglas = marcas.iter().filter(|m| matches!(m, Marca::Regla { .. })).count();
        assert_eq!(reglas, 5, "de 0 a 20 en pasos de 5");
        let formas: Vec<_> = marcas.iter().filter_map(|m| if let Marca::Forma { puntos, .. } = m { Some(puntos.clone()) } else { None }).collect();
        assert_eq!(formas.len(), 2);
        // La segunda columna llega al tope de la zona de dibujo (y = 0).
        assert!(aprox(formas[1][2].1, 0.0));
        let textos: Vec<_> = marcas.iter().filter_map(|m| if let Marca::Etiqueta { texto, .. } = m { Some(texto.as_str()) } else { None }).collect();
        assert_eq!(textos, vec!["10", "20", "Uno", "Dos"]);
        // Los números de JavaScript: el segundo valor sale por encima del marco, con su resto de coma flotante.
        assert!(marcas.iter().any(|m| matches!(m, Marca::Etiqueta { y, texto, .. } if texto == "20" && *y == -9.600000000000001)));
        assert!(marcas.iter().any(|m| matches!(m, Marca::Etiqueta { y, texto, .. } if texto == "10" && *y == 90.4)));
    }

    #[test]
    fn la_torta_da_una_porcion_por_valor_y_su_porcentaje() {
        let series = (0..4)
            .map(|i| Serie { nombre: Some(format!("S{i}")), valores: vec![Some([45.0, 15.0, 30.0, 10.0][i])], etiquetas: true, porcentaje: true, ..Serie::default() })
            .collect();
        let mut e = especificacion(Clase::Pastel, series, &["Ventas"]);
        e.w = 200.0;
        e.h = 200.0;
        let marcas = disponer_grafico(&e);
        assert_eq!(marcas.iter().filter(|m| matches!(m, Marca::Forma { .. })).count(), 4);
        let textos: Vec<_> = marcas.iter().filter_map(|m| if let Marca::Etiqueta { texto, .. } = m { Some(texto.as_str()) } else { None }).collect();
        assert_eq!(textos, vec!["45%", "15%", "30%", "10%"]);
    }

    #[test]
    fn un_dato_vacio_corta_la_linea_y_un_paso_nulo_no_cuelga() {
        let s = Serie { nombre: Some("B".into()), valores: vec![Some(1.0), None, Some(3.0), Some(4.0)], simbolo: true, ..Serie::default() };
        let marcas = disponer_grafico(&especificacion(Clase::Linea, vec![s], &["a", "b", "c", "d"]));
        // Solo el tramo de dos puntos es una línea; el punto solo no.
        assert_eq!(marcas.iter().filter(|m| matches!(m, Marca::Linea { .. })).count(), 1);
        assert_eq!(marcas.iter().filter(|m| matches!(m, Marca::Punto { .. })).count(), 3);
        // Un dato diminuto da un paso de cero: la rejilla se corta sola.
        let s = Serie { valores: vec![Some(5e-324)], ..Serie::default() };
        let marcas = disponer_grafico(&especificacion(Clase::Columna, vec![s], &["x"]));
        assert!(marcas.iter().filter(|m| matches!(m, Marca::Regla { .. })).count() <= MAX_RAYAS);
    }
}
