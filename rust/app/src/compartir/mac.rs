//! Compartir una pestaña en Mac (decisión 86): ScreenCaptureKit captura el trozo de la ventana principal donde está la
//! pestaña usando `getCurrentProcessShareableContent` (solo ventanas del propio proceso, sin pedir permiso de grabar
//! pantalla por TCC). Cada cuadro llega como un `IOSurface` y se asigna sin copiar a una `CALayer` encima de la
//! proyección. Todas las funciones públicas corren en el hilo principal.
use super::Recorte;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use manna_servidor::bloquear;
use objc2::{
    class, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    AllocAnyThread,
};
use objc2_core_foundation::{CFArray, CGPoint, CGRect, CGSize};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::CVPixelBufferGetIOSurface;
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSObject, NSObjectProtocol, NSString};
use objc2_quartz_core::{kCAGravityResizeAspect, CALayer, CATransaction};
use objc2_screen_capture_kit::{
    SCContentFilter, SCFrameStatus, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamFrameInfoStatus, SCStreamOutput, SCStreamOutputType,
};
use std::{ffi::c_void, sync::Mutex};

struct Captura {
    stream: Retained<SCStream>,
    _salida: Retained<Salida>,
}
// unsafe: `SCStream` y su delegado solo se tocan de forma sincronizada bajo `ESTADO`.
unsafe impl Send for Captura {}

struct Capa {
    vista: Retained<AnyObject>,
    capa: Retained<CALayer>,
}
// unsafe: las vistas de AppKit y `CALayer` solo se crean, muestran y quitan en el hilo principal.
unsafe impl Send for Capa {}

struct Estado {
    /// Turno de captura; sube en cada arranque nuevo y al parar, para descartar avisos viejos de ScreenCaptureKit.
    turno: u64,
    activa: bool,
    origen: isize,
    destino: usize,
    recorte: Option<(Recorte, f64)>,
    captura: Option<Captura>,
    capa: Option<Capa>,
}

impl Estado {
    const fn nuevo() -> Self {
        Self { turno: 0, activa: false, origen: 0, destino: 0, recorte: None, captura: None, capa: None }
    }
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado::nuevo());

// unsafe: subclase simple de `NSObject` sin campos propios para recibir los cuadros de ScreenCaptureKit.
define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MannaSalidaDeCaptura"]
    struct Salida;

    unsafe impl NSObjectProtocol for Salida {}

    unsafe impl SCStreamOutput for Salida {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        unsafe fn salida(&self, _stream: &SCStream, cuadro: &CMSampleBuffer, tipo: SCStreamOutputType) {
            if tipo == SCStreamOutputType::Screen {
                pintar(cuadro);
            }
        }
    }
);

fn pintar(cuadro: &CMSampleBuffer) {
    // Solo los cuadros «completos» traen imagen nueva; los demás repiten la anterior.
    // unsafe: `cuadro` es un `CMSampleBuffer` vivo durante `SCStreamOutput`; sus adjuntos son diccionarios `NSDictionary`.
    let completo = unsafe {
        cuadro
            .sample_attachments_array(false)
            .and_then(|a| {
                let lista = &*(&*a as *const CFArray).cast::<NSArray<NSDictionary<NSString, AnyObject>>>();
                lista.firstObject()
            })
            .and_then(|d| d.objectForKey(SCStreamFrameInfoStatus))
            .and_then(|v| v.downcast::<NSNumber>().ok())
            .is_some_and(|n| n.integerValue() == SCFrameStatus::Complete.0)
    };
    if !completo {
        return;
    }
    // unsafe: `cuadro` sigue vivo durante la llamada de `SCStreamOutput`.
    let Some(imagen) = (unsafe { cuadro.image_buffer() }) else { return };
    let Some(superficie) = CVPixelBufferGetIOSurface(Some(&imagen)) else { return };
    let capa = {
        let e = bloquear(&ESTADO);
        if !e.activa {
            return;
        }
        e.capa.as_ref().map(|c| c.capa.clone())
    };
    let Some(capa) = capa else { return };
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    // unsafe: `IOSurfaceRef` es un objeto válido para `CALayer.contents` y CoreAnimation lo retiene.
    unsafe { capa.setContents(Some(&*(&*superficie as *const _ as *const AnyObject))) };
    CATransaction::commit();
}

