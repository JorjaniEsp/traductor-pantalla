#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bandeja;
mod captura;
mod config;
mod gemini;
mod memoria;
mod seleccion;
mod ventanas;

use captura::{Captura, Zona};
use config::Config;
use gemini::{Fallo, Gemini, Peticion};
use memoria::Memoria;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    Arc, Mutex,
};
use tauri::{async_runtime::JoinHandle, http, AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct Estado {
    config: Mutex<Config>,
    gemini: Gemini,
    memoria: Memoria,
    capturas: Mutex<Vec<Arc<Captura>>>,
    /// Cambia en cada captura, para que el selector no use una imagen vieja.
    version: AtomicU64,
    seleccionando: AtomicBool,
    modo_texto: AtomicBool,
    abriendo: AtomicBool,
    /// (x, y del borde inferior) cuando la tarjeta va encima de la zona.
    borde_inferior: Mutex<Option<(i32, f64)>>,
    tarea: Mutex<Option<JoinHandle<()>>>,
    ultima: Mutex<Option<Peticion>>,
    /// Atajos que otro programa ya tenía ocupados.
    atajos_ocupados: Mutex<Vec<String>>,
}

const LARGO_MAXIMO: usize = 8000;

impl Estado {
    /// Corta la traducción en curso, si hay.
    fn cancelar(&self) {
        if let Some(t) = self.tarea.lock().unwrap().take() {
            t.abort();
        }
    }
}

/// Lanza la traducción y va mandando el avance a la tarjeta.
fn traducir(app: &AppHandle, peticion: Peticion) {
    let estado = app.state::<Estado>();
    estado.cancelar();
    *estado.ultima.lock().unwrap() = Some(peticion.clone());
    let es_texto = matches!(peticion, Peticion::Texto { .. });
    let es_palabra = matches!(&peticion, Peticion::Texto { texto, .. } if gemini::es_palabra(texto));
    estado.modo_texto.store(es_texto, SeqCst);
    let _ = app.emit_to("tarjeta", "inicio", json!({ "texto": es_texto, "palabra": es_palabra }));

    if let Peticion::Texto { texto, destino } = &peticion {
        if let Some(t) = estado.memoria.buscar(texto, destino.as_deref()) {
            let _ = app.emit_to("tarjeta", "fin", t);
            return;
        }
    }

    let (g, modelo) = (estado.gemini.clone(), estado.config.lock().unwrap().modelo.clone());
    let app2 = app.clone();
    let tarea = tauri::async_runtime::spawn(async move {
        let r = match config::clave() {
            None => Err(Fallo::de_ajustes("Falta tu clave de API de Gemini. Pegala una vez en Ajustes.")),
            Some(clave) => {
                g.traducir(&clave, &modelo, &peticion, |t| {
                    let _ = app2.emit_to("tarjeta", "avance", t);
                })
                .await
            }
        };
        let _ = match r {
            Ok(t) => {
                if let Peticion::Texto { texto, destino } = &peticion {
                    app2.state::<Estado>().memoria.guardar(texto, destino.as_deref(), &t);
                }
                app2.emit_to("tarjeta", "fin", t)
            }
            Err(f) => app2.emit_to("tarjeta", "fallo", f),
        };
    });
    *estado.tarea.lock().unwrap() = Some(tarea);
}

// ─── Comandos que llaman las ventanas ────────────────────────────────────────
// Son async para que no corran en el hilo principal.

/// Por si la captura se hizo antes de que la ventana terminara de cargar.
#[tauri::command]
async fn selector_pendiente(app: AppHandle, estado: State<'_, Estado>, indice: usize) -> Result<Option<Value>, ()> {
    let hay = estado.seleccionando.load(SeqCst) && estado.capturas.lock().unwrap().len() > indice;
    Ok(hay.then(|| ventanas::datos_selector(&app, indice, estado.version.load(SeqCst))))
}

#[tauri::command]
async fn selector_listo(app: AppHandle, indice: usize) -> Result<(), String> {
    ventanas::mostrar_selector(&app, indice).map_err(|e| e.to_string())
}

#[tauri::command]
async fn selector_cancelar(app: AppHandle) {
    ventanas::cerrar_selectores(&app);
}

#[tauri::command]
async fn selector_confirmar(app: AppHandle, estado: State<'_, Estado>, indice: usize, zona: Zona) -> Result<(), String> {
    let c = estado.capturas.lock().unwrap().get(indice).cloned();
    ventanas::cerrar_selectores(&app);
    let Some(c) = c else { return Ok(()) };
    let (ancho, alto) = c.imagen.dimensions();
    let px = captura::a_pixeles(zona, ancho, alto);
    match captura::recortar_a_jpeg(&c.imagen, px) {
        Ok(jpeg) => {
            traducir(&app, Peticion::Imagen(jpeg));
            let zona = (c.x as f64 + px.0 as f64, c.y as f64 + px.1 as f64, px.2 as f64, px.3 as f64);
            ventanas::abrir_junto_a(&app, zona).map_err(|e| e.to_string())
        }
        Err(e) => {
            ventanas::mostrar_fallo(&app, format!("No se pudo preparar la imagen. {e}"));
            Ok(())
        }
    }
}

#[tauri::command]
async fn traducir_texto(app: AppHandle, texto: String, destino: Option<String>) {
    pedir_texto(&app, &texto, destino);
}

fn pedir_texto(app: &AppHandle, texto: &str, destino: Option<String>) {
    let texto = texto.trim().to_string();
    let largo = texto.chars().count();
    if largo > LARGO_MAXIMO {
        let f = Fallo::nuevo(format!("El texto es muy largo: tiene {largo} caracteres y el máximo es {LARGO_MAXIMO}."));
        let _ = app.emit_to("tarjeta", "fallo", f);
    } else if largo > 0 {
        let destino = destino.filter(|d| d == "es" || d == "en");
        traducir(app, Peticion::Texto { texto, destino });
    }
}

#[tauri::command]
async fn reintentar(app: AppHandle, estado: State<'_, Estado>) -> Result<(), ()> {
    let ultima = estado.ultima.lock().unwrap().clone();
    if let Some(p) = ultima {
        traducir(&app, p);
    }
    Ok(())
}

#[tauri::command]
async fn copiar(app: AppHandle, texto: String) -> Result<(), String> {
    app.clipboard().write_text(texto).map_err(|e| e.to_string())
}

#[tauri::command]
async fn tarjeta_medir(app: AppHandle, ancho: f64, alto: f64) -> Result<(), String> {
    ventanas::ajustar_tamano(&app, ancho.clamp(300.0, 1000.0), alto.clamp(60.0, 900.0)).map_err(|e| e.to_string())
}

#[tauri::command]
async fn tarjeta_cerrar(app: AppHandle) {
    ventanas::cerrar_tarjeta(&app);
}

#[tauri::command]
async fn abrir_ajustes(app: AppHandle) {
    ventanas::cerrar_tarjeta(&app);
    ventanas::abrir_ajustes(&app);
}

#[tauri::command]
async fn ajustes_leer(app: AppHandle, estado: State<'_, Estado>) -> Result<Value, ()> {
    let config = estado.config.lock().unwrap().clone();
    Ok(json!({
        "tiene_clave": config::clave().is_some(),
        "inicio": app.autolaunch().is_enabled().unwrap_or(false),
        "guardadas": estado.memoria.cantidad(),
        "atajos_ocupados": *estado.atajos_ocupados.lock().unwrap(),
        "config": config,
    }))
}

/// Comprueba la clave con Google antes de guardarla.
#[tauri::command]
async fn ajustes_clave(estado: State<'_, Estado>, clave: String) -> Result<(), String> {
    let clave = clave.trim().to_string();
    if clave.is_empty() {
        return Err("Pegá tu clave primero.".into());
    }
    let modelo = estado.config.lock().unwrap().modelo.clone();
    estado.gemini.verificar(&clave, &modelo).await.map_err(|f| f.mensaje)?;
    config::guardar_clave(&clave)
}

#[tauri::command]
async fn ajustes_quitar_clave() -> Result<(), String> {
    config::borrar_clave()
}

#[tauri::command]
async fn ajustes_modelo(app: AppHandle, estado: State<'_, Estado>, modelo: String) -> Result<String, String> {
    let modelo = match modelo.trim().trim_start_matches("models/") {
        "" => Config::default().modelo,
        m => m.to_string(),
    };
    if !modelo.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) {
        return Err("Ese nombre de modelo no es válido.".into());
    }
    if let Some(clave) = config::clave() {
        estado.gemini.verificar(&clave, &modelo).await.map_err(|f| f.mensaje)?;
    }
    let mut c = estado.config.lock().unwrap();
    c.modelo = modelo.clone();
    config::guardar(&app, &c)?;
    Ok(modelo)
}

