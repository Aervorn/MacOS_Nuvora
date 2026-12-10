import type { CanvasScene } from "../../../bindings/CanvasScene";
import type { Id } from "../../../bindings/Id";
import { anchoredCurve, box, intersects, pointAt, union, type Box } from "../geometry";
import { descendants, indexScene } from "../sceneIndex";

// Ce qu'on exporte, et à quelle taille.

export type ExportFormat = "png" | "pdf";

/** Marge autour du contenu, en points du canvas */
export const EXPORT_PADDING = 48;
/** Plus grand côté d'une page PDF lisible partout (200 pouces) ; au-delà, le contenu est réduit */
export const MAX_SIDE = 14400;
/** Un PNG a deux pixels par point (écrans Retina), sans dépasser ce nombre de pixels */
export const MAX_PIXELS = 64_000_000;

export interface ExportPlan {
  scene: CanvasScene;
  /** Zone du canvas exportée */
  area: Box;
  scale: number;
  /** Taille du résultat : points du PDF, pixels du PNG */
  width: number;
  height: number;
}

/**
 * `ids` : la sélection (avec le contenu des conteneurs, et les surligneurs posés dessus), ou `null` pour tout
 * le canvas. Rend `null` s'il n'y a rien à exporter.
 */
export function exportPlan(scene: CanvasScene, ids: Iterable<Id> | null, format: ExportFormat): ExportPlan | null {
  let kept = scene;
  if (ids) {
    const index = indexScene(scene);
    const chosen = new Set<Id>();
    for (const id of ids) {
      if (!index.byId.has(id)) continue;
      chosen.add(id);
      for (const child of descendants(index, id)) chosen.add(child);
    }
    const frames = [...chosen].map((id) => box(index.byId.get(id)!.frame));
    for (const item of scene.items)
      if (item.kind === "highlight" && frames.some((f) => intersects(f, box(item.frame)))) chosen.add(item.id);
    kept = {
      ...scene,
      containers: scene.containers.filter((i) => chosen.has(i.id)),
      items: scene.items.filter((i) => chosen.has(i.id)),
      connections: scene.connections.filter((c) => chosen.has(c.fromID) && chosen.has(c.toID)),
    };
  }

  const boxes = [...kept.containers, ...kept.items].map((i) => box(i.frame));
  if (!boxes.length) return null;
  // Les courbes des liens peuvent sortir du rectangle de leurs deux éléments
  for (const c of kept.connections) {
    const curve = anchoredCurve(box(c.from), box(c.to), c.fromSide, c.toSide, 30);
    for (let t = 0; t <= 10; t++) boxes.push({ ...pointAt(curve, t / 10), width: 0, height: 0 });
  }
  const content = boxes.reduce(union);
  const area = {
    x: content.x - EXPORT_PADDING,
    y: content.y - EXPORT_PADDING,
    width: content.width + EXPORT_PADDING * 2,
    height: content.height + EXPORT_PADDING * 2,
  };

  const fits = MAX_SIDE / Math.max(area.width, area.height);
  const scale = format === "pdf" ? Math.min(1, fits) : Math.min(2, fits, Math.sqrt(MAX_PIXELS / (area.width * area.height)));
  return { scene: kept, area, scale, width: Math.floor(area.width * scale), height: Math.floor(area.height * scale) };
}
