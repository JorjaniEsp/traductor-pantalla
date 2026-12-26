//! Ícono junto al reloj.

use crate::{ventanas, Estado};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};
use tauri_plugin_autostart::ManagerExt;

/// Casilla "Iniciar con Windows", para mantenerla igual que en Ajustes.
pub struct CasillaInicio(pub CheckMenuItem<Wry>);

pub fn crear(app: &AppHandle) -> tauri::Result<()> {
    let config = app.state::<Estado>().config.lock().unwrap().clone();
    let inicio_activo = app.autolaunch().is_enabled().unwrap_or(false);

    let pantalla = MenuItem::with_id(app, "pantalla", format!("Traducir pantalla\t{}", config.atajo_pantalla), true, None::<&str>)?;
    let texto = MenuItem::with_id(app, "texto", format!("Traducir texto\t{}", config.atajo_texto), true, None::<&str>)?;
    let inicio = CheckMenuItem::with_id(app, "inicio", "Iniciar con Windows", true, inicio_activo, None::<&str>)?;
    let ajustes = MenuItem::with_id(app, "ajustes", "Ajustes", true, None::<&str>)?;
    let salir = MenuItem::with_id(app, "salir", "Salir", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &pantalla,
            &texto,
            &PredefinedMenuItem::separator(app)?,
            &inicio,
            &ajustes,
            &PredefinedMenuItem::separator(app)?,
            &salir,
        ],
    )?;
    app.manage(CasillaInicio(inicio));

    TrayIconBuilder::with_id("bandeja")
        .icon(tauri::include_image!("icons/bandeja.png"))
        .tooltip("Traductor de Pantalla")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "pantalla" => ventanas::iniciar_captura(app),
            "texto" => ventanas::abrir_texto_vacio(app),
            "inicio" => {
                let activo = app.autolaunch().is_enabled().unwrap_or(false);
                let _ = cambiar_inicio(app, !activo);
            }
            "ajustes" => ventanas::abrir_ajustes(app),
            "salir" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icono, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                ventanas::abrir_texto_vacio(icono.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn cambiar_inicio(app: &AppHandle, activar: bool) -> Result<(), String> {
    let inicio = app.autolaunch();
    let r = if activar { inicio.enable() } else { inicio.disable() };
    let activo = inicio.is_enabled().unwrap_or(false);
    if let Some(casilla) = app.try_state::<CasillaInicio>() {
        let _ = casilla.0.set_checked(activo);
    }
    r.map_err(|e| format!("No se pudo cambiar el inicio con Windows: {e}"))
}
