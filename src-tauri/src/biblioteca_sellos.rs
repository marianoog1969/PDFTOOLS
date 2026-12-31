//! Biblioteca de sellos y firmas escaneados (imágenes), como en Sellador PDF.
//!
//! - Las imágenes propias se guardan como PNG en `<datos de la app>\sellos\` con un índice
//!   `biblioteca.json`.
//! - Si en el equipo está la biblioteca de **Sellador PDF** (`<datos>\es.sgiip.cis.selladorpdf\biblioteca`),
//!   sus sellos y firmas también se ofrecen (solo lectura): no hace falta importarlos otra vez.
//! - Al importar se quita el fondo (blanco del escaneo o fondo gris/cuadrícula dejando la tinta de
//!   color) y se recortan los márgenes vacíos. Mismo tratamiento que Sellador PDF.

use base64::Engine;
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const LADO_MAX: u32 = 1600;
const LADO_MINIATURA: u32 = 360;
const ID_SELLADOR: &str = "es.sgiip.cis.selladorpdf";

static DIR_DATOS: OnceLock<PathBuf> = OnceLock::new();

/// Se llama una vez al arrancar con la carpeta de datos de la app.
pub fn iniciar(dir_datos: PathBuf) { let _ = DIR_DATOS.set(dir_datos); }

fn dir_propio() -> Result<PathBuf, String> {
    DIR_DATOS.get().map(|d| d.join("sellos")).ok_or_else(|| "La biblioteca de sellos no está disponible".into())
}

fn dir_sellador() -> Option<PathBuf> {
    let d = DIR_DATOS.get()?.parent()?.join(ID_SELLADOR).join("biblioteca");
    d.is_dir().then_some(d)
}

/// Entrada del índice (mismo formato que el `biblioteca.json` de Sellador PDF).
#[derive(Serialize, Deserialize, Clone)]
struct Asset {
    id: String,
    name: String,
    /// "sello" | "firma"
    kind: String,
    w: u32,
    h: u32,
    #[serde(default)]
    created: u64,
}

/// Lo que ve la interfaz.
#[derive(Serialize, Clone)]
pub struct ItemSello {
    /// "p:<id>" (propio) o "s:<id>" (de Sellador PDF)
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub w: u32,
    pub h: u32,
    /// "pdftool" | "sellador"
    pub origen: String,
    /// Miniatura PNG como data URL
    pub miniatura: String,
}

