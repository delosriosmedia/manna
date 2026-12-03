// Compartir una pestaña en Mac (decisión 86). ScreenCaptureKit captura el trozo de la ventana principal donde está
// la pestaña. Lo hace con getCurrentProcessShareableContent, que da lo que el propio proceso puede capturar «sin el
// permiso del usuario por TCC» (cabecera de SCShareableContent). Cada cuadro llega como un IOSurface y se pone, sin
// copiarlo, como contenido de una capa nativa encima de la proyección. Todo corre en el hilo principal.
use std::{
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::Instant,
};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{class, define_class, msg_send, rc::Retained, runtime::{AnyObject, ProtocolObject}, AllocAnyThread};
use objc2_core_foundation::{CFArray, CGPoint, CGRect, CGSize};
use objc2_core_media::{CMClock, CMSampleBuffer, CMTime};
use objc2_core_video::CVPixelBufferGetIOSurface;
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSObject, NSObjectProtocol, NSString};
use objc2_quartz_core::{kCAGravityResizeAspect, CALayer, CATransaction};
use objc2_screen_capture_kit::{
    SCContentFilter, SCFrameStatus, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamFrameInfoStatus, SCStreamOutput, SCStreamOutputType,
};

/// Lo que se captura, en puntos y en coordenadas de la ventana (origen arriba a la izquierda, con la barra de título).
#[derive(Clone, Copy)]
pub struct Recorte {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
    pub escala: f64,
}

struct Captura {
    stream: Retained<SCStream>,
    _salida: Retained<Salida>,
}
// El SCStream se puede usar desde cualquier hilo; aquí solo se toca en el principal.
unsafe impl Send for Captura {}
struct Capa(*mut CALayer);
unsafe impl Send for Capa {}

static CAPTURA: Mutex<Option<Captura>> = Mutex::new(None);
static CAPA: Mutex<Option<Capa>> = Mutex::new(None);
static PAUSADA: AtomicBool = AtomicBool::new(false);
static CUADROS: AtomicU64 = AtomicU64::new(0);
static RETRASO_US: AtomicU64 = AtomicU64::new(0);
static DESDE: Mutex<Option<Instant>> = Mutex::new(None);
static MUESTRA: AtomicBool = AtomicBool::new(false);

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MannaE1SalidaDeCaptura"]
    struct Salida;

    unsafe impl NSObjectProtocol for Salida {}

    unsafe impl SCStreamOutput for Salida {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        unsafe fn salida(&self, _stream: &SCStream, cuadro: &CMSampleBuffer, tipo: SCStreamOutputType) {
            if tipo == SCStreamOutputType::Screen {
                unsafe { pintar(cuadro) };
            }
        }
    }
);

unsafe fn pintar(cuadro: &CMSampleBuffer) {
    // Solo los cuadros «completos» traen imagen nueva; los demás repiten la anterior.
    let completo = cuadro
        .sample_attachments_array(false)
        .and_then(|a| unsafe { &*(&*a as *const CFArray).cast::<NSArray<NSDictionary<NSString, AnyObject>>>() }.firstObject())
        .and_then(|d| d.objectForKey(unsafe { SCStreamFrameInfoStatus }))
        .and_then(|v| v.downcast::<NSNumber>().ok())
        .is_some_and(|n| n.integerValue() == SCFrameStatus::Complete.0);
    if !completo || PAUSADA.load(Ordering::Relaxed) {
        return;
    }
    let Some(imagen) = (unsafe { cuadro.image_buffer() }) else { return };
    let Some(superficie) = CVPixelBufferGetIOSurface(Some(&imagen)) else { return };
    let Some(capa) = CAPA.lock().unwrap().as_ref().map(|c| c.0) else { return };
    if !MUESTRA.swap(true, Ordering::Relaxed) {
        muestra(&superficie);
    }
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    unsafe { (*capa).setContents(Some(&*(&*superficie as *const _ as *const AnyObject))) };
    CATransaction::commit();

    // Medidas: cuadros pintados y retraso desde que se tomó el cuadro, cada 5 s.
    let ahora = unsafe { CMClock::host_time_clock().time().seconds() };
    let tomado = unsafe { cuadro.presentation_time_stamp().seconds() };
    CUADROS.fetch_add(1, Ordering::Relaxed);
    RETRASO_US.fetch_add(((ahora - tomado).max(0.0) * 1e6) as u64, Ordering::Relaxed);
    let mut desde = DESDE.lock().unwrap();
    let t = desde.get_or_insert_with(Instant::now);
    if t.elapsed().as_secs_f64() >= 5.0 {
        let n = CUADROS.swap(0, Ordering::Relaxed);
        let r = RETRASO_US.swap(0, Ordering::Relaxed);
        crate::marca("compartir_cuadros", &format!("fps={:.1} retraso_ms={:.1}", n as f64 / t.elapsed().as_secs_f64(), r as f64 / n.max(1) as f64 / 1000.0));
        *t = Instant::now();
    }
}

