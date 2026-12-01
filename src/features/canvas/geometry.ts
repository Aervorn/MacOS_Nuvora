import type { LinkSide } from "../../bindings/LinkSide";
import type { Rect } from "../../bindings/Rect";
import type { Viewport } from "../../bindings/Viewport";

// Géométrie du canvas, côté page : ce qui sert à chaque image (zoom, défilement, culling, tracé des liens).
// Copie fidèle de `crates/nuvora-core/src/geometry.rs` ; les opérations sur le document, elles, restent
// dans Rust. Toute correction ici se reporte là-bas (et inversement) : les tests comparent les mêmes valeurs.

export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;
/** Pas de la grille (et du magnétisme), en coordonnées du canvas */
export const GRID_STEP = 20;
/** Marge autour du cadrage « tout afficher » (Swift : 60, zoom max 1) */
export const FIT_MARGIN = 60;
/** Marge du culling, en points d'écran : les éléments juste hors de la vue sont déjà dessinés */
export const CULL_MARGIN = 200;

export interface Point {
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

/** Rectangle lisible (le format du fichier, `[[x, y], [l, h]]`, est converti à la lecture) */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const box = (r: Rect): Box => ({ x: r[0][0], y: r[0][1], width: r[1][0], height: r[1][1] });

export const maxX = (b: Box) => b.x + b.width;
export const maxY = (b: Box) => b.y + b.height;
export const midX = (b: Box) => b.x + b.width / 2;
export const midY = (b: Box) => b.y + b.height / 2;

/** Des rectangles qui se touchent seulement ne se coupent pas (`Rect::intersects`) */
export function intersects(a: Box, b: Box): boolean {
  return a.x < maxX(b) && b.x < maxX(a) && a.y < maxY(b) && b.y < maxY(a);
}

export function union(a: Box, b: Box): Box {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, width: Math.max(maxX(a), maxX(b)) - x, height: Math.max(maxY(a), maxY(b)) - y };
}

export function inset(b: Box, dx: number, dy: number): Box {
  return { x: b.x + dx, y: b.y + dy, width: b.width - dx * 2, height: b.height - dy * 2 };
}

// ── Transformation écran ↔ canvas : écran = canvas × zoom + décalage ─────────

export const clampZoom = (z: number) => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

export const toScreen = (v: Viewport, p: Point): Point => ({ x: p.x * v.zoom + v.offsetX, y: p.y * v.zoom + v.offsetY });

export const toWorld = (v: Viewport, p: Point): Point => ({ x: (p.x - v.offsetX) / v.zoom, y: (p.y - v.offsetY) / v.zoom });

/** Zone du canvas visible dans une vue de taille `size` */
export function visibleWorld(v: Viewport, size: Size): Box {
  const o = toWorld(v, { x: 0, y: 0 });
  return { x: o.x, y: o.y, width: size.width / v.zoom, height: size.height / v.zoom };
}

/** Zoom autour d'un point de l'écran, qui reste sous le curseur (`CanvasTransform::zoomed`) */
export function zoomed(v: Viewport, newZoom: number, anchor: Point): Viewport {
  const zoom = clampZoom(newZoom);
  const ratio = zoom / v.zoom;
  return {
    offsetX: anchor.x - (anchor.x - v.offsetX) * ratio,
    offsetY: anchor.y - (anchor.y - v.offsetY) * ratio,
    zoom,
  };
}

/** Cadre qui montre tout le rectangle avec une marge (`CanvasTransform::fitting`) */
export function fitting(rect: Box, size: Size, margin = FIT_MARGIN, maxZoom = 1): Viewport {
  if (!(rect.width > 0 && rect.height > 0 && size.width > margin * 2 && size.height > margin * 2))
    return { offsetX: 0, offsetY: 0, zoom: 1 };
  const zoom = Math.min(
    maxZoom,
    Math.max(MIN_ZOOM, Math.min((size.width - margin * 2) / rect.width, (size.height - margin * 2) / rect.height)),
  );
  return { offsetX: size.width / 2 - midX(rect) * zoom, offsetY: size.height / 2 - midY(rect) * zoom, zoom };
}

/** Vue centrée sur un point du canvas (clic dans la miniature) */
export const centeredOn = (v: Viewport, p: Point, size: Size): Viewport => ({
  offsetX: size.width / 2 - p.x * v.zoom,
  offsetY: size.height / 2 - p.y * v.zoom,
  zoom: v.zoom,
});

/** Pas de la grille à l'écran : doublé tant qu'il fait moins de 14 points (`GridBackground`) */
export function gridScreenStep(zoom: number): number {
  let step = GRID_STEP * zoom;
  while (step < 14) step *= 2;
  return step;
}

// ── Liens ────────────────────────────────────────────────────────────────────

export interface Curve {
  start: Point;
  control1: Point;
  control2: Point;
  end: Point;
}

