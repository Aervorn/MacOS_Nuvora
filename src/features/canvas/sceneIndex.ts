import type { CanvasItem } from "../../bindings/CanvasItem";
import type { CanvasScene } from "../../bindings/CanvasScene";
import type { Id } from "../../bindings/Id";
import type { ItemKind } from "../../bindings/ItemKind";
import { GRID_STEP, box, maxX, maxY, midX, midY, type Box, type Point } from "./geometry";

// Ce dont un geste a besoin à chaque mouvement du pointeur, calculé sur la scène (éléments visibles) :
// parents, descendants, conteneur visé, élément sous le curseur, contraintes de taille. Copie des
// fonctions correspondantes de `ops.rs` et `model.rs`, limitée à ce qui est affiché ; le résultat définitif
// est toujours calculé par Rust à la fin du geste (`CanvasEdit`).

export const CONTAINER_HEADER_HEIGHT = 44;

export interface SceneIndex {
  /** Éléments visibles, conteneurs compris */
  byId: Map<Id, CanvasItem>;
  /** Ordre de dessin : conteneurs (du plus extérieur au plus intérieur), puis les autres */
  ordered: CanvasItem[];
  children: Map<Id, Id[]>;
}

const cache = new WeakMap<CanvasScene, SceneIndex>();

export function indexScene(scene: CanvasScene): SceneIndex {
  const cached = cache.get(scene);
  if (cached) return cached;
  const ordered = [...scene.containers, ...scene.items];
  const byId = new Map(ordered.map((i) => [i.id, i]));
  const children = new Map<Id, Id[]>();
  for (const item of ordered) {
    if (!item.parentID) continue;
    const list = children.get(item.parentID);
    if (list) list.push(item.id);
    else children.set(item.parentID, [item.id]);
  }
  const index = { byId, ordered, children };
  cache.set(scene, index);
  return index;
}

/** Conteneurs qui englobent l'élément, du plus proche au plus lointain (protégé contre les boucles) */
export function ancestors(index: SceneIndex, id: Id): Id[] {
  const result: Id[] = [];
  let current = index.byId.get(id)?.parentID;
  while (current && current !== id && !result.includes(current)) {
    result.push(current);
    current = index.byId.get(current)?.parentID;
  }
  return result;
}

/** Tous les éléments contenus, à toutes les profondeurs */
export function descendants(index: SceneIndex, id: Id): Set<Id> {
  const result = new Set<Id>();
  const queue = [id];
  while (queue.length) {
    for (const child of index.children.get(queue.pop()!) ?? []) {
      if (child !== id && !result.has(child)) {
        result.add(child);
        queue.push(child);
      }
    }
  }
  return result;
}

/** Éléments de la liste qui ne sont pas déjà contenus dans un autre élément de la liste */
export function topLevel(index: SceneIndex, ids: Iterable<Id>): Set<Id> {
  const set = new Set(ids);
  return new Set([...set].filter((id) => !ancestors(index, id).some((a) => set.has(a))));
}

/** Ce qui bouge quand on déplace ces éléments : eux et tout leur contenu */
export function movingSet(index: SceneIndex, ids: Iterable<Id>): Set<Id> {
  const result = new Set<Id>();
  for (const root of topLevel(index, ids)) {
    result.add(root);
    for (const d of descendants(index, root)) result.add(d);
  }
  return result;
}

const containsPoint = (b: Box, p: Point) => b.width > 0 && b.height > 0 && p.x >= b.x && p.x < maxX(b) && p.y >= b.y && p.y < maxY(b);

/**
 * Conteneur développé le plus intérieur qui contient le point, hors exclusions ; à profondeur égale, le
 * plus petit (`innermost_container`).
 */
export function innermostContainer(index: SceneIndex, point: Point, excluded: Set<Id>): Id | null {
  let best: { item: CanvasItem; depth: number } | null = null;
  for (const c of index.ordered) {
    if (c.kind !== "container" || c.collapsed || excluded.has(c.id) || !containsPoint(box(c.frame), point)) continue;
    const depth = ancestors(index, c.id).length;
    const better =
      !best ||
      (best.depth !== depth ? best.depth < depth : area(box(best.item.frame)) > area(box(c.frame)));
    if (better) best = { item: c, depth };
  }
  return best?.item.id ?? null;
}