// Para comprobar el recorte sin mirar la pantalla: el color de dos puntos del primer cuadro.
fn muestra(s: &objc2_io_surface::IOSurfaceRef) {
    unsafe {
        s.lock(objc2_io_surface::IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
        let (base, fila, ancho, alto) = (s.base_address().as_ptr() as *const u8, s.bytes_per_row(), s.width(), s.height());
        let color = |x: usize, y: usize| {
            let p = base.add(y * fila + x * 4); // BGRA
            format!("#{:02x}{:02x}{:02x}", *p.add(2), *p.add(1), *p)
        };
        crate::marca("compartir_muestra", &format!("tam={ancho}x{alto} arriba={} centro={}", color(4, 4), color(ancho / 2, alto / 2)));
        s.unlock(objc2_io_surface::IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
    }
}

fn configuracion(r: Recorte) -> Retained<SCStreamConfiguration> {
    unsafe {
        let c = SCStreamConfiguration::new();
        c.setSourceRect(CGRect::new(CGPoint::new(r.x, r.y), CGSize::new(r.ancho, r.alto)));
        c.setWidth((r.ancho * r.escala) as usize);
        c.setHeight((r.alto * r.escala) as usize);
        c.setMinimumFrameInterval(CMTime::new(1, 60));
        c.setQueueDepth(5);
        c.setShowsCursor(false);
        c.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
        c
    }
}

/// La capa encima de la proyección, creada la primera vez. `proyeccion` es su NSWindow.
fn capa(proyeccion: *mut c_void, visible: bool) {
    let mut guardada = CAPA.lock().unwrap();
    if guardada.is_none() {
        unsafe {
            let contenido: *mut AnyObject = msg_send![proyeccion as *mut AnyObject, contentView];
            let marco: CGRect = msg_send![contenido, bounds];
            let vista: *mut AnyObject = msg_send![class!(NSView), alloc];
            let vista: *mut AnyObject = msg_send![vista, initWithFrame: marco];
            let _: () = msg_send![vista, setWantsLayer: true];
            let _: () = msg_send![vista, setAutoresizingMask: 18usize]; // ancho y alto flexibles
            let _: () = msg_send![contenido, addSubview: vista];
            let c: *mut CALayer = msg_send![vista, layer];
            (*c).setContentsGravity(kCAGravityResizeAspect);
            let negro: *mut AnyObject = msg_send![class!(NSColor), blackColor];
            let negro: *mut c_void = msg_send![negro, CGColor];
            let _: () = msg_send![c, setBackgroundColor: negro];
            *guardada = Some(Capa(c));
        }
    }
    let c = guardada.as_ref().unwrap().0;
    unsafe {
        let vista: *mut AnyObject = msg_send![c, delegate];
        let _: () = msg_send![vista, setHidden: !visible];
        if !visible {
            (*c).setContents(None);
        }
    }
}

/// Empieza a compartir (o actualiza el recorte si ya se comparte). `ventana` es el NSWindow principal.
pub fn empezar(ventana: *mut c_void, proyeccion: *mut c_void, r: Recorte) {
    if let Some(c) = CAPTURA.lock().unwrap().as_ref() {
        unsafe { c.stream.updateConfiguration_completionHandler(&configuracion(r), None) };
        return capa(proyeccion, true);
    }
    capa(proyeccion, true);
    MUESTRA.store(false, Ordering::Relaxed);
    // Si la app tiene el permiso de grabar la pantalla (no lo pide: solo lo mira).
    extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    crate::marca("permiso_grabar_pantalla", &format!("concedido={}", unsafe { CGPreflightScreenCaptureAccess() }));
    let numero: isize = unsafe { msg_send![ventana as *mut AnyObject, windowNumber] };
    let listo = RcBlock::new(move |contenido: *mut SCShareableContent, error: *mut NSError| {
        let Some(contenido) = (unsafe { contenido.as_ref() }) else {
            return crate::marca("compartir_error", &format!("sin contenido: {:?}", unsafe { error.as_ref() }.map(|e| e.localizedDescription())));
        };
        let ventanas = unsafe { contenido.windows() };
        let Some(propia) = ventanas.iter().find(|w| unsafe { w.windowID() } as isize == numero) else {
            return crate::marca("compartir_error", &format!("la ventana {numero} no está entre las {} propias", ventanas.count()));
        };
        unsafe {
            let filtro = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &propia);
            let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), &filtro, &configuracion(r), None);
            let salida: Retained<Salida> = msg_send![Salida::alloc(), init];
            if let Err(e) = stream.addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(&*salida), SCStreamOutputType::Screen, Some(DispatchQueue::main())) {
                return crate::marca("compartir_error", &e.localizedDescription().to_string());
            }
            stream.startCaptureWithCompletionHandler(Some(&RcBlock::new(|e: *mut NSError| match e.as_ref() {
                Some(e) => crate::marca("compartir_error", &e.localizedDescription().to_string()),
                None => crate::marca("compartir_empezo", ""),
            })));
            *CAPTURA.lock().unwrap() = Some(Captura { stream, _salida: salida });
        }
    });
    unsafe { SCShareableContent::getCurrentProcessShareableContentWithCompletionHandler(&listo) };
}

