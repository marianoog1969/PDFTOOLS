//! Dibujo de páginas a PNG con **hayro** (Rust puro, sin programas externos).
//!
//! Sustituye a Ghostscript para ver páginas, miniaturas, vistas previas, tachado real y la
//! imagen que se pasa al OCR. Si hayro no puede con un archivo (PDF raro o dañado), quien llama
//! puede recurrir a Ghostscript como respaldo: ver `png_pagina` / `png_todas` en lib.rs.
//!
//! hayro dibuja la página tal como se ve: aplica /CropBox y /Rotate, igual que Ghostscript con
//! `-dUseCropBox`, así que las coordenadas normalizadas del visor siguen valiendo.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Lado máximo en píxeles: vello_cpu trabaja con u16 y una página enorme a mucha resolución
/// desbordaría. Si se pasa, se reduce la escala para que quepa.
const LADO_MAX: f32 = 8000.0;

fn abrir(ruta: &str) -> Result<Pdf, String> {
    let datos = std::fs::read(ruta).map_err(|e| format!("No se pudo leer el PDF: {e}"))?;
    Pdf::new(datos).map_err(|e| format!("hayro no pudo abrir el PDF: {e:?}"))
}

fn escala(ancho: f32, alto: f32, dpi: u32) -> f32 {
    let s = dpi.max(1) as f32 / 72.0;
    let lado = ancho.max(alto) * s;
    if lado > LADO_MAX { s * LADO_MAX / lado } else { s }
}

/// Ejecuta `f` atrapando un posible pánico de hayro para que no tumbe la aplicación.
fn protegido<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => Err("hayro falló al dibujar la página".into()),
    }
}

/// Dibuja UNA página (1 = primera) y devuelve el PNG.
pub fn pagina(ruta: &str, pagina: u32, dpi: u32) -> Result<Vec<u8>, String> {
    protegido(|| {
        let pdf = abrir(ruta)?;
        let paginas = pdf.pages();
        let idx = pagina.max(1) as usize - 1;
        let p = paginas.get(idx).ok_or_else(|| format!("La página {pagina} no existe"))?;
        let cache = RenderCache::new();
        let (w, h) = p.render_dimensions();
        let s = escala(w, h, dpi);
        let px = render(p, &cache, &InterpreterSettings::default(), &RenderSettings::default(),
            &PixmapSettings { x_scale: s, y_scale: s, bg_color: WHITE });
        px.into_png().map_err(|e| format!("Error al codificar PNG: {e:?}"))
    })
}

/// Dibuja TODAS las páginas. `avance(hechas, total)` se llama tras cada una; si devuelve
/// `false` se cancela y se devuelve error.
pub fn todas(ruta: &str, dpi: u32, avance: &mut dyn FnMut(usize, usize) -> bool) -> Result<Vec<Vec<u8>>, String> {
    let mut v = Vec::new();
    recorrer(ruta, dpi, &mut |hechas, total, png| { v.push(png); avance(hechas, total) })?;
    Ok(v)
}

/// Dibuja las páginas una a una y entrega cada PNG a `cada(hechas, total, png)` sin
/// guardarlas todas en memoria (para el OCR a 300 ppp). Si `cada` devuelve `false`, se cancela.
pub fn recorrer(ruta: &str, dpi: u32, cada: &mut dyn FnMut(usize, usize, Vec<u8>) -> bool) -> Result<usize, String> {
    protegido(|| {
        let pdf = abrir(ruta)?;
        let paginas = pdf.pages();
        let total = paginas.len();
        let cache = RenderCache::new();
        let ajustes = InterpreterSettings::default();
        for (i, p) in paginas.iter().enumerate() {
            let (w, h) = p.render_dimensions();
            let s = escala(w, h, dpi);
            let px = render(p, &cache, &ajustes, &RenderSettings::default(),
                &PixmapSettings { x_scale: s, y_scale: s, bg_color: WHITE });
            let png = px.into_png().map_err(|e| format!("Error al codificar PNG: {e:?}"))?;
            if !cada(i + 1, total, png) { return Err("Operación cancelada".into()); }
        }
        Ok(total)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prueba con PDF reales si existen en /tmp/muestras (se omite si no).
    #[test]
    fn dibuja_muestras() {
        let dir = "/tmp/muestras";
        for nombre in ["normal", "rotado"] {
            let ruta = format!("{dir}/{nombre}.pdf");
            if !std::path::Path::new(&ruta).exists() { eprintln!("sin {ruta}: se omite"); continue; }
            let png = pagina(&ruta, 1, 72).unwrap();
            let img = image::load_from_memory(&png).unwrap();
            eprintln!("{nombre}: {}x{}", img.width(), img.height());
            if nombre == "rotado" { assert!(img.width() > img.height(), "la página rotada debe salir apaisada"); }
            else { assert!(img.height() > img.width()); }
            std::fs::write(format!("{dir}/{nombre}_hayro.png"), &png).unwrap();
            let mut n = 0;
            let todas = todas(&ruta, 36, &mut |_, _| { n += 1; true }).unwrap();
            assert_eq!(todas.len(), n);
        }
    }

    #[test]
    fn archivo_no_pdf_da_error() {
        let tmp = std::env::temp_dir().join("no_es_pdf.pdf");
        std::fs::write(&tmp, b"hola").unwrap();
        assert!(pagina(&tmp.to_string_lossy(), 1, 72).is_err());
    }
}
