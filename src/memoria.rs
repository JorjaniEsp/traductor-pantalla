//! Recuerda lo ya traducido en la ventanita. Se guarda solo en esta computadora.

use crate::gemini::Traduccion;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex};

/// Sube cuando cambia el formato de las respuestas, para no mostrar las viejas.
const VERSION: u32 = 1;
const MAXIMO: usize = 1500;
/// Los textos largos rara vez se repiten y ocuparían de más.
const LARGO_MAXIMO: usize = 600;

#[derive(Serialize, Deserialize)]
struct Entrada {
    texto: String,
    /// Idioma pedido con Tab, o vacío si se detectó solo.
    pedido: String,
    traduccion: Traduccion,
}

#[derive(Default, Serialize, Deserialize)]
struct Datos {
    version: u32,
    entradas: Vec<Entrada>,
}

pub struct Memoria {
    ruta: Option<PathBuf>,
    datos: Mutex<Datos>,
}

impl Memoria {
    pub fn abrir(ruta: Option<PathBuf>) -> Self {
        let datos = ruta
            .as_ref()
            .and_then(|r| fs::read_to_string(r).ok())
            .and_then(|t| serde_json::from_str::<Datos>(&t).ok())
            .filter(|d| d.version == VERSION)
            .unwrap_or(Datos { version: VERSION, entradas: Vec::new() });
        Self { ruta, datos: Mutex::new(datos) }
    }

    pub fn buscar(&self, texto: &str, pedido: Option<&str>) -> Option<Traduccion> {
        let datos = self.datos.lock().unwrap();
        let e = datos
            .entradas
            .iter()
            .find(|e| e.texto == texto && e.pedido == pedido.unwrap_or_default())?;
        Some(e.traduccion.clone())
    }

    pub fn guardar(&self, texto: &str, pedido: Option<&str>, traduccion: &Traduccion) {
        if texto.chars().count() > LARGO_MAXIMO || self.buscar(texto, pedido).is_some() {
            return;
        }
        let mut datos = self.datos.lock().unwrap();
        if datos.entradas.len() >= MAXIMO {
            datos.entradas.remove(0);
        }
        datos.entradas.push(Entrada {
            texto: texto.into(),
            pedido: pedido.unwrap_or_default().into(),
            traduccion: traduccion.clone(),
        });
        // Si no se puede escribir en disco, al menos se recuerda hasta cerrar la app.
        if let Some(r) = &self.ruta {
            if let Some(carpeta) = r.parent() {
                let _ = fs::create_dir_all(carpeta);
            }
            if let Ok(t) = serde_json::to_string(&*datos) {
                let _ = fs::write(r, t);
            }
        }
    }

    pub fn cantidad(&self) -> usize {
        self.datos.lock().unwrap().entradas.len()
    }

    pub fn borrar(&self) -> Result<(), String> {
        let mut datos = self.datos.lock().unwrap();
        if let Some(r) = self.ruta.as_ref().filter(|r| r.exists()) {
            fs::remove_file(r).map_err(|e| format!("No se pudo borrar: {e}"))?;
        }
        datos.entradas.clear();
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn recuerda_al_reabrir_y_borra_de_verdad() {
        let ruta = std::env::temp_dir().join(format!("traductor-{}/memoria.json", std::process::id()));
        let t = |s: &str| Traduccion { traduccion: s.into(), ..Default::default() };
        let m = Memoria::abrir(Some(ruta.clone()));
        m.guardar("real", None, &t("verdadero"));
        m.guardar("real", Some("en"), &t("royal"));
        m.guardar(&"a".repeat(601), None, &t("largo"));

        let m = Memoria::abrir(Some(ruta.clone()));
        assert_eq!(m.cantidad(), 2);
        assert_eq!(m.buscar("real", None).unwrap().traduccion, "verdadero");
        assert_eq!(m.buscar("real", Some("en")).unwrap().traduccion, "royal");
        assert!(m.buscar("real", Some("es")).is_none());

        m.borrar().unwrap();
        assert!(!ruta.exists());
        assert_eq!(Memoria::abrir(Some(ruta)).cantidad(), 0);
    }
}
