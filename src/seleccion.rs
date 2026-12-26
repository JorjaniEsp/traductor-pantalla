//! Lee el texto seleccionado en otro programa y deja el portapapeles como estaba.
//!
//! Se simula Ctrl+Insert, que copia igual que Ctrl+C pero no corta procesos en una terminal.

use arboard::{Clipboard, ImageData, Set};
use std::{path::PathBuf, thread, time::Duration};

pub struct Seleccion {
    pub texto: String,
    /// Los editores copian la línea entera, con su salto final, cuando no hay nada
    /// seleccionado. En ese caso no se sabe si la persona quería traducirla.
    pub dudosa: bool,
}

pub fn leer() -> Option<Seleccion> {
    let mut portapapeles = Clipboard::new().ok()?;
    let previo = Previo::guardar(&mut portapapeles);
    let marca = sistema::marca(&mut portapapeles);
    sistema::copiar();

    let mut cambio = false;
    for _ in 0..22 {
        thread::sleep(Duration::from_millis(10));
        if sistema::marca(&mut portapapeles) != marca {
            cambio = true;
            break;
        }
    }
    if !cambio {
        return None;
    }
    // Algunos programas vacían el portapapeles un instante antes de llenarlo.
    let mut texto = None;
    for _ in 0..8 {
        thread::sleep(Duration::from_millis(12));
        texto = portapapeles.get_text().ok().filter(|t| !t.is_empty());
        if texto.is_some() {
            break;
        }
    }
    previo.devolver(&mut portapapeles);
    interpretar(&texto?)
}

fn interpretar(texto: &str) -> Option<Seleccion> {
    let limpio = texto.trim();
    if limpio.is_empty() {
        return None;
    }
    Some(Seleccion {
        texto: limpio.replace("\r\n", "\n"),
        dudosa: texto.ends_with('\n') && !limpio.contains('\n'),
    })
}

/// Lo que había en el portapapeles antes de tocarlo.
enum Previo {
    Nada,
    Archivos(Vec<PathBuf>),
    Html(String, Option<String>),
    Texto(String),
    Imagen(ImageData<'static>),
}

impl Previo {
    fn guardar(p: &mut Clipboard) -> Self {
        if let Some(a) = p.get().file_list().ok().filter(|a| !a.is_empty()) {
            return Self::Archivos(a);
        }
        let texto = p.get_text().ok();
        if let Some(h) = p.get().html().ok().filter(|h| !h.is_empty()) {
            return Self::Html(h, texto);
        }
        if let Some(t) = texto {
            return Self::Texto(t);
        }
        p.get_image().map_or(Self::Nada, Self::Imagen)
    }

    fn devolver(self, p: &mut Clipboard) {
        let _ = match self {
            Self::Nada => p.clear(),
            Self::Archivos(a) => sin_historial(p.set()).file_list(&a),
            Self::Html(h, t) => sin_historial(p.set()).html(h, t),
            Self::Texto(t) => sin_historial(p.set()).text(t),
            Self::Imagen(i) => sin_historial(p.set()).image(i),
        };
    }
}

/// Lo que se devuelve ya estaba en el historial de Windows (Win+V): no hay que repetirlo.
fn sin_historial(s: Set<'_>) -> Set<'_> {
    #[cfg(windows)]
    let s = arboard::SetExtWindows::exclude_from_history(s);
    s
}

#[cfg(windows)]
mod sistema {
    use windows_sys::Win32::{
        System::DataExchange::GetClipboardSequenceNumber,
        UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_CONTROL, VK_INSERT, VK_LMENU, VK_LSHIFT,
            VK_LWIN, VK_RMENU, VK_RSHIFT, VK_RWIN,
        },
    };

    /// Número que Windows aumenta cada vez que cambia el portapapeles.
    pub fn marca(_: &mut arboard::Clipboard) -> u64 {
        unsafe { GetClipboardSequenceNumber() as u64 }
    }

    pub fn copiar() {
        let tecla = |vk: u16, soltar: bool| {
            let extendida = matches!(vk, VK_INSERT | VK_RMENU | VK_LWIN | VK_RWIN);
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: if soltar { KEYEVENTF_KEYUP } else { 0 }
                            | if extendida { KEYEVENTF_EXTENDEDKEY } else { 0 },
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }
        };
        // Las teclas del atajo siguen apretadas. Se sueltan con Ctrl ya abajo, para que
        // el programa no interprete un Alt solo y abra su menú.
        let mut teclas = vec![tecla(VK_CONTROL, false)];
        for vk in [VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN] {
            if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
                teclas.push(tecla(vk, true));
            }
        }
        teclas.push(tecla(VK_INSERT, false));
        teclas.push(tecla(VK_INSERT, true));
        teclas.push(tecla(VK_CONTROL, true));
        unsafe {
            SendInput(teclas.len() as u32, teclas.as_ptr(), size_of::<INPUT>() as i32);
        }
    }
}

/// Solo para desarrollar en Linux.
#[cfg(not(windows))]
mod sistema {
    use std::hash::{DefaultHasher, Hash, Hasher};

    pub fn marca(p: &mut arboard::Clipboard) -> u64 {
        let mut h = DefaultHasher::new();
        p.get_text().ok().hash(&mut h);
        h.finish()
    }

    pub fn copiar() {
        let _ = std::process::Command::new("xdotool")
            .args(["key", "--clearmodifiers", "ctrl+Insert"])
            .status();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_una_seleccion_de_una_linea_copiada_sola() {
        assert!(!interpretar("deprecated").unwrap().dudosa);
        assert!(interpretar("    int a = 1;\r\n").unwrap().dudosa);
        let varias = interpretar("uno\r\ndos\r\n").unwrap();
        assert_eq!((varias.texto.as_str(), varias.dudosa), ("uno\ndos", false));
        assert!(interpretar(" \n ").is_none());
    }
}
