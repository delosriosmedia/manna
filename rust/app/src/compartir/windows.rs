//! Captura en vivo de una región de una ventana propia en Windows.
//!
//! Usa Windows.Graphics.Capture sobre la ventana de origen (sin diálogo del sistema ni
//! solicitud de permiso) y DirectComposition encima de la ventana de destino para
//! pintar el recorte ajustado sin deformar y centrado: en toda la ventana, sobre el fondo
//! negro de la proyección, o (V9) en un rectángulo de la principal (el espejo del Control).
//! Los visuales de DirectComposition no reciben el ratón: la página de debajo sigue igual.

use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectComposition::{
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR, DCompositionCreateDevice, IDCompositionDevice,
    IDCompositionMatrixTransform, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIAdapter, IDXGIDevice,
    IDXGIFactory2, IDXGIOutput, IDXGISwapChain1,
};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows_core::{BOOL, IInspectable, IUnknown, Interface, factory};

use super::Recorte;

/// Estado gráfico compartido entre el hilo principal y el hilo que recibe los cuadros.
struct Salida {
    hwnd_origen: HWND,
    hwnd_destino: HWND,
    dispositivo_winrt: IDirect3DDevice,
    contexto: ID3D11DeviceContext,
    cadena: IDXGISwapChain1,
    composicion: IDCompositionDevice,
    /// Se suelta al parar: una ventana solo admite un destino de DirectComposition por encima.
    destino: Option<IDCompositionTarget>,
    visual: IDCompositionVisual,
    matriz: IDCompositionMatrixTransform,
    recorte: Recorte,
    /// Dónde se pinta, en píxeles del área de cliente de `hwnd_destino`; `None`, la ventana entera.
    donde: Option<Recorte>,
    /// Tamaño actual de los búferes de `cadena` en píxeles físicos.
    tam_cadena: (u32, u32),
    /// Último rectángulo aplicado de `hwnd_destino` (posición y tamaño).
    tam_proyeccion: (i32, i32, u32, u32),
    /// Último tamaño configurado en el pool de cuadros de Windows.Graphics.Capture.
    tam_captura: SizeInt32,
    visible: bool,
}

// unsafe: `Salida` solo se accede bajo su `Mutex`, D3D11 activa protección multihilo y DirectComposition serializa sus llamadas bajo el mismo cerrojo.
unsafe impl Send for Salida {}

/// Sesión de captura activa; solo se crea, actualiza o destruye desde el hilo principal.
struct Captura {
    hwnd_origen: HWND,
    hwnd_destino: HWND,
    _elemento: GraphicsCaptureItem,
    piscina: Direct3D11CaptureFramePool,
    sesion: GraphicsCaptureSession,
    token_cuadro: i64,
    viva: Arc<AtomicBool>,
    salida: Arc<Mutex<Salida>>,
}

// unsafe: `Captura` solo se manipula bajo el `Mutex` estático `CAPTURA` desde el hilo principal.
unsafe impl Send for Captura {}

static CAPTURA: Mutex<Option<Captura>> = Mutex::new(None);

/// Adquiere un `Mutex` recuperando el estado interior si otro hilo falló teniéndolo.
fn bloquear<T>(cerrojo: &Mutex<T>) -> MutexGuard<'_, T> {
    cerrojo.lock().unwrap_or_else(|e| e.into_inner())
}

/// Empieza a capturar `recorte` de la ventana `origen` y lo pinta encima de todo en
/// `destino` (entera, o en `donde`), ajustado sin deformar y centrado. Si ya captura entre
/// las mismas ventanas, solo cambia el recorte y el sitio (repetir lo mismo no hace nada).
/// Se llama en el hilo principal.
pub fn empezar(
    origen: &tauri::Window,
    recorte: Recorte,
    destino: &tauri::Window,
    donde: Option<Recorte>,
) -> Result<(), String> {
    let hwnd_origen = origen
        .hwnd()
        .map_err(|e| format!("No se pudo obtener la ventana de origen: {e}"))?;
    let hwnd_destino = destino
        .hwnd()
        .map_err(|e| format!("No se pudo obtener la ventana de destino: {e}"))?;

    // Si ya hay una captura activa sobre las mismas ventanas, solo actualizamos el recorte y el sitio.
    let reiniciar = {
        let guarda = bloquear(&CAPTURA);
        if let Some(captura) = guarda.as_ref() {
            let mut salida = bloquear(&captura.salida);
            if captura.hwnd_origen == hwnd_origen
                && captura.hwnd_destino == hwnd_destino
                && salida.donde.is_some() == donde.is_some()
            {
                if salida.recorte == recorte && salida.donde == donde {
                    return Ok(());
                }
                salida.donde = donde;
                return actualizar_recorte(&mut salida, recorte);
            }
            true
        } else {
            false
        }
    };

    if reiniciar {
        parar();
    }

    let captura = iniciar_captura(hwnd_origen, hwnd_destino, recorte, donde)?;
    *bloquear(&CAPTURA) = Some(captura);
    Ok(())
}

