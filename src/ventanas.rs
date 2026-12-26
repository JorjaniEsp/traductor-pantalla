//! Creación, posición y visibilidad de las ventanas.

use crate::{captura, config, gemini, seleccion, Estado};
use serde_json::json;
use std::{sync::atomic::Ordering::SeqCst, sync::Arc, thread, time::Duration};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

const FONDO: tauri::window::Color = tauri::window::Color(26, 29, 35, 255);
const ANCHO_TARJETA: f64 = 460.0;
const ALTO_INICIAL: f64 = 150.0;
const ALTO_COMODO: f64 = 320.0;
const MARGEN: f64 = 12.0;

type R<T> = tauri::Result<T>;

// ─── Selector ────────────────────────────────────────────────────────────────

fn selector(app: &AppHandle, i: usize) -> R<WebviewWindow> {
    let etiqueta = format!("selector-{i}");
    if let Some(v) = app.get_webview_window(&etiqueta) {
        return Ok(v);
    }
    WebviewWindowBuilder::new(app, etiqueta, WebviewUrl::App("selector.html".into()))
        .title("Seleccionar zona")
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .build()
}

/// Congela la pantalla y abre un selector por monitor. Si ya estaba abierto, lo cierra.
pub fn iniciar_captura(app: &AppHandle) {
    let estado = app.state::<Estado>();
    if estado.seleccionando.swap(true, SeqCst) {
        let app = app.clone();
        thread::spawn(move || cerrar_selectores(&app));
        return;
    }
    let app = app.clone();
    // En otro hilo: crear ventanas desde el hilo principal puede trabar Windows.
    thread::spawn(move || {
        if let Err(e) = abrir_selectores(&app) {
            cerrar_selectores(&app);
            mostrar_fallo(&app, format!("No se pudo capturar la pantalla. {e}"));
        }
    });
}

