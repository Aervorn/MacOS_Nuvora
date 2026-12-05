import { describe, expect, it } from "vitest";
import { alignMove, alignResize } from "./guides";

const b = (x: number, y: number, width = 100, height = 60) => ({ x, y, width, height });

describe("repères d'alignement", () => {
  it("cale un bord sur celui d'un voisin et trace la ligne", () => {
    const { dx, dy, guides } = alignMove(b(203, 300), [b(200, 0)], 8);
    expect(dx).toBe(-3);
    expect(dy).toBe(0);
    expect(guides.lines).toContainEqual({ axis: "x", pos: 200, from: 0, to: 360 });
  });

  it("cale les centres, et rien au-delà du seuil", () => {
    // Centre (20) calé sur le haut du voisin (25)
    expect(alignMove(b(0, 0, 40, 40), [b(100, 25, 40, 40)], 8).dy).toBe(5);
    expect(alignMove(b(0, 4, 40, 40), [b(300, 0, 40, 80)], 8).dy).toBe(-4);
    expect(alignMove(b(0, 0), [b(500, 500)], 8)).toMatchObject({ dx: 0, dy: 0 });
  });

  it("centre entre deux voisins en face, avec les espacements", () => {
    const { dx, guides } = alignMove(b(270, 0), [b(0, 0, 200, 60), b(450, 0, 100, 60)], 8);
    // Place libre : 450 − 200 − 100 = 150, soit 75 de chaque côté
    expect(dx).toBe(275 - 270);
    expect(guides.gaps[0].segments.map((s) => s.end - s.start)).toEqual([75, 75]);
  });

  it("reprend l'espacement qui sépare deux voisins", () => {
    const { dx } = alignMove(b(286, 0), [b(0, 0), b(140, 0)], 8);
    expect(dx).toBe(280 - 286);
  });

  it("cale le bord tiré d'un redimensionnement, sans passer sous la taille minimale", () => {
    const r = alignResize(b(0, 0, 196, 60), { dx: 1, dy: 0 }, [b(0, 200, 200, 60)], 8, { width: 120, height: 60 });
    expect(r.frame.width).toBe(200);
    expect(r.guides.lines[0]).toMatchObject({ axis: "x", pos: 200 });
    const left = alignResize(b(105, 0, 100, 60), { dx: -1, dy: 0 }, [b(0, 200, 100, 60)], 8, { width: 120, height: 60 });
    expect(left.frame).toEqual(b(105, 0, 100, 60));
  });
});