/// Esconde o vuelve a mostrar la imagen sin parar la captura («Negro», «Solo fondo»).
pub fn mostrar(visible: bool) {
    let guarda = bloquear(&CAPTURA);
    let Some(captura) = guarda.as_ref() else {
        return;
    };
    let mut salida = bloquear(&captura.salida);
    if salida.visible == visible {
        return;
    }
    salida.visible = visible;
    if visible {
        // unsafe: `visual` y `cadena` están vivos bajo `salida`; vuelve a asociar la imagen al visual raíz.
        let _ = unsafe { salida.visual.SetContent(&salida.cadena) };
        let _ = actualizar_transformacion(&mut salida, true);
        // unsafe: asegura la publicación en DirectComposition incluso si la ventana aún tiene tamaño 0.
        let _ = unsafe { salida.composicion.Commit() };
    } else {
        // unsafe: quita el contenido del visual raíz para dejar ver el fondo negro de la proyección.
        let _ = unsafe { salida.visual.SetContent(None::<&IUnknown>) };
        // unsafe: publica el cambio en el compositor de DirectComposition.
        let _ = unsafe { salida.composicion.Commit() };
    }
}

/// Para la captura y quita la imagen. Sin captura, no hace nada.
pub fn parar() {
    let captura = bloquear(&CAPTURA).take();
    let Some(captura) = captura else {
        return;
    };

    // Marcamos la captura como detenida y cerramos sesión/pool SIN bloquear `salida`, para
    // evitar interbloqueos si `FrameArrived` está terminando un cuadro en otro hilo.
    captura.viva.store(false, Ordering::SeqCst);
    let _ = captura.piscina.RemoveFrameArrived(captura.token_cuadro);
    let _ = captura.sesion.Close();
    let _ = captura.piscina.Close();

    let mut salida = bloquear(&captura.salida);
    salida.visible = false;
    // unsafe: quita el contenido del visual raíz antes de soltar la cadena de intercambio.
    let _ = unsafe { salida.visual.SetContent(None::<&IUnknown>) };
    if let Some(destino) = salida.destino.take() {
        // unsafe: desconecta el árbol visual de la ventana de destino antes de soltar su destino.
        let _ = unsafe { destino.SetRoot(None::<&IDCompositionVisual>) };
    }
    // unsafe: publica el desmontaje en DirectComposition para limpiar la ventana al instante.
    let _ = unsafe { salida.composicion.Commit() };
}

