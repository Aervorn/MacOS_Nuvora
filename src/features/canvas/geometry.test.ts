import { describe, expect, it } from "vitest";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  anchoredCurve,
  box,
  connectionCurve,
  endAngle,
  fitting,
  gridScreenStep,
  intersects,
  linkShape,
  nearestSide,
  pointAt,
  startAngle,
  subCurve,
  toScreen,
  toWorld,
  visibleWorld,
  zoomed,
} from "./geometry";

// Mêmes cas que `crates/nuvora-core/tests/core_tests.rs` (géométrie), pour garder les deux copies d'accord.

describe("géométrie du canvas", () => {
  it("les liens partent des côtés qui se font face", () => {
    const a = { x: 0, y: 0, width: 100, height: 50 };
    const c = connectionCurve(a, { x: 300, y: 0, width: 100, height: 50 });
    expect(c.start).toEqual({ x: 100, y: 25 });
    expect(c.end).toEqual({ x: 300, y: 25 });
    expect(Math.abs(endAngle(c))).toBeLessThan(0.001);

    const v = connectionCurve(a, { x: 0, y: 400, width: 100, height: 50 });
    expect(v.start).toEqual({ x: 50, y: 50 });
    expect(v.end).toEqual({ x: 50, y: 400 });
    expect(Math.abs(endAngle(v) - Math.PI / 2)).toBeLessThan(0.001);
    expect(Math.abs(startAngle(v) + Math.PI / 2)).toBeLessThan(0.001);
    expect(pointAt(v, 0)).toEqual(v.start);
    expect(pointAt(v, 1)).toEqual(v.end);
  });

  it("la tension minimale suit le zoom, pour la même courbe à l'écran qu'en Swift", () => {
    // Deux cartes très proches : la tension minimale (30 points d'écran) l'emporte
    const a = { x: 0, y: 0, width: 100, height: 50 };
    const b = { x: 110, y: 0, width: 100, height: 50 };
    const zoom = 2;
    const world = connectionCurve(a, b, 30 / zoom);
    const screen = connectionCurve(
      { x: 0, y: 0, width: 200, height: 100 },
      { x: 220, y: 0, width: 200, height: 100 },
      30,
    );
    expect(world.control1.x * zoom).toBeCloseTo(screen.control1.x);
    expect(world.control2.x * zoom).toBeCloseTo(screen.control2.x);
  });

  it("un morceau de courbe suit exactement la courbe", () => {
    const c = connectionCurve({ x: 0, y: 0, width: 100, height: 50 }, { x: 140, y: 300, width: 100, height: 50 });
    const part = subCurve(c, 0.2, 0.7);
    for (const t of [0, 0.25, 0.5, 1]) {
      const expected = pointAt(c, 0.2 + t * 0.5);
      const got = pointAt(part, t);
      expect(got.x).toBeCloseTo(expected.x, 6);
      expect(got.y).toBeCloseTo(expected.y, 6);
    }
    expect(subCurve(c, 0, 1)).toEqual(c);
  });

  it("le trait s'arrête au milieu de la base de la flèche, même sur une courbe qui tourne", () => {
    // Courbe qui part vers le bas et tourne fort avant d'arriver (cas des flèches vertes)
    const c = connectionCurve({ x: 0, y: 0, width: 300, height: 200 }, { x: -150, y: 260, width: 200, height: 120 });
    const size = 14;
    const shape = linkShape(c, size, false, true);
    const nums = (d: string) => d.match(/-?\d+(\.\d+)?(e-?\d+)?/g)!.map(Number);
    const line = nums(shape.line);
    const lineEnd = { x: line[line.length - 2], y: line[line.length - 1] };
    const [tipX, tipY, lx, ly, rx, ry] = nums(shape.endArrow!);
    // Pointe sur le bout de la courbe, base de la flèche centrée sur la fin du trait
    expect(tipX).toBeCloseTo(c.end.x);
    expect(tipY).toBeCloseTo(c.end.y);
    expect((lx + rx) / 2).toBeCloseTo(lineEnd.x, 4);
    expect((ly + ry) / 2).toBeCloseTo(lineEnd.y, 4);
    expect(Math.hypot(lineEnd.x - c.end.x, lineEnd.y - c.end.y)).toBeCloseTo(size, 3);
    // Sans flèche, le trait va jusqu'au bout
    expect(linkShape(c, size, false, false).endArrow).toBeNull();
  });

  it("courbe ancrée : identique à l'automatique avec les côtés qui se font face", () => {
    const a = { x: 0, y: 0, width: 100, height: 50 };
    const b = { x: 300, y: 120, width: 100, height: 50 };
    expect(anchoredCurve(a, b, null, null)).toEqual(connectionCurve(a, b));
    expect(anchoredCurve(a, b, "right", "left")).toEqual(connectionCurve(a, b));
  });

  it("courbe ancrée : part et arrive par les côtés choisis (mêmes cas que core_tests.rs)", () => {
    const a = { x: 0, y: 0, width: 100, height: 50 };
    const b = { x: 300, y: 0, width: 100, height: 50 };
    const c = anchoredCurve(a, b, "bottom", "top");
    expect(c.start).toEqual({ x: 50, y: 50 });
    expect(c.end).toEqual({ x: 350, y: 0 });
    expect(c.control1.x).toBe(c.start.x);
    expect(c.control1.y).toBeGreaterThan(c.start.y);
    expect(c.control2.y).toBeLessThan(c.end.y);
    expect(Math.abs(endAngle(c) - Math.PI / 2)).toBeLessThan(0.001);
    expect(anchoredCurve(a, b, "top", null).end).toEqual({ x: 300, y: 25 });
  });

  it("point d'accroche le plus proche, dans un rayon", () => {
    const b = { x: 0, y: 0, width: 200, height: 100 };
    expect(nearestSide(b, { x: 105, y: -4 }, 16)).toBe("top");
    expect(nearestSide(b, { x: 196, y: 52 }, 16)).toBe("right");
    expect(nearestSide(b, { x: 100, y: 50 }, 16)).toBeNull();
  });

  it("aller-retour écran ↔ canvas", () => {
    const v = { offsetX: 40, offsetY: -20, zoom: 2 };
    const p = { x: 13, y: 7 };
    expect(toWorld(v, toScreen(v, p))).toEqual(p);
  });

  it("le zoom garde le point sous le curseur, dans les limites", () => {
    const v = { offsetX: 10, offsetY: 10, zoom: 1 };
    const anchor = { x: 200, y: 150 };
    const world = toWorld(v, anchor);
    const back = toScreen(zoomed(v, 2.5, anchor), world);
    expect(back.x).toBeCloseTo(anchor.x, 4);
    expect(back.y).toBeCloseTo(anchor.y, 4);
    expect(zoomed(v, 100, anchor).zoom).toBe(MAX_ZOOM);
    expect(zoomed(v, 0, anchor).zoom).toBe(MIN_ZOOM);
  });

  it("tout afficher centre le contenu sans dépasser 100 %", () => {
    const rect = { x: 1000, y: 1000, width: 400, height: 200 };
    const v = fitting(rect, { width: 1000, height: 800 });
    const center = toScreen(v, { x: 1200, y: 1100 });
    expect(center.x).toBeCloseTo(500);
    expect(center.y).toBeCloseTo(400);
    expect(v.zoom).toBe(1);
    // Contenu immense : zoom réduit, jamais sous le minimum
    expect(fitting({ x: 0, y: 0, width: 1e6, height: 10 }, { width: 1000, height: 800 }).zoom).toBe(MIN_ZOOM);
    // Vue trop petite ou canvas vide : 100 % à l'origine
    expect(fitting(rect, { width: 100, height: 100 })).toEqual({ offsetX: 0, offsetY: 0, zoom: 1 });
  });

  it("zone visible et culling", () => {
    const v = { offsetX: -100, offsetY: -50, zoom: 2 };
    expect(visibleWorld(v, { width: 800, height: 600 })).toEqual({ x: 50, y: 25, width: 400, height: 300 });
    expect(intersects({ x: 0, y: 0, width: 10, height: 10 }, { x: 10, y: 0, width: 10, height: 10 })).toBe(false);
    expect(intersects({ x: 0, y: 0, width: 10, height: 10 }, { x: 9, y: 9, width: 10, height: 10 })).toBe(true);
  });

  it("pas de la grille doublé quand il devient trop serré", () => {
    expect(gridScreenStep(1)).toBe(20);
    expect(gridScreenStep(0.5)).toBe(20);
    expect(gridScreenStep(0.3)).toBe(24);
    expect(gridScreenStep(0.1)).toBe(16);
  });

  it("lit les rectangles au format du fichier", () => {
    expect(box([[1, 2], [3, 4]])).toEqual({ x: 1, y: 2, width: 3, height: 4 });
  });
});
