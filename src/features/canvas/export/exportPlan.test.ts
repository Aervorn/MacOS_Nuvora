import { describe, expect, it } from "vitest";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import type { CanvasScene } from "../../../bindings/CanvasScene";
import type { ItemKind } from "../../../bindings/ItemKind";
import { EXPORT_PADDING, MAX_PIXELS, MAX_SIDE, exportPlan } from "./exportPlan";

const item = (id: string, kind: ItemKind, x: number, y: number, width: number, height: number, parentID?: string) =>
  ({ id, kind, frame: [[x, y], [width, height]], parentID }) as unknown as CanvasItem;

const scene = (containers: CanvasItem[], items: CanvasItem[]) =>
  ({ containers, items, connections: [], collapsed: [], notes: {}, bounds: null, cardCount: 0, containerCount: 0 }) as unknown as CanvasScene;

describe("exportPlan", () => {
  const sample = scene(
    [item("box", "container", 0, 0, 400, 300)],
    [item("in", "note", 20, 60, 100, 60, "box"), item("out", "note", 900, 0, 100, 60), item("mark", "highlight", 25, 65, 60, 20)],
  );

  it("exporte tout le canvas avec une marge, en PNG à deux pixels par point", () => {
    const plan = exportPlan(sample, null, "png")!;
    expect(plan.area).toEqual({ x: -EXPORT_PADDING, y: -EXPORT_PADDING, width: 1000 + 96, height: 300 + 96 });
    expect([plan.scale, plan.width, plan.height]).toEqual([2, 2192, 792]);
  });

  it("garde le contenu d'un conteneur sélectionné et les surligneurs posés dessus", () => {
    const plan = exportPlan(sample, ["box"], "pdf")!;
    expect([...plan.scene.containers, ...plan.scene.items].map((i) => i.id)).toEqual(["box", "in", "mark"]);
    expect(plan.scale).toBe(1);
  });

  it("réduit un très grand canvas", () => {
    const huge = scene([], [item("a", "note", 0, 0, 100, 60), item("b", "note", 40_000, 30_000, 100, 60)]);
    const pdf = exportPlan(huge, null, "pdf")!;
    expect(Math.max(pdf.width, pdf.height)).toBeLessThanOrEqual(MAX_SIDE);
    const png = exportPlan(huge, null, "png")!;
    expect(png.width * png.height).toBeLessThanOrEqual(MAX_PIXELS);
  });

  it("ne rend rien pour un canvas vide", () => {
    expect(exportPlan(scene([], []), null, "png")).toBeNull();
  });
});