/// Crea el dispositivo Direct3D11 (hardware o WARP como respaldo), la cadena de intercambio
/// de composición, el árbol de DirectComposition y la sesión de Windows.Graphics.Capture.
fn iniciar_captura(
    hwnd_origen: HWND,
    hwnd_destino: HWND,
    recorte: Recorte,
    donde: Option<Recorte>,
) -> Result<Captura, String> {
    let (dispositivo_d3d, contexto) = crear_dispositivo_d3d11()?;

    // Activar protección multihilo en D3D11 porque WGC y `FrameArrived` usan el dispositivo
    // desde hilos de captura mientras el hilo principal puede redimensionar o detener.
    if let Ok(multihilo) = dispositivo_d3d.cast::<ID3D11Multithread>() {
        // unsafe: `multihilo` pertenece al dispositivo recién creado y solo activa su cerrojo interno.
        let _ = unsafe { multihilo.SetMultithreadProtected(true) };
    }

    let dxgi: IDXGIDevice = dispositivo_d3d
        .cast()
        .map_err(|e| format!("No se pudo obtener la interfaz DXGI del dispositivo: {e}"))?;

    // unsafe: `dxgi` es un `IDXGIDevice` válido recién consultado sobre `dispositivo_d3d`.
    let inspeccionable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
        .map_err(|e| format!("No se pudo crear el dispositivo gráfico WinRT: {e}"))?;
    let dispositivo_winrt: IDirect3DDevice = inspeccionable
        .cast()
        .map_err(|e| format!("No se pudo convertir el dispositivo gráfico WinRT: {e}"))?;

    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|e| format!("No se pudo preparar la captura de ventanas de Windows: {e}"))?;
    // unsafe: `hwnd_origen` es el identificador vivo de la ventana principal de Tauri.
    let elemento: GraphicsCaptureItem = unsafe { interop.CreateForWindow(hwnd_origen) }
        .map_err(|e| format!("No se pudo capturar la ventana de origen: {e}"))?;

    let tam_elemento = elemento
        .Size()
        .map_err(|e| format!("No se pudo leer el tamaño de la ventana de origen: {e}"))?;
    let tam_captura = SizeInt32 {
        Width: tam_elemento.Width.max(1),
        Height: tam_elemento.Height.max(1),
    };

    let ancho_cadena = recorte.ancho.max(1);
    let alto_cadena = recorte.alto.max(1);
    let cadena = crear_cadena_composicion(&dispositivo_d3d, &dxgi, ancho_cadena, alto_cadena)?;

    // unsafe: crea el dispositivo DirectComposition ligado al `IDXGIDevice` de la captura.
    let composicion: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi) }
        .map_err(|e| format!("No se pudo iniciar DirectComposition: {e}"))?;
    // unsafe: crea un destino por encima de WebView2 (`topmost = true`) sobre `hwnd_destino`.
    let destino = unsafe { composicion.CreateTargetForHwnd(hwnd_destino, true) }
        .map_err(|e| format!("No se pudo asociar la salida a la ventana de destino: {e}"))?;
    // unsafe: crea el visual raíz que mostrará la cadena de intercambio.
    let visual = unsafe { composicion.CreateVisual() }
        .map_err(|e| format!("No se pudo crear el visual de proyección: {e}"))?;
    // unsafe: crea la transformación de escala y desplazamiento para centrar sin deformar.
    let matriz = unsafe { composicion.CreateMatrixTransform() }
        .map_err(|e| format!("No se pudo crear la transformación de proyección: {e}"))?;

    // unsafe: activa interpolación lineal para que el texto escalado se lea nítido.
    let _ = unsafe { visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR) };
    // unsafe: enlaza la transformación matricial al visual raíz.
    unsafe { visual.SetTransform(&matriz) }
        .map_err(|e| format!("No se pudo asignar la transformación al visual: {e}"))?;
    // unsafe: asigna la cadena de intercambio como contenido del visual raíz.
    unsafe { visual.SetContent(&cadena) }
        .map_err(|e| format!("No se pudo conectar la cadena gráfica al visual: {e}"))?;
    // unsafe: instala el visual raíz en el destino de la ventana de proyección.
    unsafe { destino.SetRoot(&visual) }
        .map_err(|e| format!("No se pudo fijar el visual raíz en la proyección: {e}"))?;

    let mut salida_inicial = Salida {
        hwnd_origen,
        hwnd_destino,
        dispositivo_winrt: dispositivo_winrt.clone(),
        contexto,
        cadena,
        composicion,
        destino: Some(destino),
        visual,
        matriz,
        recorte,
        donde,
        tam_cadena: (ancho_cadena, alto_cadena),
        tam_proyeccion: (0, 0, 0, 0),
        tam_captura,
        visible: true,
    };

    if let Err(e) = actualizar_transformacion(&mut salida_inicial, true) {
        // Si aún no hay área de cliente (p. ej. ventana minimizada), al menos publicamos el árbol.
        // unsafe: publica el estado inicial en DirectComposition aunque el tamaño se ajuste al llegar el primer cuadro.
        unsafe { salida_inicial.composicion.Commit() }
            .map_err(|err| format!("No se pudo publicar la composición inicial ({e}): {err}"))?;
    }

    let piscina = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &dispositivo_winrt,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        tam_captura,
    )
    .map_err(|e| format!("No se pudo crear el pool de cuadros de captura: {e}"))?;

    let sesion = piscina
        .CreateCaptureSession(&elemento)
        .map_err(|e| format!("No se pudo crear la sesión de captura: {e}"))?;

    // En Windows 10 antiguo estas propiedades pueden no existir; el borde amarillo se acepta.
    let _ = sesion.SetIsBorderRequired(false);
    let _ = sesion.SetIsCursorCaptureEnabled(false);

    let viva = Arc::new(AtomicBool::new(true));
    let salida = Arc::new(Mutex::new(salida_inicial));

    let viva_cb = Arc::clone(&viva);
    let salida_cb = Arc::clone(&salida);
    let manejador = TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(
        move |emisor, _| {
            if !viva_cb.load(Ordering::Acquire) {
                return Ok(());
            }
            let Some(pool) = emisor.as_ref() else {
                return Ok(());
            };
            let Ok(cuadro) = pool.TryGetNextFrame() else {
                return Ok(());
            };
            procesar_cuadro(pool, &cuadro, &viva_cb, &salida_cb);
            let _ = cuadro.Close();
            Ok(())
        },
    );

    let token_cuadro = match piscina.FrameArrived(&manejador) {
        Ok(token) => token,
        Err(e) => {
            limpiar_al_fallar(&viva, &sesion, &piscina, &salida);
            return Err(format!("No se pudo suscribir a los cuadros capturados: {e}"));
        }
    };

    if let Err(e) = sesion.StartCapture() {
        let _ = piscina.RemoveFrameArrived(token_cuadro);
        limpiar_al_fallar(&viva, &sesion, &piscina, &salida);
        return Err(format!("No se pudo iniciar la captura de la ventana: {e}"));
    }

    Ok(Captura {
        hwnd_origen,
        hwnd_destino,
        _elemento: elemento,
        piscina,
        sesion,
        token_cuadro,
        viva,
        salida,
    })
}