fn abrir_selectores(app: &AppHandle) -> Result<(), String> {
    let estado = app.state::<Estado>();
    // Windows cierra las ventanas con un desvanecido que alcanza a salir en la captura.
    // Por eso la tarjeta se excluye de la captura y se esconde después.
    if let Some(t) = app.get_webview_window("tarjeta") {
        if t.is_visible().unwrap_or(false) {
            let _ = t.set_content_protected(true);
            if !cfg!(windows) {
                cerrar_tarjeta(app);
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    let capturas = captura::capturar_monitores();
    cerrar_tarjeta(app);
    let capturas: Vec<_> = capturas?.into_iter().map(Arc::new).collect();
    let version = estado.version.fetch_add(1, SeqCst) + 1;
    *estado.capturas.lock().unwrap() = capturas.clone();

    for (i, c) in capturas.iter().enumerate() {
        let v = selector(app, i).map_err(|e| e.to_string())?;
        cubrir_monitor(&v, c).map_err(|e| e.to_string())?;
        // La ventana se muestra sola cuando ya tiene la imagen cargada (selector_listo).
        let _ = v.emit_to(v.label(), "captura", datos_selector(app, i, version));
    }

    // Mientras se elige la zona, la conexión con Gemini ya se va abriendo.
    let (g, modelo) = (estado.gemini.clone(), estado.config.lock().unwrap().modelo.clone());
    tauri::async_runtime::spawn(async move {
        if let Some(clave) = config::clave() {
            let _ = g.verificar(&clave, &modelo).await;
        }
    });
    Ok(())
}

pub fn datos_selector(app: &AppHandle, i: usize, version: u64) -> serde_json::Value {
    let al_soltar = app.state::<Estado>().config.lock().unwrap().traducir_al_soltar;
    json!({ "indice": i, "version": version, "al_soltar": al_soltar })
}

fn cubrir_monitor(v: &WebviewWindow, c: &captura::Captura) -> R<()> {
    let (ancho, alto) = c.imagen.dimensions();
    v.set_position(PhysicalPosition::new(c.x, c.y))?;
    v.set_size(PhysicalSize::new(ancho, alto))
}

pub fn mostrar_selector(app: &AppHandle, i: usize) -> R<()> {
    let estado = app.state::<Estado>();
    let c = estado.capturas.lock().unwrap().get(i).cloned();
    let (Some(c), Some(v)) = (c, app.get_webview_window(&format!("selector-{i}"))) else {
        return Ok(());
    };
    if !estado.seleccionando.load(SeqCst) {
        return Ok(());
    }
    v.show()?;
    // Otra vez: al pasar a un monitor con otra escala, Windows cambia el tamaño.
    cubrir_monitor(&v, &c)?;
    let (ancho, alto) = c.imagen.dimensions();
    let dentro = app.cursor_position().map_or(i == 0, |p| {
        let (x, y) = (p.x - c.x as f64, p.y - c.y as f64);
        x >= 0.0 && y >= 0.0 && x < ancho as f64 && y < alto as f64
    });
    if dentro {
        v.set_focus()?;
    }
    Ok(())
}

pub fn cerrar_selectores(app: &AppHandle) {
    let estado = app.state::<Estado>();
    let _ = app.emit("limpiar", ());
    // Deja pintar la pantalla vacía, para que la próxima vez no asome la captura vieja.
    thread::sleep(Duration::from_millis(40));
    for (etiqueta, v) in app.webview_windows() {
        if etiqueta.starts_with("selector-") {
            let _ = v.hide();
        }
    }
    estado.capturas.lock().unwrap().clear();
    estado.seleccionando.store(false, SeqCst);
}

// ─── Tarjeta ─────────────────────────────────────────────────────────────────

fn tarjeta(app: &AppHandle) -> R<WebviewWindow> {
    if let Some(v) = app.get_webview_window("tarjeta") {
        return Ok(v);
    }
    WebviewWindowBuilder::new(app, "tarjeta", WebviewUrl::App("tarjeta.html".into()))
        .title("Traducción")
        .inner_size(ANCHO_TARJETA, ALTO_INICIAL)
        .decorations(false)
        .shadow(true) // En Windows 11 también da las esquinas redondeadas.
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .theme(Some(Theme::Dark))
        .background_color(FONDO)
        .build()
}

/// Crea de una vez las ventanas que tienen que abrir rápido.
pub fn preparar(app: &AppHandle) -> R<()> {
    selector(app, 0)?;
    tarjeta(app)?;
    Ok(())
}

/// Área útil del monitor que contiene el punto: (x, y, ancho, alto, escala).
fn area(app: &AppHandle, x: f64, y: f64) -> (f64, f64, f64, f64, f64) {
    let monitor = app
        .monitor_from_point(x, y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    match monitor {
        Some(m) => {
            let a = m.work_area();
            let (p, t) = (a.position, a.size);
            (p.x as f64, p.y as f64, t.width as f64, t.height as f64, m.scale_factor())
        }
        None => (0.0, 0.0, 1280.0, 720.0, 1.0),
    }
}

/// Esquina de la tarjeta junto a la zona elegida, y si debe crecer hacia arriba.
/// Todo en píxeles físicos.
fn junto_a(
    (zx, zy, _zw, zh): (f64, f64, f64, f64),
    (ax, ay, aw, ah, escala): (f64, f64, f64, f64, f64),
) -> (f64, f64, bool) {
    let (margen, ancho) = (MARGEN * escala, ANCHO_TARJETA * escala);
    let (alto, comodo) = (ALTO_INICIAL * escala, ALTO_COMODO * escala);
    let x = zx.min(ax + aw - ancho - margen).max(ax + margen);
    let debajo = ay + ah - (zy + zh) - margen;
    let encima = zy - ay - margen;
    if debajo < comodo && encima > debajo && encima >= alto + margen {
        return (x, zy - margen - alto, true);
    }
    let y = (zy + zh + margen).min(ay + ah - alto - margen).max(ay + margen);
    (x, y, false)
}

/// Muestra la tarjeta junto a la zona elegida.
pub fn abrir_junto_a(app: &AppHandle, zona: (f64, f64, f64, f64)) -> R<()> {
    let centro = (zona.0 + zona.2 / 2.0, zona.1 + zona.3 / 2.0);
    let (x, y, hacia_arriba) = junto_a(zona, area(app, centro.0, centro.1));
    colocar(app, x, y, hacia_arriba)
}

fn colocar(app: &AppHandle, x: f64, y: f64, hacia_arriba: bool) -> R<()> {
    let v = tarjeta(app)?;
    v.set_content_protected(false)?;
    let posicion = PhysicalPosition::new(x.round() as i32, y.round() as i32);
    let (.., escala) = area(app, x, y);
    *app.state::<Estado>().borde_inferior.lock().unwrap() =
        hacia_arriba.then(|| (posicion.x, y + ALTO_INICIAL * escala));
    v.set_position(posicion)?;
    v.set_size(LogicalSize::new(ANCHO_TARJETA, ALTO_INICIAL))?;
    v.show()?;
    v.set_position(posicion)?;
    // El contenido pudo medirse antes de este tamaño: que lo vuelva a pedir.
    v.emit_to("tarjeta", "medir", ())?;
    v.set_focus()
}

/// Con el atajo: traduce lo que esté seleccionado o, si no hay nada, abre para escribir.
pub fn alternar_texto(app: &AppHandle) {
    abrir_texto(app, true);
}

/// Desde el ícono junto al reloj, donde no hay selección que leer.
pub fn abrir_texto_vacio(app: &AppHandle) {
    abrir_texto(app, false);
}

fn abrir_texto(app: &AppHandle, leer_seleccion: bool) {
    let app = app.clone();
    thread::spawn(move || {
        let estado = app.state::<Estado>();
        // Mientras se lee la selección, repetir el atajo no debe abrir otra vez.
        if estado.seleccionando.load(SeqCst) || estado.abriendo.swap(true, SeqCst) {
            return;
        }
        if let Err(e) = abrir_o_cerrar_texto(&app, leer_seleccion) {
            eprintln!("No se pudo abrir la ventana de texto: {e}");
        }
        estado.abriendo.store(false, SeqCst);
    });
}

fn abrir_o_cerrar_texto(app: &AppHandle, leer_seleccion: bool) -> R<()> {
    let estado = app.state::<Estado>();
    let v = tarjeta(app)?;
    let visible = v.is_visible()?;
    let enfocada = visible && v.is_focused()?;
    // Si la tarjeta quedó abierta pero se está en otro programa, el atajo lee lo nuevo.
    if visible && estado.modo_texto.load(SeqCst) && (enfocada || !leer_seleccion) {
        cerrar_tarjeta(app);
        return Ok(());
    }
    let elegido = if leer_seleccion && !enfocada { seleccion::leer() } else { None };
    if visible && elegido.is_none() && estado.modo_texto.load(SeqCst) {
        cerrar_tarjeta(app);
        return Ok(());
    }

    estado.cancelar();
    estado.modo_texto.store(true, SeqCst);
    let texto = elegido.as_ref().map_or("", |s| s.texto.as_str());
    app.emit_to("tarjeta", "escribir", texto)?;
    let p = app.cursor_position().unwrap_or_default();
    match &elegido {
        // Lo seleccionado suele estar junto al cursor.
        Some(_) => abrir_junto_a(app, (p.x, p.y - 14.0, 1.0, 28.0))?,
        None => {
            let (ax, ay, aw, ah, escala) = area(app, p.x, p.y);
            colocar(app, ax + (aw - ANCHO_TARJETA * escala) / 2.0, ay + ah * 0.22, false)?;
        }
    }
    if let Some(s) = elegido.filter(|s| !s.dudosa) {
        crate::pedir_texto(app, &s.texto, None);
    }
    Ok(())
}

/// Ajusta el tamaño al contenido sin salirse del monitor y respetando si se arrastró.
pub fn ajustar_tamano(app: &AppHandle, ancho: f64, alto: f64) -> R<()> {
    let v = tarjeta(app)?;
    let (pos, tam, escala) = (v.outer_position()?, v.inner_size()?, v.scale_factor()?);
    let (w, h) = ((ancho * escala).round(), (alto * escala).round());
    if (w - tam.width as f64).abs() < 1.0 && (h - tam.height as f64).abs() < 1.0 {
        return Ok(());
    }
    let (ax, ay, aw, ah, _) = area(app, pos.x as f64 + tam.width as f64 / 2.0, pos.y as f64);
    let margen = MARGEN * escala;
    let mut y = pos.y as f64;
    let x = (pos.x as f64).min(ax + aw - w - margen).max(ax).round() as i32;
    // Encima de la zona, crece hacia arriba. Si se arrastró a otro lado, ya no.
    if let Some((x_anclada, borde)) = app.state::<Estado>().borde_inferior.lock().unwrap().as_mut() {
        if *x_anclada == pos.x {
            y = *borde - h;
            *x_anclada = x;
        }
    }
    let y = y.min(ay + ah - h - margen).max(ay).round() as i32;
    if (x, y) != (pos.x, pos.y) {
        v.set_position(PhysicalPosition::new(x, y))?;
    }
    v.set_size(LogicalSize::new(ancho, alto))
}

pub fn cerrar_tarjeta(app: &AppHandle) {
    app.state::<Estado>().cancelar();
    if let Some(v) = app.get_webview_window("tarjeta") {
        let _ = v.hide();
        let _ = v.emit_to("tarjeta", "vaciar", ());
    }
}

pub fn mostrar_fallo(app: &AppHandle, mensaje: String) {
    let estado = app.state::<Estado>();
    estado.modo_texto.store(false, SeqCst);
    let p = app.cursor_position().unwrap_or_default();
    let _ = app.emit_to("tarjeta", "inicio", json!({ "texto": false }));
    let _ = app.emit_to("tarjeta", "fallo", gemini::Fallo::nuevo(mensaje));
    let _ = abrir_junto_a(app, (p.x, p.y, 1.0, 1.0));
}

// ─── Ajustes ─────────────────────────────────────────────────────────────────

pub fn abrir_ajustes(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Some(v) = app.get_webview_window("ajustes") {
            let _ = v.unminimize();
            let _ = v.show();
            let _ = v.set_focus();
            return;
        }
        let r = WebviewWindowBuilder::new(&app, "ajustes", WebviewUrl::App("ajustes.html".into()))
            .title("Ajustes del traductor")
            .inner_size(460.0, 566.0)
            .resizable(false)
            .maximizable(false)
            .center()
            .theme(Some(Theme::Dark))
            .background_color(FONDO)
            .build();
        match r {
            Ok(v) => drop(v.set_focus()),
            Err(e) => eprintln!("No se pudieron abrir los ajustes: {e}"),
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AREA: (f64, f64, f64, f64, f64) = (0.0, 0.0, 1920.0, 1040.0, 1.0);

    #[test]
    fn la_tarjeta_va_debajo_si_cabe() {
        assert_eq!(junto_a((300.0, 100.0, 400.0, 200.0), AREA), (300.0, 312.0, false));
    }

    #[test]
    fn va_encima_si_abajo_no_hay_espacio() {
        assert_eq!(junto_a((300.0, 800.0, 400.0, 200.0), AREA), (300.0, 638.0, true));
    }

    #[test]
    fn nunca_se_sale_del_monitor() {
        // Pantalla completa, y zona pegada a la derecha de un segundo monitor al 150 %.
        let (x, y, _) = junto_a((0.0, 0.0, 1920.0, 1040.0), AREA);
        assert!(x >= 0.0 && y + ALTO_INICIAL <= 1040.0);
        let segundo = (1920.0, 0.0, 2560.0, 1400.0, 1.5);
        let (x, _, _) = junto_a((4400.0, 50.0, 60.0, 60.0), segundo);
        assert!(x + ANCHO_TARJETA * 1.5 <= 4480.0 && x >= 1920.0);
    }
}