#[tauri::command]
async fn ajustes_al_soltar(app: AppHandle, estado: State<'_, Estado>, activo: bool) -> Result<(), String> {
    let mut c = estado.config.lock().unwrap();
    c.traducir_al_soltar = activo;
    config::guardar(&app, &c)
}

#[tauri::command]
async fn ajustes_borrar_memoria(estado: State<'_, Estado>) -> Result<(), String> {
    estado.memoria.borrar()
}

#[tauri::command]
async fn ajustes_inicio(app: AppHandle, activo: bool) -> Result<(), String> {
    bandeja::cambiar_inicio(&app, activo)
}

// ─── Arranque ────────────────────────────────────────────────────────────────

fn registrar_atajos(app: &AppHandle) {
    let estado = app.state::<Estado>();
    let c = estado.config.lock().unwrap().clone();
    let acciones: [(&str, fn(&AppHandle)); 2] = [
        (&c.atajo_pantalla, ventanas::iniciar_captura),
        (&c.atajo_texto, ventanas::alternar_texto),
    ];
    for (atajo, accion) in acciones {
        let r = app.global_shortcut().on_shortcut(atajo, move |app, _, e| {
            if e.state == ShortcutState::Pressed {
                accion(app);
            }
        });
        if let Err(e) = r {
            eprintln!("No se pudo registrar {atajo}: {e}");
            estado.atajos_ocupados.lock().unwrap().push(atajo.to_string());
        }
    }
}

