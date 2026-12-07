//! AvPág y RePág sin modificadores en Mac (E7, parte 6): monitor local de AppKit instalado una sola vez.
//! Si el foco está en una pestaña del navegador (no en el WKWebView principal ni en una emergente), la app se queda
//! la tecla y avisa al servidor por `Navegador::tecla`; ninguna otra tecla se toca.
use block2::RcBlock;
use manna_servidor::modulos::navegador::Navegador;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSView};
use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::{Arc, OnceLock},
};

// Códigos virtuales de teclado de AppKit (`kVK_PageDown` y `kVK_PageUp`).
const AVPAG: u16 = 121;
const REPAG: u16 = 116;

struct Estado {
    nav: Arc<Navegador>,
    /// Puntero al WKWebView principal de la ventana `principal` (vive lo que dura la app).
    vista_principal: usize,
}

static ESTADO: OnceLock<Estado> = OnceLock::new();

/// Instala una sola vez el monitor local de teclado en el hilo principal.
pub fn instalar(vista_principal: *mut c_void, nav: Arc<Navegador>) {
    if vista_principal.is_null() {
        return;
    }
    if ESTADO.set(Estado { nav, vista_principal: vista_principal as usize }).is_err() {
        return;
    }
    let manejador = RcBlock::new(manejar);
    // unsafe: monitor local de AppKit instalado una sola vez en el hilo principal.
    let _ = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &manejador) };
}

fn manejar(evento: NonNull<NSEvent>) -> *mut NSEvent {
    let pasar = evento.as_ptr();
    let Some(estado) = ESTADO.get() else {
        return pasar;
    };
    let Some(mtm) = MainThreadMarker::new() else {
        return pasar;
    };
    // unsafe: AppKit entrega un `NSEvent` válido de tipo `KeyDown` en el hilo principal.
    let (codigo, repetida, modificadores, ventana) = unsafe {
        let ev = evento.as_ref();
        (ev.keyCode(), ev.isARepeat(), ev.modifierFlags(), ev.window(mtm))
    };
    let nombre = match codigo {
        AVPAG => "PageDown",
        REPAG => "PageUp",
        _ => return pasar,
    };
    let prohibidos = NSEventModifierFlags::Command
        | NSEventModifierFlags::Option
        | NSEventModifierFlags::Control
        | NSEventModifierFlags::Shift;
    if modificadores.intersects(prohibidos) {
        return pasar;
    }
    let Some(ventana) = ventana else {
        return pasar;
    };
    // unsafe: `vista_principal` es el WKWebView de la ventana `principal`, vivo mientras corre la app en el hilo principal.
    let en_pestana = unsafe {
        let principal = &*(estado.vista_principal as *const NSView);
        let Some(ventana_principal) = principal.window() else {
            return pasar;
        };
        if !std::ptr::eq(&*ventana, &*ventana_principal) {
            return pasar;
        }
        let Some(primer) = ventana.firstResponder() else {
            return pasar;
        };
        let Ok(vista) = primer.downcast::<NSView>() else {
            return pasar;
        };
        !vista.isDescendantOf(principal) && !principal.isDescendantOf(&vista)
    };
    if !en_pestana {
        return pasar;
    }
    // Sostenida, la página tampoco la recibe, pero solo cuenta la primera.
    if !repetida {
        estado.nav.tecla(nombre);
    }
    std::ptr::null_mut()
}