fn configuracion(r: Recorte, escala: f64) -> Retained<SCStreamConfiguration> {
    // La ventana principal usa `TitleBarStyle::Transparent`: la vista web ocupa toda la ventana y no se suma barra de título.
    let (x, y) = (f64::from(r.x) / escala, f64::from(r.y) / escala);
    let (ancho, alto) = (f64::from(r.ancho) / escala, f64::from(r.alto) / escala);
    // En pantallas Retina se topa el ancho a 1920 px (como en E1) sin deformar la proporción.
    let factor = (1920.0 / f64::from(r.ancho)).min(1.0);
    let ancho_px = (f64::from(r.ancho) * factor).round().max(1.0) as usize;
    let alto_px = (f64::from(r.alto) * factor).round().max(1.0) as usize;
    // unsafe: métodos de `SCStreamConfiguration` sobre una instancia recién creada.
    unsafe {
        let c = SCStreamConfiguration::new();
        c.setSourceRect(CGRect::new(CGPoint::new(x, y), CGSize::new(ancho, alto)));
        c.setWidth(ancho_px);
        c.setHeight(alto_px);
        c.setMinimumFrameInterval(CMTime::new(1, 60));
        c.setQueueDepth(5);
        c.setShowsCursor(false);
        c.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
        c
    }
}

/// Crea una `NSView` con capa negra y ajuste sin deformar encima de todo en el `contentView` de `proyeccion`.
fn crear_capa(proyeccion: *mut c_void) -> Result<Capa, String> {
    // unsafe: `proyeccion` es un `NSWindow` vivo de Tauri en el hilo principal; AppKit y `CALayer` se crean aquí.
    unsafe {
        let contenido: *mut AnyObject = msg_send![proyeccion as *mut AnyObject, contentView];
        if contenido.is_null() {
            return Err("la ventana de proyección no tiene contentView".into());
        }
        let marco: CGRect = msg_send![contenido, bounds];
        let vista: *mut AnyObject = msg_send![class!(NSView), alloc];
        let vista: *mut AnyObject = msg_send![vista, initWithFrame: marco];
        let Some(vista) = Retained::from_raw(vista) else {
            return Err("no se pudo crear la vista para la captura".into());
        };
        let _: () = msg_send![&*vista, setWantsLayer: true];
        let _: () = msg_send![&*vista, setAutoresizingMask: 18usize]; // ancho y alto flexibles
        let _: () = msg_send![contenido, addSubview: &*vista];
        let capa_raw: *mut CALayer = msg_send![&*vista, layer];
        let Some(capa) = Retained::retain(capa_raw) else {
            let _: () = msg_send![&*vista, removeFromSuperview];
            return Err("la vista de captura no creó su CALayer".into());
        };
        capa.setContentsGravity(kCAGravityResizeAspect);
        let negro: *mut AnyObject = msg_send![class!(NSColor), blackColor];
        let negro: *mut c_void = msg_send![negro, CGColor];
        let _: () = msg_send![&*capa, setBackgroundColor: negro];
        Ok(Capa { vista, capa })
    }
}

/// Para el stream y quita la capa de la ventana de proyección. Solo en el hilo principal.
fn limpiar(e: &mut Estado) {
    e.turno = e.turno.wrapping_add(1);
    e.activa = false;
    e.recorte = None;
    if let Some(c) = e.captura.take() {
        // unsafe: `SCStream` vivo que nosotros arrancamos.
        unsafe { c.stream.stopCaptureWithCompletionHandler(None) };
    }
    if let Some(c) = e.capa.take() {
        // unsafe: `CALayer` y `NSView` retenidos, tocados en el hilo principal.
        unsafe {
            c.capa.setContents(None);
            let _: () = msg_send![&*c.vista, removeFromSuperview];
        }
    }
}

/// Si el arranque asíncrono falla, avisa y quita la capa negra en el hilo principal si sigue siendo el mismo turno.
fn abortar(turno: u64, motivo: &str) {
    eprintln!("No se pudo compartir la pestaña en Mac: {motivo}");
    DispatchQueue::main().exec_async(move || {
        let mut e = bloquear(&ESTADO);
        if e.turno == turno {
            limpiar(&mut e);
        }
    });
}

