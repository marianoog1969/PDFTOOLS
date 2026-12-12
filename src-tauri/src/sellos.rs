//! Sellos: anotaciones PDF de tipo /Stamp (APROBADO, RECIBIDO, CONFIDENCIAL, Vº Bº…).
//!
//! A diferencia del texto y el resaltado, que se "aplanan" en el contenido de la página, los
//! sellos se guardan como **anotaciones de verdad** con su propia apariencia (/AP): Acrobat y
//! los demás visores los muestran como sellos, se pueden mover o borrar allí, y se imprimen.
//!
//! Coordenadas: igual que el resto de anotaciones, fracciones (0..1) de la página TAL COMO SE VE
//! (con /CropBox y /Rotate aplicados), desde la esquina superior izquierda.

use crate::anotaciones::{caja, rotacion, winansi_hex, Anotacion};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};

/// Anchos de Helvetica-Bold / Helvetica (1/1000 de em) para los caracteres 32..=126.
const ANCHO_NEGRITA: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778,
    722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333,
    278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
const ANCHO_NORMAL: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778,
    722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278,
    278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Letra base de una vocal acentuada / ñ / ç (tienen el mismo ancho que la letra sin acento).
fn base(c: char) -> char {
    match c {
        'Á' | 'À' | 'Ä' | 'Â' => 'A', 'É' | 'È' | 'Ë' | 'Ê' => 'E', 'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
        'Ó' | 'Ò' | 'Ö' | 'Ô' => 'O', 'Ú' | 'Ù' | 'Ü' | 'Û' => 'U', 'Ñ' => 'N', 'Ç' => 'C',
        'á' | 'à' | 'ä' | 'â' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', 'ç' => 'c',
        c => c,
    }
}

/// Ancho de `t` en ems con Helvetica (negrita o normal).
pub fn ancho_em(t: &str, negrita: bool) -> f64 {
    let tabla = if negrita { &ANCHO_NEGRITA } else { &ANCHO_NORMAL };
    t.chars().map(|c| {
        let c = base(c);
        let n = c as u32;
        if (32..=126).contains(&n) { tabla[(n - 32) as usize] as f64 } else if c == 'º' || c == 'ª' { 365.0 } else { 600.0 }
    }).sum::<f64>() / 1000.0
}

fn f(n: f64) -> String { format!("{:.3}", n) }

/// Contenido de la apariencia en un cuadro de `ancho` × `alto` puntos (orientado como se ve).
fn apariencia(ancho: f64, alto: f64, texto: &str, linea: Option<&str>, color: [f64; 3]) -> String {
    let [r, g, b] = color;
    let grosor = (alto * 0.06).clamp(1.2, 4.0);
    let m = grosor / 2.0 + 0.5;
    let (x0, y0, x1, y1) = (m, m, ancho - m, alto - m);
    let rad = ((y1 - y0) * 0.22).min((x1 - x0) / 2.0);
    let k = rad * 0.5523;
    // Rectángulo redondeado
    let ruta = format!(
        "{} {} m {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c {} {} l {} {} {} {} {} {} c h",
        f(x0 + rad), f(y0), f(x1 - rad), f(y0),
        f(x1 - rad + k), f(y0), f(x1), f(y0 + rad - k), f(x1), f(y0 + rad),
        f(x1), f(y1 - rad),
        f(x1), f(y1 - rad + k), f(x1 - rad + k), f(y1), f(x1 - rad), f(y1),
        f(x0 + rad), f(y1),
        f(x0 + rad - k), f(y1), f(x0), f(y1 - rad + k), f(x0), f(y1 - rad),
        f(x0), f(y0 + rad),
        f(x0), f(y0 + rad - k), f(x0 + rad - k), f(y0), f(x0 + rad), f(y0),
    );
    let mut c = String::new();
    // Fondo muy suave del mismo color (translúcido, no tapa lo que hay debajo) y borde
    c.push_str(&format!("q /GSFondo gs {} {} {} rg {} f Q\n", f(r), f(g), f(b), ruta));
    c.push_str(&format!("q {} w {} {} {} RG {} S Q\n", f(grosor), f(r), f(g), f(b), ruta));

    let pad = grosor + alto * 0.08;
    let util = (ancho - 2.0 * pad).max(1.0);
    let linea = linea.map(str::trim).filter(|l| !l.is_empty());
    // Banda del título: todo el alto, o el 62 % superior si hay línea de detalle
    let (banda_ini, banda_alto) = if linea.is_some() { (alto * 0.36, alto * 0.64 - grosor) } else { (grosor, alto - 2.0 * grosor) };
    let tam = (banda_alto * 0.62).min(util / ancho_em(texto, true).max(0.01)).max(2.0);
    let x = (ancho - ancho_em(texto, true) * tam) / 2.0;
    let y = banda_ini + (banda_alto - tam * 0.72) / 2.0;
    c.push_str(&format!("BT /FSelloN {} Tf {} {} {} rg {} {} Td {} Tj ET\n", f(tam), f(r), f(g), f(b), f(x), f(y), winansi_hex(texto)));
    if let Some(l) = linea {
        let t2 = (alto * 0.17).min(util / ancho_em(l, false).max(0.01)).max(2.0);
        let x2 = (ancho - ancho_em(l, false) * t2) / 2.0;
        let y2 = grosor + alto * 0.12;
        c.push_str(&format!("BT /FSello {} Tf {} {} {} rg {} {} Td {} Tj ET\n", f(t2), f(r), f(g), f(b), f(x2), f(y2), winansi_hex(l)));
    }
    c
}

