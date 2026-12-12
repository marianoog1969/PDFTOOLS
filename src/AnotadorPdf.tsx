import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { I } from "./Icono";
import { SELLOS, COLORES_SELLO, TAMS_SELLO, lineaSello, medidasSello, cajaSello, type Color } from "./sellos";

export interface Anot {
  id: number;
  pagina: number;
  tipo: "texto" | "resaltado" | "tachar" | "sello";
  x: number; y: number; w: number; h: number;   // fracciones de la página visible (desde arriba-izquierda)
  texto?: string;
  linea?: string;                                 // sello: línea de nombre y fecha (opcional)
  tam?: number;                                   // texto: alto de fuente como fracción del ancho
  color: [number, number, number];
}

interface Props {
  ruta: string;
  total: number;
  minis?: string[];
  anotaciones: Anot[];
  setAnotaciones: (f: (prev: Anot[]) => Anot[]) => void;
  deshabilitado?: boolean;
}

const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2];
const COL_TEXTO: [number, number, number][] = [[0, 0, 0], [0.85, 0.1, 0.1], [0.1, 0.25, 0.85], [0.1, 0.55, 0.2]];
const COL_RESALTADO: [number, number, number][] = [[1, 0.92, 0.2], [0.4, 1, 0.4], [1, 0.55, 0.8], [1, 0.65, 0.2], [0.55, 0.85, 1]];
const TAMS: [string, number][] = [["S", 0.015], ["M", 0.022], ["L", 0.032]];
type Herr = "texto" | "resaltado" | "seleccion" | "tachar" | "sello";
const PERSONALIZADO = -1;
const CLAVE_NOMBRE = "pdftool.sello.nombre";
const CLAVE_CON_LINEA = "pdftool.sello.conLinea";

const css = (c: [number, number, number]) => `rgb(${Math.round(c[0] * 255)},${Math.round(c[1] * 255)},${Math.round(c[2] * 255)})`;
let contador = 1;