const area = (b: Box) => b.width * b.height;

/** Élément le plus haut sous un point du canvas (les cartes avant les conteneurs), hors exclusions et hors
    surligneurs, que les clics traversent */
export function hitItem(index: SceneIndex, point: Point, excluded: Set<Id>, frames?: Map<Id, Box>): Id | null {
  const frameOf = (i: CanvasItem) => frames?.get(i.id) ?? box(i.frame);
  for (let i = index.ordered.length - 1; i >= 0; i--) {
    const item = index.ordered[i];
    if (item.kind !== "highlight" && !excluded.has(item.id) && containsPoint(frameOf(item), point)) return item.id;
  }
  return null;
}

/**
 * Sélection au rectangle (`backgroundDrag`) : un conteneur doit être entièrement dans le rectangle, sinon
 * on le prendrait à chaque fois ; les autres éléments n'ont qu'à le toucher.
 */
export function marqueeHits(index: SceneIndex, rect: Box): Id[] {
  return index.ordered
    .filter((item) => {
      const f = box(item.frame);
      return item.kind === "container"
        ? f.x >= rect.x && maxX(f) <= maxX(rect) && f.y >= rect.y && maxY(f) <= maxY(rect)
        : f.x < maxX(rect) && rect.x < maxX(f) && f.y < maxY(rect) && rect.y < maxY(f);
    })
    .map((i) => i.id);
}

// ── Redimensionnement ────────────────────────────────────────────────────────

/** Taille minimale par type (`CanvasItem::minimum_size`) */
export const MINIMUM_SIZE: Record<ItemKind, { width: number; height: number }> = {
  note: { width: 120, height: 60 },
  voice: { width: 220, height: 110 },
  image: { width: 80, height: 60 },
  video: { width: 80, height: 60 },
  document: { width: 160, height: 120 },
  link: { width: 200, height: 90 },
  container: { width: 200, height: CONTAINER_HEADER_HEIGHT },
  text: { width: 40, height: 20 },
  emoji: { width: 24, height: 24 },
  highlight: { width: 16, height: 10 },
};

export const snapped = (value: number, step: number) => (step > 0 ? Math.round(value / step) * step : value);

/** Bord ou coin tiré : -1 (gauche / haut), 0 ou 1 (droite / bas) sur chaque axe */
export interface ResizeEdge {
  dx: -1 | 0 | 1;
  dy: -1 | 0 | 1;
}

/**
 * Nouveau cadre pendant un redimensionnement (`resizeItem`) : tailles minimales, grille (bords droit et
 * bas seulement, comme en Swift), proportions des images, vidéos et émojis, hauteur fixe d'un conteneur réduit
 * et d'un texte libre.
 * `tx`, `ty` : déplacement du pointeur, en coordonnées du canvas.
 */
export function resizedFrame(item: CanvasItem, start: Box, edge: ResizeEdge, tx: number, ty: number, snap: boolean): Box {
  const minimum = MINIMUM_SIZE[item.kind];
  let w = start.width;
  let h = start.height;
  if (edge.dx !== 0) w = Math.max(minimum.width, start.width + edge.dx * tx);
  if (edge.dy !== 0) h = Math.max(minimum.height, start.height + edge.dy * ty);
  if (snap) {
    if (edge.dx > 0) w = Math.max(minimum.width, snapped(start.x + w, GRID_STEP) - start.x);
    if (edge.dy > 0) h = Math.max(minimum.height, snapped(start.y + h, GRID_STEP) - start.y);
  }
  if ((item.kind === "image" || item.kind === "video" || item.kind === "emoji") && start.width > 0 && start.height > 0) {
    const ratio = start.height / start.width;
    if (edge.dx !== 0) h = Math.max(minimum.height, w * ratio);
    else w = Math.max(minimum.width, h / ratio);
  }
  if (item.kind === "container" && item.collapsed) h = CONTAINER_HEADER_HEIGHT;
  // Texte libre : seule la largeur se règle, la hauteur suit le texte
  if (item.kind === "text") h = start.height;
  return {
    x: edge.dx < 0 ? maxX(start) - w : start.x,
    y: edge.dy < 0 ? maxY(start) - h : start.y,
    width: w,
    height: h,
  };
}

/** Centre d'un cadre */
export const center = (b: Box): Point => ({ x: midX(b), y: midY(b) });