fn main() {
    tauri::Builder::default()
        // Debe ir primero: si ya está abierto, solo muestra los ajustes.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| ventanas::abrir_ajustes(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .register_uri_scheme_protocol("captura", |ctx, pedido| {
            let indice = pedido.uri().path().trim_matches('/').parse::<usize>().ok();
            let estado = ctx.app_handle().state::<Estado>();
            let captura = indice.and_then(|i| estado.capturas.lock().unwrap().get(i).cloned());
            let r = http::Response::builder().header("Cache-Control", "no-store");
            match captura {
                Some(c) => r.header("Content-Type", "image/bmp").body(c.bmp.clone()),
                None => r.status(404).body(Vec::new()),
            }
            .unwrap()
        })
        .invoke_handler(tauri::generate_handler![
            selector_pendiente,
            selector_listo,
            selector_cancelar,
            selector_confirmar,
            traducir_texto,
            reintentar,
            copiar,
            tarjeta_medir,
            tarjeta_cerrar,
            abrir_ajustes,
            ajustes_leer,
            ajustes_clave,
            ajustes_quitar_clave,
            ajustes_modelo,
            ajustes_al_soltar,
            ajustes_inicio,
            ajustes_borrar_memoria,
        ])
        .on_window_event(|ventana, evento| {
            // Alt+F4 esconde el selector y la tarjeta; no los destruye.
            if let WindowEvent::CloseRequested { api, .. } = evento {
                let app = ventana.app_handle().clone();
                if ventana.label() == "tarjeta" {
                    api.prevent_close();
                    ventanas::cerrar_tarjeta(&app);
                } else if ventana.label().starts_with("selector-") {
                    api.prevent_close();
                    std::thread::spawn(move || ventanas::cerrar_selectores(&app));
                }
            }
        })
        .setup(|app| {
            let app = app.handle();
            app.manage(Estado {
                config: Mutex::new(config::leer(app)),
                gemini: Gemini::nuevo(),
                memoria: Memoria::abrir(app.path().app_local_data_dir().ok().map(|d| d.join("traducciones.json"))),
                capturas: Mutex::default(),
                version: AtomicU64::new(0),
                seleccionando: AtomicBool::new(false),
                modo_texto: AtomicBool::new(false),
                abriendo: AtomicBool::new(false),
                borde_inferior: Mutex::default(),
                tarea: Mutex::default(),
                ultima: Mutex::default(),
                atajos_ocupados: Mutex::default(),
            });
            ventanas::preparar(app)?;
            bandeja::crear(app)?;
            registrar_atajos(app);
            let ocupados = !app.state::<Estado>().atajos_ocupados.lock().unwrap().is_empty();
            if config::clave().is_none() || ocupados {
                ventanas::abrir_ajustes(app);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el traductor");
}