export default function AnotadorPdf({ ruta, total, minis: minisExt, anotaciones, setAnotaciones, deshabilitado }: Props) {
  const [minisProp, setMinis] = useState<string[]>([]);
  const minis = minisExt ?? minisProp;
  const [actual, setActual] = useState(1);
  const [zi, setZi] = useState(2);
  const [img, setImg] = useState<string | null>(null);
  const [cargando, setCargando] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [herr, setHerr] = useState<Herr>("resaltado");
  const [colTexto, setColTexto] = useState(0);
  const [colRes, setColRes] = useState(0);
  const [tam, setTam] = useState(1);
  const [seleccionada, setSeleccionada] = useState<number | null>(null);
  const [arrastre, setArrastre] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  // Sellos
  const [selloIdx, setSelloIdx] = useState(0);
  const [selloTexto, setSelloTexto] = useState("");
  const [selloColor, setSelloColor] = useState(0);
  const [selloTam, setSelloTam] = useState(1);
  const [conLinea, setConLinea] = useState(() => localStorage.getItem(CLAVE_CON_LINEA) !== "0");
  const [nombre, setNombre] = useState(() => localStorage.getItem(CLAVE_NOMBRE) ?? "");
  const [dims, setDims] = useState<{ w: number; h: number } | null>(null);
  const [moviendo, setMoviendo] = useState<{ id: number; dx: number; dy: number } | null>(null);
  const [editando, setEditando] = useState<{ id: number | null; x: number; y: number; texto: string; tam: number; color: [number, number, number] } | null>(null);
  const hojaRef = useRef<HTMLDivElement | null>(null);
  const capaRef = useRef<HTMLDivElement | null>(null);

  // Solo importa si las miniaturas vienen de fuera o no, no su contenido: así no se recargan en cada render.
  const hayMinisExt = !!minisExt;
  useEffect(() => {
    if (hayMinisExt) { setActual(1); setImg(null); setError(null); setSeleccionada(null); setEditando(null); return; }
    let vivo = true;
    setMinis([]); setActual(1); setImg(null); setError(null); setSeleccionada(null); setEditando(null);
    invoke<string[]>("miniaturas_visor", { entrada: ruta, dpi: 36 })
      .then((m) => { if (vivo) setMinis(m); })
      .catch((e) => { if (vivo) setError(String(e)); });
    return () => { vivo = false; };
  }, [ruta, hayMinisExt]);

  useEffect(() => {
    let vivo = true;
    setCargando(true);
    const t = setTimeout(() => {
      invoke<string>("renderizar_pagina", { entrada: ruta, pagina: actual, dpi: Math.round(80 * ZOOMS[zi]) })
        .then((d) => { if (vivo) { setImg(d); setError(null); } })
        .catch((e) => { if (vivo) setError(String(e)); })
        .finally(() => { if (vivo) setCargando(false); });
    }, 140);
    return () => { vivo = false; clearTimeout(t); };
  }, [ruta, actual, zi]);

  const ir = (n: number) => { setActual(Math.min(total, Math.max(1, n))); setSeleccionada(null); setEditando(null); };
  const delPagina = anotaciones.filter((a) => a.pagina === actual);

  function frac(e: React.MouseEvent) {
    const r = capaRef.current!.getBoundingClientRect();
    return { x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) };
  }

  function alPulsar(e: React.MouseEvent) {
    if (deshabilitado || editando) return;
    if (e.target !== capaRef.current) return;       // clic sobre una anotación lo gestiona la propia anotación
    const p = frac(e);
    if (herr === "resaltado" || herr === "tachar") setArrastre({ x0: p.x, y0: p.y, x1: p.x, y1: p.y });
    else if (herr === "texto") { e.preventDefault(); setEditando({ id: null, x: p.x, y: p.y, texto: "", tam: TAMS[tam][1], color: COL_TEXTO[colTexto] }); }
    else if (herr === "sello") { e.preventDefault(); ponerSello(p.x, p.y); }
    else setSeleccionada(null);
  }
  function alMover(e: React.MouseEvent) {
    if (moviendo) {
      const p = frac(e);
      setAnotaciones((prev) => prev.map((a) => a.id === moviendo.id
        ? { ...a, x: Math.min(1 - a.w, Math.max(0, p.x - moviendo.dx)), y: Math.min(1 - a.h, Math.max(0, p.y - moviendo.dy)) } : a));
      return;
    }
    if (arrastre) { const p = frac(e); setArrastre({ ...arrastre, x1: p.x, y1: p.y }); }
  }
  function alSoltar() {
    if (moviendo) { setMoviendo(null); return; }
    if (!arrastre) return;
    const x = Math.min(arrastre.x0, arrastre.x1), y = Math.min(arrastre.y0, arrastre.y1);
    const w = Math.abs(arrastre.x1 - arrastre.x0), h = Math.abs(arrastre.y1 - arrastre.y0);
    setArrastre(null);
    if (w < 0.008 || h < 0.004) return;
    setAnotaciones((p) => [...p, { id: contador++, pagina: actual, tipo: herr === "tachar" ? "tachar" : "resaltado", x, y, w, h, color: herr === "tachar" ? [0, 0, 0] : COL_RESALTADO[colRes] }]);
  }

  const textoSello = selloIdx === PERSONALIZADO ? selloTexto.trim().toUpperCase() : SELLOS[selloIdx].texto;
  const colorSello: Color = selloIdx === PERSONALIZADO ? COLORES_SELLO[selloColor] : SELLOS[selloIdx].color;

  function ponerSello(cx: number, cy: number) {
    if (!textoSello || !dims) return;
    const linea = conLinea ? lineaSello(nombre) : null;
    const { w, h } = medidasSello(textoSello, linea, dims.w, dims.h, TAMS_SELLO[selloTam][1]);
    const x = Math.min(1 - w, Math.max(0, cx - w / 2)), y = Math.min(1 - h, Math.max(0, cy - h / 2));
    const id = contador++;
    setAnotaciones((p) => [...p, { id, pagina: actual, tipo: "sello", x, y, w, h, texto: textoSello, linea: linea ?? undefined, color: colorSello }]);
    setSeleccionada(id);
  }

  function pulsarSello(e: React.MouseEvent, a: Anot) {
    if (herr !== "seleccion" && herr !== "sello") return;
    e.stopPropagation(); e.preventDefault();
    const p = frac(e);
    setSeleccionada(a.id);
    setMoviendo({ id: a.id, dx: p.x - a.x, dy: p.y - a.y });
  }

  function confirmarTexto() {
    if (!editando) return;
    const t = editando.texto.trim();
    if (t) {
      if (editando.id !== null) setAnotaciones((p) => p.map((a) => a.id === editando.id ? { ...a, texto: editando.texto } : a));
      else setAnotaciones((p) => [...p, { id: contador++, pagina: actual, tipo: "texto", x: editando.x, y: editando.y, w: 0, h: 0, texto: editando.texto, tam: editando.tam, color: editando.color }]);
    } else if (editando.id !== null) {
      setAnotaciones((p) => p.filter((a) => a.id !== editando.id));
    }
    setEditando(null);
  }

  function borrarSeleccionada() {
    if (seleccionada === null) return;
    setAnotaciones((p) => p.filter((a) => a.id !== seleccionada));
    setSeleccionada(null);
  }

  function teclas(e: React.KeyboardEvent) {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
    if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); borrarSeleccionada(); }
    else if (e.key === "ArrowRight" || e.key === "PageDown") { e.preventDefault(); ir(actual + 1); }
    else if (e.key === "ArrowLeft" || e.key === "PageUp") { e.preventDefault(); ir(actual - 1); }
  }

  const cursor = moviendo ? "move" : herr === "resaltado" || herr === "tachar" || herr === "sello" ? "crosshair" : herr === "texto" ? "text" : "default";
  const colores = herr === "texto" ? COL_TEXTO : COL_RESALTADO;
  const colIdx = herr === "texto" ? colTexto : colRes;

  return (
    <div className="visor anotador" tabIndex={0} onKeyDown={teclas}>
      <div className="visor-minis">
        {minis.map((m, i) => {
          const n = i + 1;
          const cuenta = anotaciones.filter((a) => a.pagina === n).length;
          return (
            <button key={n} className={`visor-mini${n === actual ? " actual" : ""}`} onClick={() => ir(n)}>
              <img src={m} alt={`Página ${n}`} draggable={false} />
              <span className="visor-num">{n}</span>
              {cuenta > 0 && <span className="visor-marca">{cuenta}</span>}
            </button>
          );
        })}
      </div>

      <div className="visor-principal">
        <div className="visor-barra">
          <div className="grupo-herr">
            <button className={herr === "resaltado" ? "on" : ""} onClick={() => { setHerr("resaltado"); setSeleccionada(null); }} title="Resaltar: arrastra sobre el texto"><I n="highlight" /> Resaltar</button>
            <button className={herr === "tachar" ? "on" : ""} onClick={() => { setHerr("tachar"); setSeleccionada(null); }} title="Tachar de verdad: arrastra sobre lo que quieres eliminar. La página se convierte en imagen y el texto tapado desaparece"><I n="shield" /> Tachar</button>
            <button className={herr === "texto" ? "on" : ""} onClick={() => { setHerr("texto"); setSeleccionada(null); }} title="Texto: clic donde escribir">T Texto</button>
            <button className={herr === "sello" ? "on" : ""} onClick={() => { setHerr("sello"); setSeleccionada(null); }} title="Sello: elige uno y haz clic donde ponerlo. Arrástralo para moverlo"><I n="stamp" /> Sello</button>
            <button className={herr === "seleccion" ? "on" : ""} onClick={() => setHerr("seleccion")} title="Seleccionar / editar / borrar"><I n="pointer" /> Seleccionar</button>
          </div>
          {herr === "sello" && (
            <div className="sello-opciones">
              <select value={selloIdx} onChange={(e) => setSelloIdx(parseInt(e.target.value, 10))} title="Sello">
                {SELLOS.map((m, i) => <option key={m.texto} value={i}>{m.texto}</option>)}
                <option value={PERSONALIZADO}>Personalizado…</option>
              </select>
              {selloIdx === PERSONALIZADO && (
                <>
                  <input className="sello-texto" value={selloTexto} maxLength={40} placeholder="Texto del sello"
                    onChange={(e) => setSelloTexto(e.target.value)} />
                  <div className="colores">
                    {COLORES_SELLO.map((c, i) => (
                      <button key={i} className={`color${i === selloColor ? " on" : ""}`} style={{ background: css(c) }} onClick={() => setSelloColor(i)} title="Color" />
                    ))}
                  </div>
                </>
              )}
              <label className="sello-check" title="Añade debajo una línea con tu nombre y la fecha y hora">
                <input type="checkbox" checked={conLinea} onChange={(e) => { setConLinea(e.target.checked); localStorage.setItem(CLAVE_CON_LINEA, e.target.checked ? "1" : "0"); }} />
                Nombre y fecha
              </label>
              {conLinea && (
                <input className="sello-nombre" value={nombre} maxLength={40} placeholder="Tu nombre (opcional)"
                  onChange={(e) => { setNombre(e.target.value); localStorage.setItem(CLAVE_NOMBRE, e.target.value); }} />
              )}
              <div className="grupo-herr">
                {TAMS_SELLO.map(([n], i) => <button key={n} className={i === selloTam ? "on" : ""} onClick={() => setSelloTam(i)} title="Tamaño del sello">{n}</button>)}
              </div>
              {seleccionada !== null && delPagina.some((a) => a.id === seleccionada && a.tipo === "sello") && (
                <button onClick={borrarSeleccionada} title="Quitar el sello seleccionado (Supr)"><I n="trash" /></button>
              )}
            </div>
          )}
          {herr !== "seleccion" && herr !== "tachar" && herr !== "sello" && (
            <div className="colores">
              {colores.map((c, i) => (
                <button key={i} className={`color${i === colIdx ? " on" : ""}`} style={{ background: css(c) }}
                  onClick={() => (herr === "texto" ? setColTexto(i) : setColRes(i))} title="Color" />
              ))}
            </div>
          )}
          {herr === "texto" && (
            <div className="grupo-herr">
              {TAMS.map(([n], i) => <button key={n} className={i === tam ? "on" : ""} onClick={() => setTam(i)} title="Tamaño de letra">{n}</button>)}
            </div>
          )}
          {herr === "seleccion" && (
            <button onClick={borrarSeleccionada} disabled={seleccionada === null} title="Borrar la anotación seleccionada (Supr)"><I n="trash" /> Borrar</button>
          )}
          <span className="visor-espacio" />
          <div className="nav-visor">
          <button onClick={() => ir(actual - 1)} disabled={actual <= 1} aria-label="Página anterior"><I n="left" /></button>
          <span className="visor-pag">
            <input type="number" min={1} max={total} value={actual}
              onChange={(e) => { const v = parseInt(e.target.value, 10); if (!isNaN(v)) ir(v); }} /> / {total}
          </span>
          <button onClick={() => ir(actual + 1)} disabled={actual >= total} aria-label="Página siguiente"><I n="right" /></button>
          <span className="visor-sep" />
          <button onClick={() => setZi((z) => Math.max(0, z - 1))} disabled={zi === 0}>−</button>
          <span className="visor-zoom">{Math.round(ZOOMS[zi] * 100)}%</span>
          <button onClick={() => setZi((z) => Math.min(ZOOMS.length - 1, z + 1))} disabled={zi === ZOOMS.length - 1}>+</button>
          </div>
        </div>

        <div className="visor-hoja" ref={hojaRef}>
          {error && <div className="visor-error">{error}</div>}
          {!img && !error && <div className="visor-vacio">Dibujando página…</div>}
          {img && (
            <div className={`anot-pagina${cargando ? " cargando" : ""}`}>
              <img src={img} alt={`Página ${actual}`} draggable={false}
                onLoad={(e) => { const t = e.currentTarget; if (t.naturalWidth && t.naturalHeight) setDims({ w: t.naturalWidth, h: t.naturalHeight }); }} />
              <div className="anot-capa" ref={capaRef} style={{ cursor }}
                onMouseDown={alPulsar} onMouseMove={alMover} onMouseUp={alSoltar} onMouseLeave={alSoltar}>
                {delPagina.map((a) => a.tipo === "sello" ? (
                  <VistaSello key={a.id} a={a} sel={seleccionada === a.id} anchoPag={dims?.w ?? 1} altoPag={dims?.h ?? 1}
                    activo={herr === "seleccion" || herr === "sello"} onMouseDown={(e) => pulsarSello(e, a)} />
                ) : a.tipo === "resaltado" || a.tipo === "tachar" ? (
                  <div key={a.id} className={`anot-res${a.tipo === "tachar" ? " tachar" : ""}${seleccionada === a.id ? " sel" : ""}`}
                    style={{ left: `${a.x * 100}%`, top: `${a.y * 100}%`, width: `${a.w * 100}%`, height: `${a.h * 100}%`, background: css(a.color), pointerEvents: herr === "seleccion" ? "auto" : "none" }}
                    onMouseDown={(e) => { if (herr === "seleccion") { e.stopPropagation(); setSeleccionada(a.id); } }} />
                ) : (editando?.id === a.id ? null : (
                  <div key={a.id} className={`anot-txt${seleccionada === a.id ? " sel" : ""}`}
                    style={{ left: `${a.x * 100}%`, top: `${a.y * 100}%`, fontSize: `${(a.tam ?? 0.02) * 100}cqw`, color: css(a.color), pointerEvents: herr === "seleccion" ? "auto" : "none" }}
                    onMouseDown={(e) => { if (herr === "seleccion") { e.stopPropagation(); setSeleccionada(a.id); } }}
                    onDoubleClick={() => { if (herr === "seleccion") setEditando({ id: a.id, x: a.x, y: a.y, texto: a.texto ?? "", tam: a.tam ?? 0.02, color: a.color }); }}>
                    {a.texto}
                  </div>
                )))}
                {arrastre && (
                  <div className="anot-res" style={{
                    left: `${Math.min(arrastre.x0, arrastre.x1) * 100}%`, top: `${Math.min(arrastre.y0, arrastre.y1) * 100}%`,
                    width: `${Math.abs(arrastre.x1 - arrastre.x0) * 100}%`, height: `${Math.abs(arrastre.y1 - arrastre.y0) * 100}%`,
                    background: herr === "tachar" ? "rgba(0,0,0,.75)" : css(COL_RESALTADO[colRes]), pointerEvents: "none" }} />
                )}
                {editando && (
                  <textarea autoFocus className="anot-edit"
                    style={{ left: `${editando.x * 100}%`, top: `${editando.y * 100}%`, fontSize: `${editando.tam * 100}cqw`, color: css(editando.color) }}
                    value={editando.texto} placeholder="Escribe…"
                    onChange={(e) => setEditando({ ...editando, texto: e.target.value })}
                    onBlur={confirmarTexto}
                    onKeyDown={(e) => {
                      e.stopPropagation();
                      if (e.key === "Escape") setEditando(null);
                      else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); confirmarTexto(); }
                    }}
                    rows={Math.max(1, editando.texto.split("\n").length)} />
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

/** Vista previa de un sello sobre la página (el PDF guardado lo dibuja igual desde sellos.rs). */
function VistaSello({ a, sel, anchoPag, altoPag, activo, onMouseDown }: {
  a: Anot; sel: boolean; anchoPag: number; altoPag: number; activo: boolean; onMouseDown: (e: React.MouseEvent) => void;
}) {
  // Medidas en puntos del propio sello → unidades cqw (porcentaje del ancho de la página)
  const alto = a.h * altoPag;
  const c = cajaSello(alto, !!a.linea);
  const cqw = (pt: number) => `${(pt / anchoPag) * 100}cqw`;
  const col = css(a.color);
  return (
    <div className={`anot-sello${sel ? " sel" : ""}`} onMouseDown={onMouseDown}
      style={{
        left: `${a.x * 100}%`, top: `${a.y * 100}%`, width: `${a.w * 100}%`, height: `${a.h * 100}%`,
        color: col, borderColor: col, borderWidth: cqw(c.grosor), borderRadius: cqw((alto - c.grosor) * 0.22),
        background: `rgba(${Math.round(a.color[0] * 255)},${Math.round(a.color[1] * 255)},${Math.round(a.color[2] * 255)},.1)`,
        pointerEvents: activo ? "auto" : "none", cursor: activo ? "move" : undefined,
      }}
      title={a.linea ? `${a.texto} · ${a.linea}` : a.texto}>
      <span className="sello-titulo" style={{ fontSize: cqw(c.tamTitulo) }}>{a.texto}</span>
      {a.linea && <span className="sello-linea" style={{ fontSize: cqw(c.tamLinea) }}>{a.linea}</span>}
    </div>
  );
}
