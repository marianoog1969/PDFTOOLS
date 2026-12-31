// Importar sellos y firmas escaneados a la biblioteca (como en Sellador PDF):
// vista previa con el fondo quitado y recortado, nombre, tipo y modo de fondo.
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { I } from "./Icono";
import type { ItemSello } from "./sellos";

type Modo = "auto" | "color" | "white" | "none";
type Fondo = "cuadricula" | "blanco" | "oscuro";
interface Fila { ruta: string; nombre: string; tipo: "sello" | "firma"; modo: Modo }

const base = (r: string) => r.split(/[\\/]/).pop() ?? r;

function FilaImport({ f, fondo, cambiar }: { f: Fila; fondo: Fondo; cambiar: (p: Partial<Fila>) => void }) {
  const [vista, setVista] = useState<string | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let vivo = true;
    setVista(null); setError("");
    invoke<string>("vista_previa_sello_imagen", { ruta: f.ruta, modo: f.modo })
      .then((d) => { if (vivo) setVista(d); })
      .catch((e) => { if (vivo) setError(String(e)); });
    return () => { vivo = false; };
  }, [f.ruta, f.modo]);
  return (
    <div className="imp-fila">
      <div className={`imp-vista fondo-${fondo}`}>
        {error ? <span className="imp-error">{error}</span> : vista ? <img src={vista} alt="" /> : <span className="imp-cargando">…</span>}
      </div>
      <div className="imp-campos">
        <label>Nombre<input value={f.nombre} maxLength={60} onChange={(e) => cambiar({ nombre: e.target.value })} /></label>
        <div className="imp-dos">
          <label>Tipo
            <select value={f.tipo} onChange={(e) => cambiar({ tipo: e.target.value as Fila["tipo"] })}>
              <option value="sello">Sello</option><option value="firma">Firma</option>
            </select>
          </label>
          <label>Fondo
            <select value={f.modo} onChange={(e) => cambiar({ modo: e.target.value as Modo })}>
              <option value="auto">Automático</option>
              <option value="color">Quitar (tinta de color / cuadrícula)</option>
              <option value="white">Quitar blanco (tinta oscura)</option>
              <option value="none">Conservar tal cual</option>
            </select>
          </label>
        </div>
        <span className="imp-archivo">{base(f.ruta)}</span>
      </div>
    </div>
  );
}

export default function ImportarSello({ rutas, alCerrar, alImportar }: { rutas: string[]; alCerrar: () => void; alImportar: (items: ItemSello[]) => void }) {
  const [filas, setFilas] = useState<Fila[]>(() => rutas.map((r) => {
    const nombre = base(r).replace(/\.[^.]+$/, "");
    return { ruta: r, nombre, tipo: /firma|sign|r[uú]brica/i.test(nombre) ? "firma" : "sello", modo: "auto" };
  }));
  const [fondo, setFondo] = useState<Fondo>("cuadricula");
  const [ocupado, setOcupado] = useState(false);
  const [errores, setErrores] = useState<string[]>([]);

  async function guardar() {
    setOcupado(true);
    const hechos: ItemSello[] = [];
    const errs: string[] = [];
    for (const f of filas) {
      try { hechos.push(await invoke<ItemSello>("importar_sello_imagen", { ruta: f.ruta, nombre: f.nombre, tipo: f.tipo, modo: f.modo })); }
      catch (e) { errs.push(`${base(f.ruta)}: ${e}`); }
    }
    setOcupado(false);
    if (hechos.length) alImportar(hechos);
    if (errs.length) setErrores(errs); else alCerrar();
  }

  return (
    <div className="modal-fondo" onClick={() => !ocupado && alCerrar()}>
      <div className="modal-caja imp-sellos" role="dialog" aria-modal="true" aria-label="Importar sellos escaneados" onClick={(e) => e.stopPropagation()}>
        <div className="modal-cab">
          <h3>Importar sellos y firmas</h3>
          <button className="modal-x" onClick={alCerrar} disabled={ocupado} aria-label="Cerrar"><I n="x" /></button>
        </div>
        <div className="imp-cuerpo">
          <p className="imp-ayuda">Así quedará cada imagen: con el fondo quitado y recortada. Si el fondo no sale bien, cambia el modo antes de guardar.</p>
          <div className="imp-ver">
            Ver sobre:
            <div className="grupo-herr">
              {(["cuadricula", "blanco", "oscuro"] as Fondo[]).map((v) => (
                <button key={v} className={fondo === v ? "on" : ""} onClick={() => setFondo(v)}>{{ cuadricula: "Cuadrícula", blanco: "Blanco", oscuro: "Oscuro" }[v]}</button>
              ))}
            </div>
          </div>
          <div className="imp-lista">
            {filas.map((f, i) => <FilaImport key={f.ruta} f={f} fondo={fondo} cambiar={(p) => setFilas((prev) => prev.map((x, j) => (j === i ? { ...x, ...p } : x)))} />)}
          </div>
          {errores.length > 0 && <pre className="imp-error">{errores.join("\n")}</pre>}
        </div>
        <div className="imp-pie">
          <button className="secundario" onClick={alCerrar} disabled={ocupado}>{errores.length ? "Cerrar" : "Cancelar"}</button>
          {!errores.length && (
            <button className="primario azul" onClick={guardar} disabled={ocupado || filas.length === 0}>
              {ocupado ? "Guardando…" : `Guardar ${filas.length} en la biblioteca`}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