/// Limpia los recursos ya creados si falla la suscripción o el arranque de la captura.
fn limpiar_al_fallar(
    viva: &AtomicBool,
    sesion: &GraphicsCaptureSession,
    piscina: &Direct3D11CaptureFramePool,
    salida: &Mutex<Salida>,
) {
    viva.store(false, Ordering::SeqCst);
    let _ = sesion.Close();
    let _ = piscina.Close();
    let mut s = bloquear(salida);
    // unsafe: quita el contenido del visual tras un fallo de arranque.
    let _ = unsafe { s.visual.SetContent(None::<&IUnknown>) };
    if let Some(destino) = s.destino.take() {
        // unsafe: desconecta el visual raíz de la ventana de destino tras un fallo de arranque.
        let _ = unsafe { destino.SetRoot(None::<&IDCompositionVisual>) };
    }
    // unsafe: publica la limpieza en DirectComposition.
    let _ = unsafe { s.composicion.Commit() };
}

/// Crea el dispositivo Direct3D11 intentando primero hardware y luego WARP.
fn crear_dispositivo_d3d11() -> Result<(ID3D11Device, ID3D11DeviceContext), String> {
    let intentar = |tipo| -> windows_core::Result<(ID3D11Device, ID3D11DeviceContext)> {
        let mut dispositivo: Option<ID3D11Device> = None;
        let mut contexto: Option<ID3D11DeviceContext> = None;
        // unsafe: invoca `D3D11CreateDevice` con punteros de salida válidos en la pila.
        unsafe {
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                tipo,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dispositivo as *mut _),
                None,
                Some(&mut contexto as *mut _),
            )?;
        }
        match (dispositivo, contexto) {
            (Some(d), Some(c)) => Ok((d, c)),
            _ => Err(windows_core::Error::from_hresult(windows_core::HRESULT(
                0x8000_4005u32 as i32,
            ))),
        }
    };

    intentar(D3D_DRIVER_TYPE_HARDWARE)
        .or_else(|_| intentar(D3D_DRIVER_TYPE_WARP))
        .map_err(|e| format!("No se pudo crear el dispositivo gráfico Direct3D 11: {e}"))
}

/// Crea una cadena de intercambio para DirectComposition del tamaño del recorte.
fn crear_cadena_composicion(
    dispositivo_d3d: &ID3D11Device,
    dxgi: &IDXGIDevice,
    ancho: u32,
    alto: u32,
) -> Result<IDXGISwapChain1, String> {
    // unsafe: consulta el adaptador gráfico asociado al dispositivo DXGI válido.
    let adaptador: IDXGIAdapter = unsafe { dxgi.GetAdapter() }
        .map_err(|e| format!("No se pudo obtener el adaptador gráfico DXGI: {e}"))?;
    // unsafe: consulta la fábrica `IDXGIFactory2` padre del adaptador gráfico.
    let fabrica: IDXGIFactory2 = unsafe { adaptador.GetParent() }
        .map_err(|e| format!("No se pudo obtener la fábrica DXGI 2: {e}"))?;

    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: ancho,
        Height: alto,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: BOOL(0),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        Flags: 0,
    };

    // unsafe: `dispositivo_d3d` y `desc` son válidos y la cadena queda ligada a DirectComposition.
    unsafe { fabrica.CreateSwapChainForComposition(dispositivo_d3d, &desc, None::<&IDXGIOutput>) }
        .map_err(|e| format!("No se pudo crear la cadena de intercambio de composición: {e}"))
}

