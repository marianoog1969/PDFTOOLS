import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";

/** Pantalla de inicio dentro de la propia ventana (mismo aspecto que la estática de index.html). */
export default function Splash({ leaving }: { leaving: boolean }) {
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);
  return (
    <div className={`splash ${leaving ? "leaving" : ""}`}>
      <img src="/logo.png" alt="" />
      <h1>PDF Tool</h1>
      <p>Servicio de Informática CIS Guillermo Miranda de Murcia</p>
      <p className="ver">{version ? `Versión ${version}` : " "}</p>
      <div className="bar"><div /></div>
    </div>
  );
}