/// Empieza a capturar `recorte` de la ventana `principal` y lo pinta encima de todo en la ventana `proyeccion`, ajustado
/// sin deformar y centrado. Si ya captura, solo cambia el recorte (repetir el mismo no hace nada). En el hilo principal.
pub fn empezar(principal: &tauri::Window, proyeccion: &tauri::Window, recorte: Recorte) -> Result<(), String> {
    if recorte.ancho == 0 || recorte.alto == 0 {
        return Err("el recorte de captura está vacío".into());
    }
    let escala = principal.scale_factor().map_err(|e| format!("no se pudo leer la escala de la ventana: {e}"))?;
    if !escala.is_finite() || escala <= 0.0 {
        return Err("escala de ventana no válida".into());
    }
    let ns_principal = principal.ns_window().map_err(|e| format!("sin ventana principal en Mac: {e}"))?;
    let ns_proyeccion = proyeccion.ns_window().map_err(|e| format!("sin ventana de proyección en Mac: {e}"))?;
    // unsafe: `ns_principal` es el `NSWindow` vivo de `principal`, en el hilo principal.
    let numero: isize = unsafe { msg_send![ns_principal as *mut AnyObject, windowNumber] };
    let destino = ns_proyeccion as usize;

    let turno = {
        let mut e = bloquear(&ESTADO);
        if e.activa && e.origen == numero && e.destino == destino {
            if e.recorte == Some((recorte, escala)) {
                return Ok(());
            }
            e.recorte = Some((recorte, escala));
            if let Some(c) = e.captura.as_ref() {
                // unsafe: `SCStream` vivo y configuración válida.
                unsafe { c.stream.updateConfiguration_completionHandler(&configuracion(recorte, escala), None) };
            }
            return Ok(());
        }
        if e.activa || e.captura.is_some() || e.capa.is_some() {
            limpiar(&mut e);
        }
        let capa = crear_capa(ns_proyeccion)?;
        e.turno = e.turno.wrapping_add(1);
        e.activa = true;
        e.origen = numero;
        e.destino = destino;
        e.recorte = Some((recorte, escala));
        e.capa = Some(capa);
        e.turno
    };

    let listo = RcBlock::new(move |contenido: *mut SCShareableContent, error: *mut NSError| {
        // unsafe: `contenido` y `error` son nulos o punteros válidos de ScreenCaptureKit durante la llamada.
        let (contenido, error) = unsafe { (contenido.as_ref(), error.as_ref()) };
        let Some(contenido) = contenido else {
            let detalle = error.map(|e| e.localizedDescription().to_string()).unwrap_or_else(|| "sin detalle".into());
            return abortar(turno, &format!("sin contenido ({detalle})"));
        };
        let pedido = {
            let e = bloquear(&ESTADO);
            if !e.activa || e.turno != turno {
                return;
            }
            e.recorte
        };
        let Some((recorte_inicial, escala_inicial)) = pedido else { return };
        // unsafe: `contenido` es un `SCShareableContent` vivo durante el callback.
        let ventanas = unsafe { contenido.windows() };
        // unsafe: cada elemento de `ventanas` es un `SCWindow` válido.
        let Some(propia) = ventanas.iter().find(|w| unsafe { w.windowID() } as isize == numero) else {
            return abortar(turno, &format!("la ventana {numero} no está entre las {} propias", ventanas.count()));
        };
        // unsafe: creación y enlace de `SCContentFilter`, `SCStream` y `Salida` con objetos válidos.
        let (stream, salida) = unsafe {
            let filtro = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &propia);
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filtro, &configuracion(recorte_inicial, escala_inicial), None);
            let salida: Retained<Salida> = msg_send![Salida::alloc(), init];
            if let Err(err) = stream.addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*salida),
                SCStreamOutputType::Screen,
                Some(DispatchQueue::main()),
            ) {
                return abortar(turno, &err.localizedDescription().to_string());
            }
            (stream, salida)
        };
        let mut e = bloquear(&ESTADO);
        if !e.activa || e.turno != turno {
            return;
        }
        if let Some((r_actual, es_actual)) = e.recorte {
            if (r_actual, es_actual) != (recorte_inicial, escala_inicial) {
                // unsafe: `SCStream` recién creado y configuración válida.
                unsafe { stream.updateConfiguration_completionHandler(&configuracion(r_actual, es_actual), None) };
            }
        }
        // unsafe: arranca el `SCStream`; el bloque maneja un posible `NSError` válido durante su llamada.
        unsafe {
            stream.startCaptureWithCompletionHandler(Some(&RcBlock::new(move |err: *mut NSError| {
                // `err` es nulo o un `NSError` válido durante la llamada (dentro del `unsafe` de arriba).
                if let Some(err) = err.as_ref() {
                    abortar(turno, &err.localizedDescription().to_string());
                }
            })));
        }
        e.captura = Some(Captura { stream, _salida: salida });
    });
    // unsafe: llamada de clase de `SCShareableContent` con un `RcBlock` válido.
    unsafe { SCShareableContent::getCurrentProcessShareableContentWithCompletionHandler(&listo) };
    Ok(())
}

/// Esconde o vuelve a mostrar la imagen sin parar la captura.
pub fn mostrar(visible: bool) {
    let e = bloquear(&ESTADO);
    if let Some(capa) = e.capa.as_ref() {
        // unsafe: `vista` es un `NSView` retenido, tocado en el hilo principal.
        unsafe {
            let _: () = msg_send![&*capa.vista, setHidden: !visible];
        }
    }
}

/// Para la captura y quita la imagen. Sin captura, no hace nada.
pub fn parar() {
    let mut e = bloquear(&ESTADO);
    if !e.activa && e.captura.is_none() && e.capa.is_none() {
        return;
    }
    limpiar(&mut e);
}