/**
 * Bézier cubique d'un lien (`ConnectionCurve::between`) : elle part du côté de la source tourné vers la
 * cible. En Swift elle est calculée à l'écran avec une tension d'au moins 30 points ; ici elle est calculée
 * dans le canvas, d'où `minTension = 30 / zoom` (même courbe à l'écran).
 */
export function connectionCurve(a: Box, b: Box, minTension = 30): Curve {
  const dx = midX(b) - midX(a);
  const dy = midY(b) - midY(a);
  if (Math.abs(dx) >= Math.abs(dy)) {
    const right = dx >= 0;
    const start = { x: right ? maxX(a) : a.x, y: midY(a) };
    const end = { x: right ? b.x : maxX(b), y: midY(b) };
    const k = Math.max(Math.abs(end.x - start.x) * 0.5, minTension);
    return {
      start,
      end,
      control1: { x: start.x + (right ? k : -k), y: start.y },
      control2: { x: end.x + (right ? -k : k), y: end.y },
    };
  }
  const down = dy >= 0;
  const start = { x: midX(a), y: down ? maxY(a) : a.y };
  const end = { x: midX(b), y: down ? b.y : maxY(b) };
  const k = Math.max(Math.abs(end.y - start.y) * 0.5, minTension);
  return {
    start,
    end,
    control1: { x: start.x, y: start.y + (down ? k : -k) },
    control2: { x: end.x, y: end.y + (down ? -k : k) },
  };
}

/** Milieu d'un côté, où un lien s'accroche (`anchor_point`) */
export function anchorPoint(b: Box, side: LinkSide): Point {
  switch (side) {
    case "top":
      return { x: midX(b), y: b.y };
    case "right":
      return { x: maxX(b), y: midY(b) };
    case "bottom":
      return { x: midX(b), y: maxY(b) };
    case "left":
      return { x: b.x, y: midY(b) };
  }
}

export const LINK_SIDES: LinkSide[] = ["top", "right", "bottom", "left"];

const NORMALS: Record<LinkSide, Point> = { top: { x: 0, y: -1 }, right: { x: 1, y: 0 }, bottom: { x: 0, y: 1 }, left: { x: -1, y: 0 } };

/** Côtés qui se font face, ceux que choisit `connectionCurve` (`ConnectionCurve::facing_sides`) */
export function facingSides(a: Box, b: Box): [LinkSide, LinkSide] {
  const dx = midX(b) - midX(a);
  const dy = midY(b) - midY(a);
  if (Math.abs(dx) >= Math.abs(dy)) return dx >= 0 ? ["right", "left"] : ["left", "right"];
  return dy >= 0 ? ["bottom", "top"] : ["top", "bottom"];
}

/**
 * Courbe d'un lien dont les côtés ont pu être choisis à la main (`ConnectionCurve::anchored`). Côté absent :
 * celui qui fait face ; aucun côté choisi : exactement `connectionCurve`.
 */
export function anchoredCurve(a: Box, b: Box, fromSide: LinkSide | null, toSide: LinkSide | null, minTension = 30): Curve {
  if (!fromSide && !toSide) return connectionCurve(a, b, minTension);
  const [autoFrom, autoTo] = facingSides(a, b);
  const s1 = fromSide ?? autoFrom;
  const s2 = toSide ?? autoTo;
  const start = anchorPoint(a, s1);
  const end = anchorPoint(b, s2);
  const tension = (side: LinkSide) => {
    const gap = side === "left" || side === "right" ? end.x - start.x : end.y - start.y;
    return Math.max(Math.abs(gap) * 0.5, minTension);
  };
  const [k1, k2] = [tension(s1), tension(s2)];
  const [n1, n2] = [NORMALS[s1], NORMALS[s2]];
  return {
    start,
    end,
    control1: { x: start.x + n1.x * k1, y: start.y + n1.y * k1 },
    control2: { x: end.x + n2.x * k2, y: end.y + n2.y * k2 },
  };
}

/** Côté dont le point d'accroche est le plus proche, s'il est à moins de `radius` */
export function nearestSide(b: Box, p: Point, radius: number): LinkSide | null {
  let best: LinkSide | null = null;
  let bestDistance = radius;
  for (const side of LINK_SIDES) {
    const a = anchorPoint(b, side);
    const d = Math.hypot(a.x - p.x, a.y - p.y);
    if (d <= bestDistance) {
      best = side;
      bestDistance = d;
    }
  }
  return best;
}

export function pointAt(c: Curve, t: number): Point {
  const u = 1 - t;
  const [a, b, cc, d] = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
  return {
    x: a * c.start.x + b * c.control1.x + cc * c.control2.x + d * c.end.x,
    y: a * c.start.y + b * c.control1.y + cc * c.control2.y + d * c.end.y,
  };
}

