//! Compartir una pestaña en Mac (decisión 86): ScreenCaptureKit captura un trozo de una ventana propia usando
//! `getCurrentProcessShareableContent` (solo ventanas del propio proceso, sin pedir permiso de grabar pantalla por TCC).
//! Cada cuadro llega como un `IOSurface` y se asigna sin copiar a una `CALayer` encima de la ventana de destino: la
//! proyección entera, o (V9) un rectángulo de la principal, en una vista que deja pasar el ratón a la página de debajo.
//! Todas las funciones públicas corren en el hilo principal.
use super::Recorte;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use manna_servidor::bloquear;
use objc2::{
    class, define_class, msg_send,
    rc::Retained,
    ClassType,
    runtime::{AnyObject, ProtocolObject},
    AllocAnyThread,
};
use objc2_app_kit::{NSResponder, NSView};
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
    /// El recorte del origen, su escala y el ancho máximo de los cuadros.
    recorte: Option<(Recorte, f64, u32)>,
    /// El rectángulo de la ventana de destino y su escala; `None`, la ventana entera.
    donde: Option<(Recorte, f64)>,
    captura: Option<Captura>,
    capa: Option<Capa>,
}

impl Estado {
    const fn nuevo() -> Self {
        Self { turno: 0, activa: false, origen: 0, destino: 0, recorte: None, donde: None, captura: None, capa: None }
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

// unsafe: subclase de `NSView` sin campos propios; `hitTest:` devuelve nulo para que el ratón llegue a la página de debajo.
define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "MannaVistaDeEspejo"]
    struct VistaEspejo;

