import { maxX, maxY, midX, midY, type Box } from "./geometry";

// Repères d'alignement (décembre 2026, repris de Zettly) : pendant un déplacement ou un redimensionnement, le
// cadre se cale sur les bords et les centres des éléments voisins, et sur des espacements égaux. Les lignes de
// repère sont dessinées par `SelectionLayer`. Tout est en coordonnées du canvas ; le seuil (8 points d'écran)
// est divisé par le zoom par l'appelant. ⌘ enfoncée pendant le geste : pas de calage.

/** Distance (points d'écran) en dessous de laquelle le cadre se cale */
export const GUIDE_THRESHOLD = 8;

/** Ligne de repère : verticale (`x`) ou horizontale (`y`), de `from` à `to` sur l'autre axe */
export interface GuideLine {
  axis: "x" | "y";
  pos: number;
  from: number;
  to: number;
}

/** Espacements égaux : segments (sur l'axe donné) qui ont la même longueur, posés à la hauteur `at` */
export interface GuideGap {
  axis: "x" | "y";
  segments: { start: number; end: number; at: number }[];
}

export interface Guides {
  lines: GuideLine[];
  gaps: GuideGap[];
}

export const NO_GUIDES: Guides = { lines: [], gaps: [] };

type Axis = "x" | "y";

const lo = (b: Box, a: Axis) => (a === "x" ? b.x : b.y);
const hi = (b: Box, a: Axis) => (a === "x" ? maxX(b) : maxY(b));
const mid = (b: Box, a: Axis) => (a === "x" ? midX(b) : midY(b));
const other = (a: Axis): Axis => (a === "x" ? "y" : "x");
/** Les deux cadres se recouvrent sur l'axe donné (pour les espacements : ils sont « en face ») */
const overlaps = (a: Box, b: Box, axis: Axis) => lo(a, axis) < hi(b, axis) && lo(b, axis) < hi(a, axis);
const shifted = (b: Box, axis: Axis, d: number): Box => (axis === "x" ? { ...b, x: b.x + d } : { ...b, y: b.y + d });

interface Snap {
  delta: number;
  /** Positions alignées (sur l'axe), pour les lignes */
  positions: number[];
  gap?: GuideGap;
}

/** Meilleur calage d'un cadre déplacé sur un axe : bords et centres alignés, puis espacements égaux */
function snapAxis(moving: Box, others: Box[], axis: Axis, threshold: number): Snap | null {
  let best: Snap | null = null;
  const consider = (delta: number, position: number) => {
    if (Math.abs(delta) > threshold) return;
    if (!best || Math.abs(delta) < Math.abs(best.delta) - 0.01) best = { delta, positions: [position] };
    else if (Math.abs(delta - best.delta) < 0.01 && !best.gap) best.positions.push(position);
  };
  const edges = [lo(moving, axis), mid(moving, axis), hi(moving, axis)];
  for (const o of others) {
    for (const target of [lo(o, axis), mid(o, axis), hi(o, axis)]) {
      for (const edge of edges) consider(target - edge, target);
    }
  }
  const gap = snapGap(moving, others, axis, threshold);
  const current = best as Snap | null;
  if (gap && (!current || Math.abs(gap.delta) < Math.abs(current.delta) - 0.01)) return gap;
  return current;
}

/** Espacements égaux sur un axe, avec les voisins « en face » (qui se recouvrent sur l'autre axe) :
 *  centré entre deux voisins, ou à la même distance d'un voisin que celui-ci du suivant */