fn leer_indice(dir: &Path) -> Vec<Asset> {
    fs::read_to_string(dir.join("biblioteca.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn guardar_indice(dir: &Path, lista: &[Asset]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let s = serde_json::to_string_pretty(lista).map_err(|e| e.to_string())?;
    fs::write(dir.join("biblioteca.json"), s).map_err(|e| e.to_string())
}

fn id_valido(id: &str) -> bool { !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }

/// Ruta del PNG de un sello de la biblioteca a partir de su id ("p:…" o "s:…").
pub fn ruta_png(id: &str) -> Result<PathBuf, String> {
    let (origen, resto) = id.split_once(':').ok_or("Sello de imagen no válido")?;
    if !id_valido(resto) { return Err("Sello de imagen no válido".into()); }
    let dir = match origen {
        "p" => dir_propio()?,
        "s" => dir_sellador().ok_or("No se encuentra la biblioteca de Sellador PDF")?,
        _ => return Err("Sello de imagen no válido".into()),
    };
    let p = dir.join(format!("{resto}.png"));
    if p.is_file() { Ok(p) } else { Err("La imagen del sello ya no está en la biblioteca".into()) }
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

fn png_bytes(im: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut c = std::io::Cursor::new(Vec::new());
    im.write_to(&mut c, ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(c.into_inner())
}

fn miniatura(ruta: &Path) -> String {
    let Ok(img) = image::open(ruta) else { return String::new() };
    let img = if img.width().max(img.height()) > LADO_MINIATURA { img.resize(LADO_MINIATURA, LADO_MINIATURA, FilterType::Triangle) } else { img };
    png_bytes(&img.to_rgba8()).map(|b| data_url(&b)).unwrap_or_default()
}

/// Sellos y firmas propios y, después, los de Sellador PDF.
pub fn listar() -> Vec<ItemSello> {
    let mut v = Vec::new();
    for (pref, origen, dir) in [("p", "pdftool", dir_propio().ok()), ("s", "sellador", dir_sellador())] {
        let Some(dir) = dir else { continue };
        for a in leer_indice(&dir) {
            if !id_valido(&a.id) { continue; }
            let ruta = dir.join(format!("{}.png", a.id));
            if !ruta.is_file() { continue; }
            v.push(ItemSello { id: format!("{pref}:{}", a.id), nombre: a.name, tipo: a.kind, w: a.w, h: a.h, origen: origen.into(), miniatura: miniatura(&ruta) });
        }
    }
    v
}

// ───────────────────────── quitar fondo (como Sellador PDF) ─────────────────────────

/// Fondo blanco (escaneo / foto) → transparente, conservando el color de la tinta.
fn quitar_blanco(im: &mut RgbaImage) {
    for p in im.pixels_mut() {
        let [r, g, b, a0] = p.0;
        if a0 == 0 { continue; }
        let m = r.min(g).min(b) as f32;
        let a = 255.0 - m;
        let alfa = ((a - 22.0) * 255.0 / (255.0 - 22.0)).clamp(0.0, 255.0);
        if alfa <= 0.0 || a <= 0.0 { p.0 = [0, 0, 0, 0]; continue; }
        let des = |c: u8| (255.0 - (255.0 - c as f32) * 255.0 / a).clamp(0.0, 255.0) as u8;
        p.0 = [des(r), des(g), des(b), alfa as u8];
    }
}

fn croma(p: &image::Rgba<u8>) -> u8 { p.0[..3].iter().max().unwrap() - p.0[..3].iter().min().unwrap() }

/// Fondo gris/blanco (o cuadrícula de «transparencia» falsa): se deja solo la tinta de color.
fn quitar_fondo_color(im: &mut RgbaImage) {
    let mut hist = [0u64; 256];
    for p in im.pixels() { hist[croma(p) as usize] += 1; }
    let total: u64 = hist.iter().sum();
    let (mut acc, mut referencia) = (0u64, 255usize);
    for (c, n) in hist.iter().enumerate() {
        acc += n;
        if acc * 100 >= total * 97 { referencia = c; break; }
    }
    let referencia = referencia.max(40) as f32;
    let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
    for p in im.pixels() {
        if croma(p) as f32 >= 0.85 * referencia { sr += p.0[0] as u64; sg += p.0[1] as u64; sb += p.0[2] as u64; n += 1; }
    }
    if n == 0 { return; }
    let tinta = [(sr / n) as u8, (sg / n) as u8, (sb / n) as u8];
    for p in im.pixels_mut() {
        let a = ((croma(p) as f32 - 14.0) / (referencia * 0.9 - 14.0)).clamp(0.0, 1.0);
        p.0 = if a <= 0.0 { [0, 0, 0, 0] } else { [tinta[0], tinta[1], tinta[2], (a * 255.0) as u8] };
    }
}

fn percentil_croma(im: &RgbaImage, por_mil: u64) -> u8 {
    let mut hist = [0u64; 256];
    for p in im.pixels() { hist[croma(p) as usize] += 1; }
    let total: u64 = hist.iter().sum();
    let mut acc = 0u64;
    for (c, n) in hist.iter().enumerate() {
        acc += n;
        if acc * 1000 >= total * por_mil { return c as u8; }
    }
    255
}

/// Conservar si ya tiene transparencia; tinta de color si hay color saturado; si no, quitar blanco.
fn modo_auto(im: &RgbaImage) -> &'static str {
    let total = im.pixels().len().max(1);
    let transparentes = im.pixels().filter(|p| p.0[3] < 250).count();
    if transparentes * 100 > total { "none" } else if percentil_croma(im, 995) > 60 { "color" } else { "white" }
}

fn recortar(im: RgbaImage) -> RgbaImage {
    let (w, h) = im.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for (x, y, p) in im.enumerate_pixels() {
        if p.0[3] > 10 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); }
    }
    if x1 < x0 || y1 < y0 { return im; }
    let m = 2;
    let (x0, y0) = (x0.saturating_sub(m), y0.saturating_sub(m));
    let (x1, y1) = ((x1 + m).min(w - 1), (y1 + m).min(h - 1));
    image::imageops::crop_imm(&im, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

/// Lee la imagen, quita el fondo según `modo` ("auto" | "white" | "color" | "none"), recorta y limita el tamaño.
pub fn procesar(origen: &Path, modo: &str) -> Result<RgbaImage, String> {
    let bytes = fs::read(origen).map_err(|e| format!("No se pudo leer {}: {e}", origen.display()))?;
    let img: DynamicImage = image::load_from_memory(&bytes)
        .map_err(|e| format!("Imagen no válida ({}): {e}", origen.display()))?;
    let mut im = img.to_rgba8();
    match if modo == "auto" { modo_auto(&im) } else { modo } {
        "white" => quitar_blanco(&mut im),
        "color" => quitar_fondo_color(&mut im),
        _ => {}
    }
    let mut im = recortar(im);
    let (w, h) = im.dimensions();
    if w.max(h) > LADO_MAX {
        let k = LADO_MAX as f32 / w.max(h) as f32;
        im = image::imageops::resize(&im, ((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1), FilterType::Lanczos3);
    }
    Ok(im)
}

/// Vista previa de cómo quedará la imagen importada (data URL PNG).
pub fn vista_previa(origen: &Path, modo: &str) -> Result<String, String> {
    let im = procesar(origen, modo)?;
    let im = if im.width().max(im.height()) > 600 { DynamicImage::ImageRgba8(im).resize(600, 600, FilterType::Triangle).to_rgba8() } else { im };
    Ok(data_url(&png_bytes(&im)?))
}

pub fn importar(origen: &Path, nombre: &str, tipo: &str, modo: &str) -> Result<ItemSello, String> {
    if tipo != "sello" && tipo != "firma" { return Err("Tipo no válido (sello / firma)".into()); }
    let dir = dir_propio()?;
    let im = procesar(origen, modo)?;
    let (w, h) = im.dimensions();
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("a{n:x}");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ruta = dir.join(format!("{id}.png"));
    im.save_with_format(&ruta, ImageFormat::Png).map_err(|e| e.to_string())?;
    let creado = (n / 1_000_000_000) as u64;
    let nombre = if nombre.trim().is_empty() { origen.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() } else { nombre.trim().to_string() };
    let mut lista = leer_indice(&dir);
    lista.push(Asset { id: id.clone(), name: nombre.clone(), kind: tipo.into(), w, h, created: creado });
    guardar_indice(&dir, &lista)?;
    Ok(ItemSello { id: format!("p:{id}"), nombre, tipo: tipo.into(), w, h, origen: "pdftool".into(), miniatura: miniatura(&ruta) })
}

/// Quita un sello propio (los de Sellador PDF no se tocan).
pub fn borrar(id: &str) -> Result<(), String> {
    let resto = id.strip_prefix("p:").ok_or("Solo se pueden quitar los sellos importados en PDF Tool (los de Sellador PDF se gestionan allí)")?;
    if !id_valido(resto) { return Err("Sello de imagen no válido".into()); }
    let dir = dir_propio()?;
    let mut lista = leer_indice(&dir);
    lista.retain(|a| a.id != resto);
    guardar_indice(&dir, &lista)?;
    let _ = fs::remove_file(dir.join(format!("{resto}.png")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_fondo_blanco_y_recorta() {
        // 40x20 blanco con un trazo azul en el centro
        let mut im = RgbaImage::from_pixel(40, 20, image::Rgba([255, 255, 255, 255]));
        for x in 10..30 { for y in 8..12 { im.put_pixel(x, y, image::Rgba([20, 40, 160, 255])); } }
        assert_eq!(modo_auto(&im), "color");
        let mut b = im.clone();
        quitar_blanco(&mut b);
        assert_eq!(b.get_pixel(0, 0).0[3], 0);
        assert!(b.get_pixel(15, 10).0[3] > 200);
        let r = recortar(b);
        assert!(r.width() <= 24 && r.height() <= 8);
    }

    #[test]
    fn ids_seguros() {
        assert!(id_valido("a18c2f"));
        assert!(!id_valido("../x"));
        assert!(ruta_png("p:../../x").is_err());
        assert!(ruta_png("z:abc").is_err());
    }
}