/// Actualiza el recorte activo y redimensiona la cadena si cambió el tamaño.
fn actualizar_recorte(salida: &mut Salida, recorte: Recorte) -> Result<(), String> {
    let nuevo_ancho = recorte.ancho.max(1);
    let nuevo_alto = recorte.alto.max(1);
    salida.recorte = recorte;
    // El sitio pudo cambiar sin cambiar el tamaño: se recoloca siempre.
    let _ = actualizar_transformacion(salida, true);

    if salida.tam_cadena != (nuevo_ancho, nuevo_alto) {
        // unsafe: no quedan referencias vivas al búfer trasero porque se suelta al terminar cada cuadro.
        unsafe {
            salida.cadena.ResizeBuffers(
                2,
                nuevo_ancho,
                nuevo_alto,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        }
        .map_err(|e| format!("No se pudo cambiar el tamaño de la salida de captura: {e}"))?;
        salida.tam_cadena = (nuevo_ancho, nuevo_alto);
        let _ = actualizar_transformacion(salida, true);
    }
    Ok(())
}

/// Recalcula la transformación de escala y centrado cuando cambia el tamaño de la ventana
/// de destino, el sitio (o el recorte) y publica el cambio en DirectComposition.
fn actualizar_transformacion(salida: &mut Salida, forzar: bool) -> Result<(), String> {
    let (base_x, base_y, ancho_proy, alto_proy) = match salida.donde {
        Some(d) => (d.x, d.y, d.ancho, d.alto),
        None => {
            let mut rect = RECT::default();
            // unsafe: lee el tamaño actual del área de cliente de la ventana de destino.
            unsafe { GetClientRect(salida.hwnd_destino, &mut rect) }
                .map_err(|e| format!("No se pudo leer el tamaño de la ventana de destino: {e}"))?;
            (0, 0, (rect.right - rect.left).max(0) as u32, (rect.bottom - rect.top).max(0) as u32)
        }
    };
    if ancho_proy == 0 || alto_proy == 0 {
        return Ok(());
    }
    if !forzar && salida.tam_proyeccion == (base_x, base_y, ancho_proy, alto_proy) {
        return Ok(());
    }

    let (ancho_cad, alto_cad) = salida.tam_cadena;
    let escala_x = ancho_proy as f32 / ancho_cad as f32;
    let escala_y = alto_proy as f32 / alto_cad as f32;
    let factor = escala_x.min(escala_y);
    let pintado_ancho = ancho_cad as f32 * factor;
    let pintado_alto = alto_cad as f32 * factor;
    let despl_x = base_x as f32 + ((ancho_proy as f32 - pintado_ancho) * 0.5).floor();
    let despl_y = base_y as f32 + ((alto_proy as f32 - pintado_alto) * 0.5).floor();

    let aplicar = || -> windows_core::Result<()> {
        // unsafe: actualiza la matriz 3x2 en filas (0,0)=escalaX, (1,1)=escalaY, (2,0)=desplX, (2,1)=desplY y publica.
        unsafe {
            salida.matriz.SetMatrixElement2(0, 0, factor)?;
            salida.matriz.SetMatrixElement2(1, 1, factor)?;
            salida.matriz.SetMatrixElement2(2, 0, despl_x)?;
            salida.matriz.SetMatrixElement2(2, 1, despl_y)?;
            salida.composicion.Commit()?;
        }
        Ok(())
    };
    aplicar()
        .map_err(|e| format!("No se pudo actualizar la posición de la imagen proyectada: {e}"))?;

    salida.tam_proyeccion = (base_x, base_y, ancho_proy, alto_proy);
    Ok(())
}

/// Copia la región recortada de un cuadro recibido al búfer trasero y la presenta.
fn procesar_cuadro(
    piscina: &Direct3D11CaptureFramePool,
    cuadro: &Direct3D11CaptureFrame,
    viva: &AtomicBool,
    salida_compartida: &Mutex<Salida>,
) {
    let mut salida = bloquear(salida_compartida);
    if !viva.load(Ordering::Acquire) {
        return;
    }

    let Ok(tam_contenido) = cuadro.ContentSize() else {
        return;
    };
    if tam_contenido.Width > 0
        && tam_contenido.Height > 0
        && (tam_contenido.Width != salida.tam_captura.Width || tam_contenido.Height != salida.tam_captura.Height)
        && piscina.Recreate(&salida.dispositivo_winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, tam_contenido).is_ok()
    {
        salida.tam_captura = tam_contenido;
    }

    if !salida.visible || salida.recorte.ancho == 0 || salida.recorte.alto == 0 {
        return;
    }

    let Ok(superficie) = cuadro.Surface() else {
        return;
    };
    let Ok(acceso) = superficie.cast::<IDirect3DDxgiInterfaceAccess>() else {
        return;
    };
    // unsafe: `superficie` pertenece a un pool Direct3D11 y expone su textura 2D subyacente.
    let Ok(textura_origen) = (unsafe { acceso.GetInterface::<ID3D11Texture2D>() }) else {
        return;
    };

    // Desplazamiento del área de cliente dentro del cuadro (la captura incluye el marco DWM).
    let Some((despl_x, despl_y)) = desplazamiento_cliente(salida.hwnd_origen) else {
        return;
    };

    let mut desc_origen = D3D11_TEXTURE2D_DESC::default();
    // unsafe: consulta las dimensiones reales de la textura capturada.
    unsafe { textura_origen.GetDesc(&mut desc_origen) };
    let tex_ancho = i64::from(desc_origen.Width);
    let tex_alto = i64::from(desc_origen.Height);
    if tex_ancho <= 0 || tex_alto <= 0 {
        return;
    }

    let orig_izq = i64::from(salida.recorte.x) + i64::from(despl_x);
    let orig_arr = i64::from(salida.recorte.y) + i64::from(despl_y);
    let orig_der = orig_izq + i64::from(salida.recorte.ancho);
    let orig_aba = orig_arr + i64::from(salida.recorte.alto);

    let izq = orig_izq.clamp(0, tex_ancho);
    let arr = orig_arr.clamp(0, tex_alto);
    let der = orig_der.clamp(0, tex_ancho);
    let aba = orig_aba.clamp(0, tex_alto);
    if der <= izq || aba <= arr {
        return;
    }

    let dst_x = (izq - orig_izq) as u32;
    let dst_y = (arr - orig_arr) as u32;
    let ancho_copia = ((der - izq) as u32).min(salida.tam_cadena.0.saturating_sub(dst_x));
    let alto_copia = ((aba - arr) as u32).min(salida.tam_cadena.1.saturating_sub(dst_y));
    if ancho_copia == 0 || alto_copia == 0 {
        return;
    }

    let caja = D3D11_BOX {
        left: izq as u32,
        top: arr as u32,
        front: 0,
        right: izq as u32 + ancho_copia,
        bottom: arr as u32 + alto_copia,
        back: 1,
    };

    let _ = actualizar_transformacion(&mut salida, false);

    // unsafe: obtiene el búfer trasero 0 de la cadena de composición para copiar el recorte.
    let Ok(trasero) = (unsafe { salida.cadena.GetBuffer::<ID3D11Texture2D>(0) }) else {
        return;
    };
    // unsafe: ambos recursos pertenecen al mismo dispositivo D3D11 y `caja` está acotada a origen y destino.
    unsafe {
        salida.contexto.CopySubresourceRegion(
            &trasero,
            0,
            dst_x,
            dst_y,
            0,
            &textura_origen,
            0,
            Some(&caja as *const D3D11_BOX),
        );
    }
    // Soltar el búfer trasero antes de presentar para que no bloquee un futuro `ResizeBuffers`.
    drop(trasero);

    // unsafe: presenta el cuadro recién copiado en la cadena de intercambio de composición.
    let _ = unsafe { salida.cadena.Present(1, DXGI_PRESENT(0)) };
}

/// Calcula dónde empieza el área de cliente de `hwnd` respecto a la esquina del marco DWM.
fn desplazamiento_cliente(hwnd: HWND) -> Option<(i32, i32)> {
    let mut origen = POINT { x: 0, y: 0 };
    // unsafe: convierte la esquina (0, 0) del área de cliente de `hwnd` a coordenadas de pantalla.
    if !unsafe { ClientToScreen(hwnd, &mut origen) }.as_bool() {
        return None;
    }
    let mut marco = RECT::default();
    // unsafe: consulta los límites extendidos del marco DWM de `hwnd` en píxeles de pantalla.
    let ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut marco as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    }
    .is_ok();
    if !ok {
        return None;
    }
    Some((origen.x - marco.left, origen.y - marco.top))
}