function snapGap(moving: Box, others: Box[], axis: Axis, threshold: number): Snap | null {
  const cross = other(axis);
  const facing = others.filter((o) => overlaps(o, moving, cross));
  const before = facing.filter((o) => hi(o, axis) <= lo(moving, axis) + threshold).sort((a, b) => hi(b, axis) - hi(a, axis));
  const after = facing.filter((o) => lo(o, axis) >= hi(moving, axis) - threshold).sort((a, b) => lo(a, axis) - lo(b, axis));
  const at = (a: Box, b: Box) => (Math.max(lo(a, cross), lo(b, cross)) + Math.min(hi(a, cross), hi(b, cross))) / 2;
  const candidates: Snap[] = [];
  const prev = before[0];
  const next = after[0];
  // Centré entre les deux voisins
  if (prev && next) {
    const room = lo(next, axis) - hi(prev, axis) - (hi(moving, axis) - lo(moving, axis));
    if (room >= 0) {
      const target = hi(prev, axis) + room / 2;
      const placed = shifted(moving, axis, target - lo(moving, axis));
      candidates.push({
        delta: target - lo(moving, axis),
        positions: [],
        gap: {
          axis,
          segments: [
            { start: hi(prev, axis), end: lo(placed, axis), at: at(prev, placed) },
            { start: hi(placed, axis), end: lo(next, axis), at: at(placed, next) },
          ],
        },
      });
    }
  }
  // Même espacement que celui qui sépare le voisin du suivant, de chaque côté
  if (prev) {
    const prev2 = others
      .filter((o) => overlaps(o, prev, cross) && hi(o, axis) <= lo(prev, axis))
      .sort((a, b) => hi(b, axis) - hi(a, axis))[0];
    if (prev2) {
      const space = lo(prev, axis) - hi(prev2, axis);
      const target = hi(prev, axis) + space;
      const placed = shifted(moving, axis, target - lo(moving, axis));
      candidates.push({
        delta: target - lo(moving, axis),
        positions: [],
        gap: {
          axis,
          segments: [
            { start: hi(prev2, axis), end: lo(prev, axis), at: at(prev2, prev) },
            { start: hi(prev, axis), end: lo(placed, axis), at: at(prev, placed) },
          ],
        },
      });
    }
  }
  if (next) {
    const next2 = others
      .filter((o) => overlaps(o, next, cross) && lo(o, axis) >= hi(next, axis))
      .sort((a, b) => lo(a, axis) - lo(b, axis))[0];
    if (next2) {
      const space = lo(next2, axis) - hi(next, axis);
      const target = lo(next, axis) - space - (hi(moving, axis) - lo(moving, axis));
      const placed = shifted(moving, axis, target - lo(moving, axis));
      candidates.push({
        delta: target - lo(moving, axis),
        positions: [],
        gap: {
          axis,
          segments: [
            { start: hi(placed, axis), end: lo(next, axis), at: at(placed, next) },
            { start: hi(next, axis), end: lo(next2, axis), at: at(next, next2) },
          ],
        },
      });
    }
  }
  const valid = candidates.filter((c) => Math.abs(c.delta) <= threshold);
  valid.sort((a, b) => Math.abs(a.delta) - Math.abs(b.delta));
  return valid[0] ?? null;
}

/** Lignes qui passent par les positions alignées, sur toute l'étendue du cadre et des voisins concernés */
function linesFor(axis: Axis, positions: number[], placed: Box, others: Box[]): GuideLine[] {
  const cross = other(axis);
  const lines: GuideLine[] = [];
  for (const pos of [...new Set(positions.map((p) => Math.round(p * 100) / 100))]) {
    const touching = [placed, ...others].filter((b) => [lo(b, axis), mid(b, axis), hi(b, axis)].some((v) => Math.abs(v - pos) < 0.5));
    if (touching.length < 2) continue;
    lines.push({
      axis,
      pos,
      from: Math.min(...touching.map((b) => lo(b, cross))),
      to: Math.max(...touching.map((b) => hi(b, cross))),
    });
  }
  return lines;
}

/** Déplacement calé : le décalage à ajouter, et les repères à dessiner */
export function alignMove(moving: Box, others: Box[], threshold: number): { dx: number; dy: number; guides: Guides } {
  const sx = snapAxis(moving, others, "x", threshold);
  const sy = snapAxis(moving, others, "y", threshold);
  const dx = sx?.delta ?? 0;
  const dy = sy?.delta ?? 0;
  const placed = { ...moving, x: moving.x + dx, y: moving.y + dy };
  const guides: Guides = {
    lines: [...(sx ? linesFor("x", sx.positions, placed, others) : []), ...(sy ? linesFor("y", sy.positions, placed, others) : [])],
    gaps: [sx?.gap, sy?.gap].filter((g): g is GuideGap => !!g),
  };
  return { dx, dy, guides };
}

/** Redimensionnement calé : les bords tirés (`dx`, `dy` : -1, 0 ou 1) se posent sur les bords et centres des
 *  voisins. Le cadre ne descend pas sous la taille minimale. */
export function alignResize(
  frame: Box,
  edge: { dx: number; dy: number },
  others: Box[],
  threshold: number,
  minimum: { width: number; height: number },
): { frame: Box; guides: Guides } {
  let result = { ...frame };
  const positions: { axis: Axis; pos: number }[] = [];
  for (const axis of ["x", "y"] as Axis[]) {
    const side = axis === "x" ? edge.dx : edge.dy;
    if (side === 0) continue;
    const current = side > 0 ? hi(result, axis) : lo(result, axis);
    let best: { delta: number; pos: number } | null = null;
    for (const o of others)
      for (const target of [lo(o, axis), mid(o, axis), hi(o, axis)]) {
        const delta = target - current;
        if (Math.abs(delta) <= threshold && (!best || Math.abs(delta) < Math.abs(best.delta))) best = { delta, pos: target };
      }
    if (!best) continue;
    const size = axis === "x" ? "width" : "height";
    const newSize = result[size] + (side > 0 ? best.delta : -best.delta);
    if (newSize < minimum[size]) continue;
    result = { ...result, [size]: newSize, ...(side < 0 ? { [axis]: best.pos } : {}) };
    positions.push({ axis, pos: best.pos });
  }
  const lines = positions.flatMap(({ axis, pos }) => linesFor(axis, [pos], result, others));
  return { frame: result, guides: { lines, gaps: [] } };
}