const samePoint = (a: Point, b: Point) => a.x === b.x && a.y === b.y;
const angle = (a: Point, b: Point) => Math.atan2(b.y - a.y, b.x - a.x);

/** Angle de la courbe en arrivant sur la cible */
export const endAngle = (c: Curve) => angle(samePoint(c.control2, c.end) ? c.start : c.control2, c.end);

/** Angle de la courbe en arrivant sur la source (parcourue à l'envers) */
export const startAngle = (c: Curve) => angle(samePoint(c.control1, c.start) ? c.end : c.control1, c.start);

export const curvePath = (c: Curve) =>
  `M${c.start.x} ${c.start.y}C${c.control1.x} ${c.control1.y} ${c.control2.x} ${c.control2.y} ${c.end.x} ${c.end.y}`;

// ── Tracé d'un lien avec ses flèches (dessin seulement, sans équivalent dans `geometry.rs`) ──────────

/** Morceau de la courbe entre `t0` et `t1` (algorithme de De Casteljau) */
export function subCurve(c: Curve, t0: number, t1: number): Curve {
  const lerp = (a: Point, b: Point, t: number) => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
  // Partie [t0, 1] de la courbe, puis la partie qui correspond à [t0, t1] dans celle-ci
  const split = (k: Curve, t: number): Curve => {
    const ab = lerp(k.start, k.control1, t);
    const bc = lerp(k.control1, k.control2, t);
    const cd = lerp(k.control2, k.end, t);
    const abc = lerp(ab, bc, t);
    const bcd = lerp(bc, cd, t);
    return { start: lerp(abc, bcd, t), control1: bcd, control2: cd, end: k.end };
  };
  const right = t0 > 0 ? split(c, t0) : c;
  const t = t0 < 1 ? (t1 - t0) / (1 - t0) : 1;
  if (t >= 1) return right;
  // Partie gauche [0, t] du morceau restant
  const ab = lerp(right.start, right.control1, t);
  const bc = lerp(right.control1, right.control2, t);
  const cd = lerp(right.control2, right.end, t);
  const abc = lerp(ab, bc, t);
  const bcd = lerp(bc, cd, t);
  return { start: right.start, control1: ab, control2: abc, end: lerp(abc, bcd, t) };
}

const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

/** Position `t` du point de la courbe à la distance `d` (en ligne droite) de l'extrémité choisie */
function tAtDistance(c: Curve, d: number, fromEnd: boolean): number {
  const tip = fromEnd ? c.end : c.start;
  const far = fromEnd ? 0 : 1;
  if (distance(pointAt(c, far), tip) <= d) return far;
  let [near, away] = fromEnd ? [1, 0] : [0, 1];
  for (let i = 0; i < 24; i++) {
    const mid = (near + away) / 2;
    if (distance(pointAt(c, mid), tip) < d) near = mid;
    else away = mid;
  }
  return away;
}

export interface LinkShape {
  /** Trait, arrêté à la base des flèches */
  line: string;
  endArrow: string | null;
  startArrow: string | null;
}

/**
 * Trait et flèches d'un lien. Le trait s'arrête à la base de chaque flèche, et la flèche est orientée de
 * ce point vers la pointe : sur une courbe qui tourne près de l'arrivée, le trait entre bien au milieu
 * de la tête (avec la tangente du bout de la courbe, comme en Swift, il en sortait par le côté).
 */
export function linkShape(c: Curve, arrowSize: number, atStart: boolean, atEnd: boolean): LinkShape {
  let t0 = atStart ? tAtDistance(c, arrowSize, false) : 0;
  let t1 = atEnd ? tAtDistance(c, arrowSize, true) : 1;
  if (t0 > t1) t0 = t1 = (t0 + t1) / 2; // lien plus court que ses deux flèches
  const endBase = pointAt(c, t1);
  const startBase = pointAt(c, t0);
  return {
    line: curvePath(subCurve(c, t0, t1)),
    endArrow: atEnd ? arrowPath(c.end, angle(endBase, c.end), distance(endBase, c.end)) : null,
    startArrow: atStart ? arrowPath(c.start, angle(startBase, c.start), distance(startBase, c.start)) : null,
  };
}

/** Pointe de flèche posée sur `tip`, orientée selon `angle` (`ArrowHead` en Swift) */
export function arrowPath(tip: Point, a: number, size: number): string {
  const back = { x: tip.x - Math.cos(a) * size, y: tip.y - Math.sin(a) * size };
  const spread = size * 0.36;
  const left = { x: back.x + Math.cos(a + Math.PI / 2) * spread, y: back.y + Math.sin(a + Math.PI / 2) * spread };
  const right = { x: back.x + Math.cos(a - Math.PI / 2) * spread, y: back.y + Math.sin(a - Math.PI / 2) * spread };
  return `M${tip.x} ${tip.y}L${left.x} ${left.y}L${right.x} ${right.y}Z`;
}