fn fuente(doc: &mut Document, nombre: &[u8]) -> ObjectId {
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"Font".to_vec()));
    d.set("Subtype", Object::Name(b"Type1".to_vec()));
    d.set("BaseFont", Object::Name(nombre.to_vec()));
    d.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
    doc.add_object(Object::Dictionary(d))
}

/// Cadena de texto PDF (UTF-16BE con BOM) para /Contents y /T.
fn texto_pdf(t: &str) -> Object {
    let mut b = vec![0xFE, 0xFF];
    for u in t.encode_utf16() { b.extend_from_slice(&u.to_be_bytes()); }
    Object::String(b, StringFormat::Hexadecimal)
}

/// Nombre /Name estándar del sello (para que otros visores lo reconozcan) a partir del texto.
fn nombre_estandar(texto: &str) -> &'static str {
    match texto.to_uppercase().as_str() {
        "APROBADO" => "Approved",
        "NO APROBADO" | "RECHAZADO" => "NotApproved",
        "CONFIDENCIAL" => "Confidential",
        "BORRADOR" => "Draft",
        "FINAL" => "Final",
        "ANULADO" => "Void",
        "COMPLETADO" => "Completed",
        "SOLO INFORMACIÓN" | "SOLO INFORMACION" => "AsIs",
        "PARA REVISIÓN" | "PARA REVISION" => "ForComment",
        "COPIA" => "Experimental",
        _ => "PDFToolSello",
    }
}

/// Añade los sellos de `lista` (todos de tipo "sello") a las páginas de `doc`.
pub fn anadir(doc: &mut Document, lista: &[&Anotacion], autor: &str, fecha_pdf: &str) -> Result<(), String> {
    let paginas = doc.get_pages();
    let (f_negrita, f_normal) = (fuente(doc, b"Helvetica-Bold"), fuente(doc, b"Helvetica"));
    for an in lista {
        let page_id = *paginas.get(&an.pagina).ok_or_else(|| format!("La página {} no existe", an.pagina))?;
        let [x0, y0, x1, y1] = caja(doc, page_id);
        let (w, h) = (x1 - x0, y1 - y0);
        let rot = rotacion(doc, page_id);
        let (dw, dh) = if rot == 90 || rot == 270 { (h, w) } else { (w, h) };
        let mapa = |u: f64, v: f64| -> (f64, f64) {
            let (a, b) = match rot { 90 => (v, u), 180 => (1.0 - u, v), 270 => (1.0 - v, 1.0 - u), _ => (u, 1.0 - v) };
            (x0 + a * w, y0 + b * h)
        };
        let (pa, pb) = (mapa(an.x, an.y), mapa(an.x + an.w, an.y + an.h));
        let rect = [pa.0.min(pb.0), pa.1.min(pb.1), pa.0.max(pb.0), pa.1.max(pb.1)];
        // Tamaño del sello en puntos, orientado como se ve
        let (ancho, alto) = ((an.w * dw).max(4.0), (an.h * dh).max(4.0));
        let texto = an.texto.clone().unwrap_or_default();

        let mut gs = Dictionary::new();
        gs.set("Type", Object::Name(b"ExtGState".to_vec()));
        gs.set("ca", Object::Real(0.10));
        let mut ext = Dictionary::new(); ext.set("GSFondo", Object::Dictionary(gs));
        let mut fuentes = Dictionary::new();
        fuentes.set("FSelloN", Object::Reference(f_negrita));
        fuentes.set("FSello", Object::Reference(f_normal));
        let mut rec = Dictionary::new();
        rec.set("Font", Object::Dictionary(fuentes));
        rec.set("ExtGState", Object::Dictionary(ext));

        let mut ap = Dictionary::new();
        ap.set("Type", Object::Name(b"XObject".to_vec()));
        ap.set("Subtype", Object::Name(b"Form".to_vec()));
        ap.set("BBox", Object::Array(vec![Object::Integer(0), Object::Integer(0), Object::Real(ancho as f32), Object::Real(alto as f32)]));
        // Girado como la página para que se lea derecho tal como se ve
        let ang = (rot as f64).to_radians();
        let (cs, sn) = (ang.cos().round(), ang.sin().round());
        ap.set("Matrix", Object::Array([cs, sn, -sn, cs, 0.0, 0.0].iter().map(|v| Object::Real(*v as f32)).collect()));
        ap.set("Resources", Object::Dictionary(rec));
        let contenido = apariencia(ancho, alto, &texto, an.linea.as_deref(), an.color);
        let ap_id = doc.add_object(Stream::new(ap, contenido.into_bytes()));

        let mut apd = Dictionary::new(); apd.set("N", Object::Reference(ap_id));
        let mut a = Dictionary::new();
        a.set("Type", Object::Name(b"Annot".to_vec()));
        a.set("Subtype", Object::Name(b"Stamp".to_vec()));
        a.set("Rect", Object::Array(rect.iter().map(|v| Object::Real(*v as f32)).collect()));
        a.set("Name", Object::Name(nombre_estandar(&texto).as_bytes().to_vec()));
        let detalle = match an.linea.as_deref().map(str::trim) { Some(l) if !l.is_empty() => format!("{texto} · {l}"), _ => texto.clone() };
        a.set("Contents", texto_pdf(&detalle));
        if !autor.is_empty() { a.set("T", texto_pdf(autor)); }
        a.set("M", Object::String(fecha_pdf.as_bytes().to_vec(), StringFormat::Literal));
        a.set("CreationDate", Object::String(fecha_pdf.as_bytes().to_vec(), StringFormat::Literal));
        a.set("F", Object::Integer(4)); // imprimir
        a.set("C", Object::Array(an.color.iter().map(|v| Object::Real(*v as f32)).collect()));
        a.set("P", Object::Reference(page_id));
        a.set("AP", Object::Dictionary(apd));
        let a_id = doc.add_object(Object::Dictionary(a));

        // Añadir a /Annots de la página (puede ser un array directo o una referencia)
        let actual = doc.get_object(page_id).ok().and_then(|o| o.as_dict().ok()).and_then(|d| d.get(b"Annots").ok().cloned());
        match actual {
            Some(Object::Reference(id)) => {
                if let Ok(Object::Array(arr)) = doc.get_object_mut(id) { arr.push(Object::Reference(a_id)); }
                else { poner_annots(doc, page_id, vec![Object::Reference(a_id)])?; }
            }
            Some(Object::Array(mut arr)) => { arr.push(Object::Reference(a_id)); poner_annots(doc, page_id, arr)?; }
            _ => poner_annots(doc, page_id, vec![Object::Reference(a_id)])?,
        }
    }
    Ok(())
}

