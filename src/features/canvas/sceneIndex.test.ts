import { describe, expect, it } from "vitest";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { CanvasScene } from "../../bindings/CanvasScene";
import type { ItemKind } from "../../bindings/ItemKind";
import {
  CONTAINER_HEADER_HEIGHT,
  hitItem,
  indexScene,
  innermostContainer,
  marqueeHits,
  movingSet,
  resizedFrame,
  topLevel,
} from "./sceneIndex";

// Mêmes règles que `ops.rs` (document_ops_tests.rs, edit_tests.rs), sur la scène affichée.

let next = 0;
function item(kind: ItemKind, x: number, y: number, w: number, h: number, parentID?: string): CanvasItem {
  next += 1;
  return { id: `ID-${next}`, kind, frame: [[x, y], [w, h]], parentID, zIndex: next, color: "plain", text: "", collapsed: false, createdAt: "" };
}

function scene(containers: CanvasItem[], items: CanvasItem[]): CanvasScene {
  return { containers, items, connections: [], collapsed: [], bounds: null, cardCount: items.length, containerCount: containers.length, notes: {} };
}

describe("index de la scène", () => {
  const outer = item("container", 0, 0, 800, 800);
  const inner = item("container", 100, 100, 300, 300, outer.id);
  const note = item("note", 150, 150, 100, 60, inner.id);
  const loose = item("note", 1000, 0, 100, 60);
  const index = indexScene(scene([outer, inner], [note, loose]));

  it("déplacer un conteneur emporte tout son contenu, une seule fois", () => {
    expect(topLevel(index, [outer.id, note.id])).toEqual(new Set([outer.id]));
    expect(movingSet(index, [outer.id, note.id])).toEqual(new Set([outer.id, inner.id, note.id]));
  });

  it("le conteneur visé est le plus intérieur, jamais l'élément déplacé lui-même", () => {
    expect(innermostContainer(index, { x: 200, y: 200 }, new Set())).toBe(inner.id);
    expect(innermostContainer(index, { x: 200, y: 200 }, new Set([inner.id]))).toBe(outer.id);
    expect(innermostContainer(index, { x: 900, y: 900 }, new Set())).toBeNull();
  });

  it("l'élément sous le curseur : les cartes avant les conteneurs", () => {
    expect(hitItem(index, { x: 160, y: 160 }, new Set())).toBe(note.id);
    expect(hitItem(index, { x: 160, y: 160 }, new Set([note.id]))).toBe(inner.id);
    // Cadre en cours de déplacement
    const moved = new Map([[note.id, { x: 500, y: 500, width: 100, height: 60 }]]);
    expect(hitItem(index, { x: 510, y: 510 }, new Set(), moved)).toBe(note.id);
  });

  it("rectangle : un conteneur doit y être entier", () => {
    expect(marqueeHits(index, { x: 90, y: 90, width: 200, height: 200 }).sort()).toEqual([note.id].sort());
    expect(marqueeHits(index, { x: 90, y: 90, width: 400, height: 400 }).sort()).toEqual([inner.id, note.id].sort());
  });
});

describe("redimensionnement", () => {
  const start = { x: 100, y: 100, width: 200, height: 100 };

  it("respecte la taille minimale et garde le bord opposé en place", () => {
    const f = resizedFrame(item("note", 100, 100, 200, 100), start, { dx: -1, dy: -1 }, 500, 500, false);
    expect(f).toEqual({ x: 180, y: 140, width: 120, height: 60 });
  });

  it("aligne les bords droit et bas sur la grille", () => {
    const f = resizedFrame(item("note", 100, 100, 200, 100), start, { dx: 1, dy: 1 }, 33, 7, true);
    expect(f).toEqual({ x: 100, y: 100, width: 240, height: 100 });
  });

  it("garde les proportions des images", () => {
    const f = resizedFrame(item("image", 100, 100, 200, 100), start, { dx: 1, dy: 0 }, 100, 0, false);
    expect(f).toEqual({ x: 100, y: 100, width: 300, height: 150 });
  });

  it("un émoji reste carré, un texte libre ne change que de largeur", () => {
    const square = { x: 100, y: 100, width: 64, height: 64 };
    expect(resizedFrame(item("emoji", 100, 100, 64, 64), square, { dx: 1, dy: 1 }, 36, 10, false)).toEqual({ x: 100, y: 100, width: 100, height: 100 });
    const line = { x: 100, y: 100, width: 200, height: 30 };
    expect(resizedFrame(item("text", 100, 100, 200, 30), line, { dx: 1, dy: 1 }, 80, 200, false)).toEqual({ x: 100, y: 100, width: 280, height: 30 });
  });

  it("un conteneur réduit garde la hauteur de son en-tête", () => {
    const c = { ...item("container", 100, 100, 200, CONTAINER_HEADER_HEIGHT), collapsed: true };
    expect(resizedFrame(c, start, { dx: 1, dy: 1 }, 50, 300, false).height).toBe(CONTAINER_HEADER_HEIGHT);
  });
});
