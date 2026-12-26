//! Preferencias (config.json) y clave de API (Administrador de credenciales de Windows).

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

const SERVICIO: &str = "traductor-pantalla";
const VERSION: u32 = 2;
const USUARIO: &str = "gemini-api-key";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub modelo: String,
    /// Si es true, traduce apenas se suelta el mouse, sin pasar por el ajuste.
    pub traducir_al_soltar: bool,
    pub atajo_pantalla: String,
    pub atajo_texto: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION,
            modelo: "gemini-3.5-flash-lite".into(),
            traducir_al_soltar: false,
            atajo_pantalla: "Alt+A".into(),
            atajo_texto: "Alt+Q".into(),
        }
    }
}

fn ruta(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("config.json"))
}

pub fn leer(app: &AppHandle) -> Config {
    ruta(app)
        .and_then(|r| fs::read_to_string(r).ok())
        .and_then(|t| interpretar(&t))
        .unwrap_or_default()
}

fn interpretar(texto: &str) -> Option<Config> {
    let mut valor: serde_json::Value = serde_json::from_str(texto).ok()?;
    let datos = valor.as_object_mut()?;
    // Las configuraciones de antes no tienen versión: pasan al atajo nuevo,
    // salvo que la persona ya hubiera elegido otro.
    if !datos.contains_key("version") && datos.get("atajo_pantalla").is_some_and(|a| a == "Ctrl+Shift+Q") {
        datos.remove("atajo_pantalla");
    }
    serde_json::from_value(valor).ok()
}

pub fn guardar(app: &AppHandle, config: &Config) -> Result<(), String> {
    let ruta = ruta(app).ok_or("No se encontró la carpeta de configuración.")?;
    if let Some(carpeta) = ruta.parent() {
        fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    }
    let texto = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(ruta, texto).map_err(|e| format!("No se pudo guardar la configuración: {e}"))
}

pub fn clave() -> Option<String> {
    keyring::Entry::new(SERVICIO, USUARIO)
        .and_then(|e| e.get_password())
        .ok()
        .or_else(|| std::env::var("GEMINI_API_KEY").ok())
        .filter(|c| !c.trim().is_empty())
}

pub fn guardar_clave(clave: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICIO, USUARIO)
        .and_then(|e| e.set_password(clave))
        .map_err(|e| format!("Windows no pudo guardar la clave: {e}"))
}

pub fn borrar_clave() -> Result<(), String> {
    match keyring::Entry::new(SERVICIO, USUARIO).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Windows no pudo borrar la clave: {e}")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pasa_al_atajo_nuevo_sin_pisar_uno_elegido() {
        let atajo = |t| interpretar(t).unwrap().atajo_pantalla;
        assert_eq!(atajo(r#"{"atajo_pantalla":"Ctrl+Shift+Q"}"#), "Alt+A");
        assert_eq!(atajo(r#"{"atajo_pantalla":"Alt+S"}"#), "Alt+S");
        assert_eq!(atajo(r#"{"version":2,"atajo_pantalla":"Ctrl+Shift+Q"}"#), "Ctrl+Shift+Q");
        assert!(interpretar(r#"{"traducir_al_soltar":true}"#).unwrap().traducir_al_soltar);
    }
}