    impl VistaEspejo {
        #[unsafe(method(hitTest:))]
        fn sin_raton(&self, _punto: CGPoint) -> *mut NSView {
            std::ptr::null_mut()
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

fn configuracion((r, escala, tope): (Recorte, f64, u32)) -> Retained<SCStreamConfiguration> {
    // La ventana principal usa `TitleBarStyle::Transparent`: la vista web ocupa toda la ventana y no se suma barra de título.
    let (x, y) = (f64::from(r.x) / escala, f64::from(r.y) / escala);
    let (ancho, alto) = (f64::from(r.ancho) / escala, f64::from(r.alto) / escala);
    // Se topa el ancho (1920 px como en E1, o el del espejo) sin deformar la proporción.
    let factor = (f64::from(tope) / f64::from(r.ancho)).min(1.0);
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

/// El `contentView` de una ventana viva de Tauri, en el hilo principal.
unsafe fn contenido_de(ventana: *mut c_void) -> Result<*mut AnyObject, String> {
    let contenido: *mut AnyObject = msg_send![ventana as *mut AnyObject, contentView];
    if contenido.is_null() { Err("la ventana no tiene contentView".into()) } else { Ok(contenido) }
}

/// El marco de `donde` (píxeles físicos desde arriba a la izquierda) en puntos de `contenido`, que puede no estar volteado.
unsafe fn marco_de(contenido: *mut AnyObject, (r, escala): (Recorte, f64)) -> CGRect {
    let caja: CGRect = msg_send![contenido, bounds];
    let volteado: bool = msg_send![contenido, isFlipped];
    let (x, y) = (f64::from(r.x) / escala, f64::from(r.y) / escala);
    let (ancho, alto) = (f64::from(r.ancho) / escala, f64::from(r.alto) / escala);
    let y = if volteado { y } else { caja.size.height - y - alto };
    CGRect::new(CGPoint::new(x, y), CGSize::new(ancho, alto))
}

/// Crea la vista de la imagen encima de todo en el `contentView` de `destino`, con ajuste sin deformar. Sin `donde`, la
/// ventana entera con fondo negro (la proyección); con `donde`, ese rectángulo, transparente hasta el primer cuadro y sin
/// quitarle el ratón a la página (el espejo del Control).
fn crear_capa(destino: *mut c_void, donde: Option<(Recorte, f64)>) -> Result<Capa, String> {
    // unsafe: `destino` es un `NSWindow` vivo de Tauri en el hilo principal; AppKit y `CALayer` se crean aquí.
    unsafe {
        let contenido = contenido_de(destino)?;
        let (clase, marco) = match donde {
            Some(d) => (VistaEspejo::class(), marco_de(contenido, d)),
            None => (class!(NSView), msg_send![contenido, bounds]),
        };
        let vista: *mut AnyObject = msg_send![clase, alloc];
        let vista: *mut AnyObject = msg_send![vista, initWithFrame: marco];
        let Some(vista) = Retained::from_raw(vista) else {
            return Err("no se pudo crear la vista para la captura".into());
        };
        let _: () = msg_send![&*vista, setWantsLayer: true];
        // Sin `donde`, ancho y alto flexibles; con él, pegada arriba (si no está volteada, el margen de abajo es el flexible).
        let volteado: bool = msg_send![contenido, isFlipped];
        let ajuste: usize = if donde.is_none() { 18 } else if volteado { 0 } else { 8 };
        let _: () = msg_send![&*vista, setAutoresizingMask: ajuste];
        let _: () = msg_send![contenido, addSubview: &*vista];
        let capa_raw: *mut CALayer = msg_send![&*vista, layer];
        let Some(capa) = Retained::retain(capa_raw) else {
            let _: () = msg_send![&*vista, removeFromSuperview];
            return Err("la vista de captura no creó su CALayer".into());
        };
        capa.setContentsGravity(kCAGravityResizeAspect);
        if donde.is_none() {
            let negro: *mut AnyObject = msg_send![class!(NSColor), blackColor];
            let negro: *mut c_void = msg_send![negro, CGColor];
            let _: () = msg_send![&*capa, setBackgroundColor: negro];
        }
        Ok(Capa { vista, capa })
    }
}

/// Para el stream y quita la capa de la ventana de proyección. Solo en el hilo principal.
fn limpiar(e: &mut Estado) {
    e.turno = e.turno.wrapping_add(1);
    e.activa = false;
    e.recorte = None;
    e.donde = None;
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
    let motivo = motivo.to_string();
    DispatchQueue::main().exec_async(move || {
        let mut e = bloquear(&ESTADO);
        if e.turno == turno {
            limpiar(&mut e);
            drop(e);
            super::avisar(motivo);
        }
    });
}

fn escala_de(ventana: &tauri::Window) -> Result<f64, String> {
    let escala = ventana.scale_factor().map_err(|e| format!("no se pudo leer la escala de la ventana: {e}"))?;
    if escala.is_finite() && escala > 0.0 { Ok(escala) } else { Err("escala de ventana no válida".into()) }
}

/// Empieza a capturar `recorte` de la ventana `origen` y lo pinta encima de todo en `destino` (entera, o en `donde`),
/// ajustado sin deformar y centrado. Si ya captura entre las mismas ventanas, solo cambia el recorte y el sitio (repetir
/// lo mismo no hace nada). En el hilo principal.
pub fn empezar(origen: &tauri::Window, recorte: Recorte, destino: &tauri::Window, donde: Option<Recorte>) -> Result<(), String> {
    if recorte.ancho == 0 || recorte.alto == 0 || donde.is_some_and(|d| d.ancho == 0 || d.alto == 0) {
        return Err("el recorte de captura está vacío".into());
    }
    let escala = escala_de(origen)?;
    let donde = match donde {
        Some(d) => Some((d, escala_de(destino)?)),
        None => None,
    };
    let ns_origen = origen.ns_window().map_err(|e| format!("sin la ventana de origen en Mac: {e}"))?;
    let ns_destino = destino.ns_window().map_err(|e| format!("sin la ventana de destino en Mac: {e}"))?;
    // unsafe: `ns_origen` es el `NSWindow` vivo de `origen`, en el hilo principal.
    let numero: isize = unsafe { msg_send![ns_origen as *mut AnyObject, windowNumber] };
    let destino = ns_destino as usize;
    // El espejo es pequeño: sus cuadros, del ancho en que se pintan (menos trabajo para el sistema).
    let pedido = (recorte, escala, donde.map_or(1920, |(d, _)| d.ancho.clamp(1, 1920)));

    let turno = {
        let mut e = bloquear(&ESTADO);
        if e.activa && e.origen == numero && e.destino == destino && e.donde.is_some() == donde.is_some() {
            if e.recorte != Some(pedido) {
                e.recorte = Some(pedido);
                if let Some(c) = e.captura.as_ref() {
                    // unsafe: `SCStream` vivo y configuración válida.
                    unsafe { c.stream.updateConfiguration_completionHandler(&configuracion(pedido), None) };
                }
            }
            if let (Some(d), Some(c)) = (donde.filter(|d| e.donde != Some(*d)), e.capa.as_ref()) {
                // unsafe: la vista retenida y el `contentView` vivo de `destino`, en el hilo principal.
                unsafe {
                    let marco = marco_de(contenido_de(ns_destino)?, d);
                    let _: () = msg_send![&*c.vista, setFrame: marco];
                }
                e.donde = Some(d);
            }
            return Ok(());
        }
        if e.activa || e.captura.is_some() || e.capa.is_some() {
            limpiar(&mut e);
        }
        let capa = crear_capa(ns_destino, donde)?;
        e.turno = e.turno.wrapping_add(1);
        e.activa = true;
        e.origen = numero;
        e.destino = destino;
        e.recorte = Some(pedido);
        e.donde = donde;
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
        let Some(inicial) = pedido else { return };
        // unsafe: `contenido` es un `SCShareableContent` vivo durante el callback.
        let ventanas = unsafe { contenido.windows() };
        // unsafe: cada elemento de `ventanas` es un `SCWindow` válido.
        let Some(propia) = ventanas.iter().find(|w| unsafe { w.windowID() } as isize == numero) else {
            return abortar(turno, &format!("la ventana {numero} no está entre las {} propias", ventanas.count()));
        };
        // unsafe: creación y enlace de `SCContentFilter`, `SCStream` y `Salida` con objetos válidos.
        let (stream, salida) = unsafe {
            let filtro = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &propia);
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filtro, &configuracion(inicial), None);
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
        if let Some(actual) = e.recorte {
            if actual != inicial {
                // unsafe: `SCStream` recién creado y configuración válida.
                unsafe { stream.updateConfiguration_completionHandler(&configuracion(actual), None) };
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