/// Con la pestaña fuera de la vista (el operador volvió al control), la proyección se queda con el último cuadro.
pub fn pausar(pausada: bool) {
    PAUSADA.store(pausada, Ordering::Relaxed);
}

/// Oculta la capa (Negro o Solo fondo: la captura sigue) o, con `del_todo`, deja de compartir.
pub fn parar(proyeccion: *mut c_void, del_todo: bool) {
    capa(proyeccion, false);
    if del_todo {
        if let Some(c) = CAPTURA.lock().unwrap().take() {
            unsafe { c.stream.stopCaptureWithCompletionHandler(None) };
            crate::marca("compartir_paro", "");
        }
    }
}

/// Solo para medir con la ventana tapada (el dueño usa el Mac con otra app a pantalla completa): WebKit deja de
/// pintar una ventana tapada, y así la captura no ve nada. Esto le pide que siga pintando y que no suene nada
/// (funciones privadas de WKWebView: `_windowOcclusionDetectionEnabled` y `_setPageMuted:`).
/// shortcut: solo con --medir-tapada; si Manna rust necesita compartir con la ventana tapada, decidirlo en E7.
pub fn medir_tapada(wv: &tauri::Webview) {
    let etiqueta = wv.label().to_string();
    let _ = wv.with_webview(move |p| unsafe {
        let wk = p.inner() as *mut AnyObject;
        let puede: bool = msg_send![wk, respondsToSelector: objc2::sel!(_setWindowOcclusionDetectionEnabled:)];
        let mudo: bool = msg_send![wk, respondsToSelector: objc2::sel!(_setPageMuted:)];
        if puede {
            let _: () = msg_send![wk, _setWindowOcclusionDetectionEnabled: false];
        }
        if mudo {
            let _: () = msg_send![wk, _setPageMuted: 1usize];
        }
        crate::marca("medir_tapada", &format!("vista={etiqueta} sin_oclusion={puede} mudo={mudo}"));
    });
}
