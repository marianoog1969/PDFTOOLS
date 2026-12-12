// Sellos (APROBADO, RECIBIDO, Vº Bº…): catálogo, línea de nombre y fecha, y tamaño.
// El tamaño se calcula con las mismas medidas de Helvetica que usa el backend (sellos.rs)
// para dibujar la apariencia, así la vista previa y el PDF guardado coinciden.

export type Color = [number, number, number];

export const VERDE: Color = [0.1, 0.5, 0.2];
export const ROJO: Color = [0.78, 0.1, 0.12];
export const AZUL: Color = [0.1, 0.25, 0.75];
export const NARANJA: Color = [0.85, 0.42, 0.05];
export const GRIS: Color = [0.33, 0.36, 0.4];
export const COLORES_SELLO: Color[] = [AZUL, VERDE, ROJO, NARANJA, GRIS];

export interface ModeloSello { texto: string; color: Color }

export const SELLOS: ModeloSello[] = [
  { texto: "APROBADO", color: VERDE },
  { texto: "NO APROBADO", color: ROJO },
  { texto: "RECIBIDO", color: AZUL },
  { texto: "REVISADO", color: AZUL },
  { texto: "Vº Bº", color: AZUL },
  { texto: "CONFORME", color: VERDE },
  { texto: "COMPLETADO", color: VERDE },
  { texto: "FINAL", color: VERDE },
  { texto: "BORRADOR", color: GRIS },
  { texto: "COPIA", color: GRIS },
  { texto: "PARA REVISIÓN", color: NARANJA },
  { texto: "SOLO INFORMACIÓN", color: AZUL },
  { texto: "URGENTE", color: ROJO },
  { texto: "CONFIDENCIAL", color: ROJO },
  { texto: "ANULADO", color: ROJO },
  { texto: "FIRME AQUÍ", color: NARANJA },
];

/** Escalas del tamaño del sello (S, M, L). */
export const TAMS_SELLO: [string, number][] = [["S", 0.75], ["M", 1], ["L", 1.4]];

// Anchos de Helvetica-Bold y Helvetica (1/1000 em) para los caracteres 32..126 (iguales que en sellos.rs).
const NEGRITA = [
  278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556,
  556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778,
  722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333,
  278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
  611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];
const NORMAL = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556,
  556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778,
  722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278,
  278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
  556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/** Ancho del texto en ems (Helvetica). Las letras acentuadas miden como su letra base. */
export function anchoEm(t: string, negrita: boolean): number {
  const tabla = negrita ? NEGRITA : NORMAL;
  let s = 0;
  for (const ch of t.normalize("NFD").replace(/[̀-ͯ]/g, "")) {
    const n = ch.charCodeAt(0);
    s += n >= 32 && n <= 126 ? tabla[n - 32] : ch === "º" || ch === "ª" ? 365 : 600;
  }
  return s / 1000;
}

const dos = (n: number) => String(n).padStart(2, "0");

/** Línea de detalle del sello: "Nombre · 13/12/2026 10:30" (o solo la fecha si no hay nombre). */
export function lineaSello(nombre: string, fecha = new Date()): string {
  const f = `${dos(fecha.getDate())}/${dos(fecha.getMonth() + 1)}/${fecha.getFullYear()} ${dos(fecha.getHours())}:${dos(fecha.getMinutes())}`;
  const n = nombre.trim();
  return n ? `${n} · ${f}` : f;
}

/** Medidas internas del sello en puntos (las mismas reglas que la apariencia de sellos.rs). */
export function cajaSello(alto: number, conLinea: boolean) {
  const grosor = Math.min(4, Math.max(1.2, alto * 0.06));
  const pad = grosor + alto * 0.08;
  const banda = conLinea ? alto * 0.64 - grosor : alto - 2 * grosor;
  return { grosor, pad, banda, tamTitulo: banda * 0.62, tamLinea: alto * 0.17 };
}

/**
 * Tamaño del sello como fracción de la página visible.
 * `anchoPag` y `altoPag` en puntos (o cualquier unidad, solo importa la proporción).
 */
export function medidasSello(texto: string, linea: string | null, anchoPag: number, altoPag: number, escala = 1): { w: number; h: number } {
  const ref = Math.min(anchoPag, altoPag);   // en apaisado no crece de más
  const alto = (linea ? 0.058 : 0.046) * ref * escala;
  const c = cajaSello(alto, !!linea);
  const respiro = alto * 0.35;
  let ancho = anchoEm(texto, true) * c.tamTitulo + 2 * c.pad + respiro;
  if (linea) ancho = Math.max(ancho, anchoEm(linea, false) * c.tamLinea + 2 * c.pad + respiro);
  ancho = Math.max(ancho, alto * 1.6);
  return { w: Math.min(0.95, ancho / anchoPag), h: Math.min(0.5, alto / altoPag) };
}

/** Sello o firma escaneado de la biblioteca (propio o de Sellador PDF). */
export interface ItemSello {
  id: string;            // "p:…" propio, "s:…" de Sellador PDF
  nombre: string;
  tipo: "sello" | "firma" | string;
  w: number; h: number;  // píxeles de la imagen
  origen: "pdftool" | "sellador" | string;
  miniatura: string;     // data URL
}

/** Tamaño inicial de un sello escaneado como fracción de la página (mantiene la proporción de la imagen). */
export function medidasImagen(item: Pick<ItemSello, "w" | "h" | "tipo">, anchoPag: number, altoPag: number, escala = 1): { w: number; h: number } {
  const ref = Math.min(anchoPag, altoPag);
  const lado = (item.tipo === "firma" ? 0.24 : 0.2) * ref * escala;   // lado mayor del sello en la página
  const prop = item.h / Math.max(1, item.w);
  let anchoPt = prop > 1 ? lado / prop : lado;
  let altoPt = anchoPt * prop;
  const k = Math.min(1, (0.95 * anchoPag) / anchoPt, (0.5 * altoPag) / altoPt);
  anchoPt *= k; altoPt *= k;
  return { w: anchoPt / anchoPag, h: altoPt / altoPag };
}
