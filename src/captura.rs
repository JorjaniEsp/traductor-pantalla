//! Captura de todos los monitores y preparación del recorte.

use image::{codecs, imageops, DynamicImage, RgbaImage};
use std::thread;

/// Suficiente para leer letra pequeña en capturas anchas sin mandar de más.
const LADO_MAXIMO: u32 = 1600;
const CALIDAD_JPEG: u8 = 82;

pub struct Captura {
    pub x: i32,
    pub y: i32,
    pub imagen: RgbaImage,
    /// La misma imagen en BMP: no se comprime, así el selector abre más rápido.
    pub bmp: Vec<u8>,
}

/// Zona elegida, en fracciones (0 a 1) del monitor. Así no importa la escala de Windows.
#[derive(Clone, Copy, serde::Deserialize)]
pub struct Zona {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

pub fn capturar_monitores() -> Result<Vec<Captura>, String> {
    let monitores = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let mut capturas = Vec::new();
    for monitor in monitores {
        let x = monitor.x().map_err(|e| e.to_string())?;
        let y = monitor.y().map_err(|e| e.to_string())?;
        let imagen = monitor.capture_image().map_err(|e| e.to_string())?;
        capturas.push((x, y, imagen));
    }
    if capturas.is_empty() {
        return Err("No se encontró ningún monitor.".into());
    }

    thread::scope(|s| {
        let hilos: Vec<_> = capturas
            .into_iter()
            .map(|(x, y, imagen)| {
                s.spawn(move || {
                    let bmp = a_bmp(&imagen)?;
                    Ok(Captura { x, y, imagen, bmp })
                })
            })
            .collect();
        hilos
            .into_iter()
            .map(|h| h.join().map_err(|_| "Falló la captura.".to_string())?)
            .collect()
    })
}

fn a_bmp(imagen: &RgbaImage) -> Result<Vec<u8>, String> {
    let (ancho, alto) = imagen.dimensions();
    let mut rgb = Vec::with_capacity(ancho as usize * alto as usize * 3);
    for p in imagen.as_raw().chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    let mut salida = Vec::with_capacity(rgb.len() + 64);
    codecs::bmp::BmpEncoder::new(&mut salida)
        .encode(&rgb, ancho, alto, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(salida)
}

/// Pasa la zona a píxeles (x, y, ancho, alto), siempre dentro de la imagen.
pub fn a_pixeles(zona: Zona, ancho: u32, alto: u32) -> (u32, u32, u32, u32) {
    let px = |f: f64, total: u32| (f.clamp(0.0, 1.0) * total as f64).round() as u32;
    let x1 = px(zona.x, ancho).min(ancho.saturating_sub(1));
    let y1 = px(zona.y, alto).min(alto.saturating_sub(1));
    let x2 = px(zona.x + zona.ancho, ancho).clamp(x1 + 1, ancho);
    let y2 = px(zona.y + zona.alto, alto).clamp(y1 + 1, alto);
    (x1, y1, x2 - x1, y2 - y1)
}

/// Recorta, reduce si hace falta, pasa a grises y comprime en JPEG.
pub fn recortar_a_jpeg(
    imagen: &RgbaImage,
    (x, y, ancho, alto): (u32, u32, u32, u32),
) -> Result<Vec<u8>, String> {
    let recorte = imageops::crop_imm(imagen, x, y, ancho, alto).to_image();
    let mut recorte = DynamicImage::ImageRgba8(recorte).to_luma8();
    let lado = ancho.max(alto);
    if lado > LADO_MAXIMO {
        let f = LADO_MAXIMO as f64 / lado as f64;
        let nuevo = |v: u32| ((v as f64 * f).round() as u32).max(1);
        recorte = imageops::resize(
            &recorte,
            nuevo(ancho),
            nuevo(alto),
            imageops::FilterType::Lanczos3,
        );
    }
    let mut jpeg = Vec::new();
    codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, CALIDAD_JPEG)
        .encode_image(&recorte)
        .map_err(|e| e.to_string())?;
    Ok(jpeg)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_zona_nunca_se_sale_de_la_imagen() {
        let z = |x, y, ancho, alto| Zona { x, y, ancho, alto };
        assert_eq!(a_pixeles(z(0.25, 0.5, 0.5, 0.25), 1920, 1200), (480, 600, 960, 300));
        assert_eq!(a_pixeles(z(0.0, 0.0, 1.0, 1.0), 1920, 1200), (0, 0, 1920, 1200));
        assert_eq!(a_pixeles(z(-1.0, 0.9, 5.0, 5.0), 100, 100), (0, 90, 100, 10));
        assert_eq!(a_pixeles(z(1.0, 1.0, 0.0, 0.0), 100, 100), (99, 99, 1, 1));
    }

    #[test]
    fn el_recorte_grande_se_reduce() {
        let img = RgbaImage::from_pixel(3200, 400, image::Rgba([255, 255, 255, 255]));
        let jpeg = recortar_a_jpeg(&img, (0, 0, 3200, 400)).unwrap();
        let leida = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((leida.width(), leida.height()), (1600, 200));
    }

    #[test]
    fn el_bmp_conserva_los_colores() {
        let img = RgbaImage::from_pixel(3, 2, image::Rgba([10, 200, 30, 255]));
        let leida = image::load_from_memory(&a_bmp(&img).unwrap()).unwrap().to_rgb8();
        assert_eq!(leida.get_pixel(2, 1).0, [10, 200, 30]);
    }
}
