import { describe, it, expect } from "vitest";
import { anchoEm, lineaSello, medidasSello, cajaSello } from "../sellos";

describe("sellos", () => {
  it("mide como Helvetica-Bold (igual que sellos.rs)", () => {
    expect(anchoEm("APROBADO", true)).toBeCloseTo(5.833, 3);
    expect(anchoEm("REVISIÓN", true)).toBe(anchoEm("REVISION", true));
  });

  it("forma la línea de nombre y fecha", () => {
    const f = new Date(2026, 11, 13, 9, 5);
    expect(lineaSello("Mariano", f)).toBe("Mariano · 13/12/2026 09:05");
    expect(lineaSello("  ", f)).toBe("13/12/2026 09:05");
  });

  it("el título cabe entero en el ancho calculado", () => {
    const [ancho, alto] = [595, 842];
    for (const t of ["OK", "APROBADO", "SOLO INFORMACIÓN"]) {
      const { w, h } = medidasSello(t, "Mariano · 13/12/2026 09:05", ancho, alto);
      const c = cajaSello(h * alto, true);
      expect(anchoEm(t, true) * c.tamTitulo).toBeLessThanOrEqual(w * ancho - 2 * c.pad + 1e-6);
      expect(w).toBeLessThan(1);
    }
  });

  it("es más grande con la talla L", () => {
    expect(medidasSello("APROBADO", null, 595, 842, 1.4).w).toBeGreaterThan(medidasSello("APROBADO", null, 595, 842, 1).w);
  });
});

import { medidasImagen } from "../sellos";
describe("sellos escaneados", () => {
  it("mantiene la proporción de la imagen", () => {
    const { w, h } = medidasImagen({ w: 400, h: 200, tipo: "sello" }, 595, 842);
    expect((h * 842) / (w * 595)).toBeCloseTo(0.5, 5);
  });
  it("la firma sale algo mayor que el sello", () => {
    expect(medidasImagen({ w: 300, h: 100, tipo: "firma" }, 595, 842).w).toBeGreaterThan(medidasImagen({ w: 300, h: 100, tipo: "sello" }, 595, 842).w);
  });
});