fn poner_annots(doc: &mut Document, page_id: ObjectId, arr: Vec<Object>) -> Result<(), String> {
    let p = doc.get_object_mut(page_id).map_err(|e| e.to_string())?.as_dict_mut().map_err(|e| e.to_string())?;
    p.set("Annots", Object::Array(arr));
    Ok(())
}

/// Fecha actual (UTC) en formato PDF: D:AAAAMMDDhhmmssZ.
pub fn fecha_pdf_ahora() -> String {
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (a, mes, d, h, mi, s) = civil(seg);
    format!("D:{a:04}{mes:02}{d:02}{h:02}{mi:02}{s:02}Z")
}

/// Segundos Unix (UTC) → fecha y hora civil.
fn civil(seg: i64) -> (i32, u32, u32, u32, u32, u32) {
    let dias = seg.div_euclid(86400);
    let resto = seg.rem_euclid(86400);
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let a = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
    (a, m, d, (resto / 3600) as u32, (resto % 3600 / 60) as u32, (resto % 60) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchos_razonables() {
        assert!((ancho_em("APROBADO", true) - 5.833).abs() < 0.01);
        assert_eq!(ancho_em("RECIBIDO", true), ancho_em("RECIBÍDO", true));
    }

    #[test]
    fn fecha_civil() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil(1_700_000_000), (2023, 11, 14, 22, 13, 20));
        assert_eq!(civil(951_782_400), (2000, 2, 29, 0, 0, 0));
    }

    /// Sella /tmp/muestras/{normal,rotado}.pdf y comprueba que hayro lo dibuja.
    #[test]
    fn sella_muestras() {
        for nombre in ["normal", "rotado"] {
            let ruta = format!("/tmp/muestras/{nombre}.pdf");
            if !std::path::Path::new(&ruta).exists() { eprintln!("sin {ruta}: se omite"); continue; }
            let a = Anotacion {
                pagina: 1, tipo: "sello".into(), x: 0.55, y: 0.05, w: 0.38, h: 0.09,
                texto: Some("APROBADO".into()), linea: Some("Mariano · 13/12/2026 00:15".into()), tam: None, color: [0.1, 0.5, 0.2],
            };
            let b = Anotacion { y: 0.2, h: 0.06, texto: Some("Vº Bº".into()), linea: None, color: [0.1, 0.25, 0.75], ..a.clone() };
            let salida = format!("/tmp/muestras/{nombre}_sello.pdf");
            crate::anotaciones::aplicar(&ruta, &salida, &[a, b]).unwrap();
            let doc = Document::load(&salida).unwrap();
            let pid = doc.get_pages()[&1];
            let annots = doc.get_object(pid).unwrap().as_dict().unwrap().get(b"Annots").unwrap().as_array().unwrap().len();
            assert_eq!(annots, 2);
            let png = crate::render::pagina(&salida, 1, 72).unwrap();
            std::fs::write(format!("/tmp/muestras/{nombre}_sello.png"), png).unwrap();
        }
    }
}
