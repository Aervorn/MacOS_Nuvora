import { useEffect, type RefObject } from "react";
import type { Id } from "../../bindings/Id";
import type { LinkSide } from "../../bindings/LinkSide";
import { useCanvasStore } from "./canvasStore";
import { box, nearestSide, toWorld, type Box, type Point } from "./geometry";
import {
  CONTAINER_HEADER_HEIGHT,
  ancestors,
  descendants,
  center,
  hitItem,
  indexScene,
  innermostContainer,
  marqueeHits,
  movingSet,
  resizedFrame,
  snapped,
  topLevel,
  type ResizeEdge,
} from "./sceneIndex";
import { GRID_STEP, intersects, union, visibleWorld } from "./geometry";
import { GUIDE_THRESHOLD, NO_GUIDES, alignMove, alignResize } from "./guides";
import { MINIMUM_SIZE, type SceneIndex } from "./sceneIndex";

// Gestes à la souris et au trackpad sur le canvas (`ItemView.moveGesture`, `ResizeHandles`, `ConnectHandle`,
// `CanvasView.backgroundDrag` en Swift). Un seul écouteur sur la surface ; ce qui est sous le pointeur est
// reconnu par ses attributs `data-*` :
//   data-link-id      trait d'un lien          → sélectionne le lien
//   data-collapse     chevron d'un conteneur   → réduit / développe
//   data-resize       poignée de taille        → redimensionne (data-id, data-dx, data-dy)
//   data-connect      poignée « + »            → tire un lien (data-side : côté de départ)
//   data-item-id      carte ou conteneur       → sélectionne, puis déplace (surligneur : son bord seul)
//   (rien)            fond                     → rectangle de sélection, ou désélection au clic
//   data-interactive  case, lien, bouton, champ → laissé à l'élément (pas de sélection ni de glisser)
// Double-clic : sur une note, sa saisie ; sur l'en-tête d'un conteneur, son titre ; sur le fond ou dans le
// corps d'un conteneur, une nouvelle note ; sur un lien, son libellé. Clic droit : menu contextuel.
// Il est reconnu ici, à partir des appuis (pas de l'événement `dblclick`, que la capture du pointeur et
// WebKit adressent mal), et l'élément visé est trouvé par la géométrie de la scène.
// Un clic ailleurs que dans le texte en cours de saisie termine la saisie.
// Le geste est dessiné par la page (`gesture`), puis envoyé à Rust au relâchement.
// Un lien lâché sur la carte d'arrivée est automatique ; lâché sur un de ses 4 points d'accroche, il garde
// le côté de départ et ce point (côtés choisis à la main).
// Espace enfoncée ou mode main : `useCanvasInput` fait défiler, ce crochet ne fait rien.

/** Distance (points d'écran) au-delà de laquelle un clic devient un glisser */
const DRAG_THRESHOLD = 3;
/** Rayon (points d'écran) autour d'un point d'accroche où le lien s'y accroche */
const ANCHOR_RADIUS = 16;
/** Double-clic : deux appuis à moins de 500 ms (délai par défaut de macOS) et de 6 points l'un de l'autre */
const DOUBLE_CLICK_DELAY = 500;
const DOUBLE_CLICK_DISTANCE = 6;

type Drag =
  | { kind: "background"; start: Point; base: Set<Id>; moved: boolean }
  | {
      kind: "move";
      id: Id;
      start: Point;
      moved: boolean;
      /** Sélectionné avec d'autres : on ne garde que lui au relâchement, s'il n'a pas bougé */
      selectOnly: boolean;
      origins: Map<Id, Box> | null;
      roots: Set<Id>;
      delta: Point;
      /** Voisins visibles pour les repères d'alignement (cadres), relevés au début du glisser */
      others: Box[];
    }
  | { kind: "resize"; id: Id; edge: ResizeEdge; start: Point; frame: Box; result: Box | null; others: Box[] | null }
  | { kind: "connect"; from: Id; fromSide: LinkSide; start: Point; moved: boolean };

export function useCanvasPointer(surface: RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    const el = surface.current;
    if (!el) return;
    const store = useCanvasStore.getState;
    let drag: Drag | null = null;
    let pointerId: number | null = null;
    /** Appui précédent, pour reconnaître un double-clic */
    let lastPress: { time: number; x: number; y: number } | null = null;

    const local = (e: PointerEvent): Point => {
      const r = el.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    const world = (p: Point) => toWorld(store().viewport, p);
    const far = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y) > DRAG_THRESHOLD;

    const onPointerDown = (e: PointerEvent) => {
      const s = store();
      if (e.button !== 0 || s.spacePanning || s.handMode || !s.scene) return;
      const target = e.target as Element;
      const p = local(e);
      const extend = e.shiftKey || e.metaKey;

      // Clic hors du texte en cours de saisie : la saisie se termine (`endEditing`)
      const editing = s.editing;
      if (editing && editing.mode !== "full") {
        const inside = target.closest(`[data-item-id="${editing.id}"]`) || target.closest(".markdown-toolbar");
        if (!inside) void s.endEditing();
      }
      if (target.closest("[data-interactive]")) {
        lastPress = null;
        return;
      }

      // Second appui d'un double-clic : saisie du texte de l'élément, ou nouvelle note sur le fond
      const now = performance.now();
      const previous = lastPress;
      lastPress = { time: now, x: e.clientX, y: e.clientY };
      const isDouble =
        previous &&
        now - previous.time < DOUBLE_CLICK_DELAY &&
        Math.hypot(e.clientX - previous.x, e.clientY - previous.y) < DOUBLE_CLICK_DISTANCE;
      if (isDouble && !target.closest("[data-resize], [data-connect], [data-collapse]")) {
        lastPress = null;
        e.preventDefault();
        // Sur un lien : son libellé
        const linkHit = target.closest("[data-link-id]");
        if (linkHit) {
          s.editLinkLabel(linkHit.getAttribute("data-link-id"));
          return;
        }
        // Bord d'un surligneur : rien à ouvrir, et pas de note dessous
        if (target.closest(".highlight")) return;
        const point = world(p);
        const index = indexScene(s.scene);
        const hit = hitItem(index, point, new Set());
        const hitItemData = hit ? index.byId.get(hit) : undefined;
        // Dans le corps d'un conteneur développé (sous l'en-tête) : une note à cet endroit, comme sur le fond
        const inContainerBody =
          hitItemData?.kind === "container" &&
          !hitItemData.collapsed &&
          point.y - hitItemData.frame[0][1] > CONTAINER_HEADER_HEIGHT;
        if (hit && !inContainerBody) s.activate(hit);
        else void s.addNote(point);
        return;
      }

      const link = target.closest("[data-link-id]");
      if (link) {
        s.selectLink(link.getAttribute("data-link-id"));
        return;
      }
      const collapse = target.closest("[data-collapse]");
      if (collapse) {
        void s.edit({ type: "toggleCollapse", id: collapse.getAttribute("data-collapse")! });
        return;
      }

      const index = indexScene(s.scene);
      const resize = target.closest("[data-resize]");
      const connect = target.closest("[data-connect]");
      const item = target.closest("[data-item-id]");
      if (resize) {
        const id = resize.getAttribute("data-id")!;
        const current = index.byId.get(id);
        if (!current) return;
        const edge = {
          dx: Number(resize.getAttribute("data-dx")),
          dy: Number(resize.getAttribute("data-dy")),
        } as ResizeEdge;
        drag = { kind: "resize", id, edge, start: p, frame: box(current.frame), result: null, others: null };
      } else if (connect) {
        const fromSide = (connect.getAttribute("data-side") ?? "right") as LinkSide;
        drag = { kind: "connect", from: connect.getAttribute("data-connect")!, fromSide, start: p, moved: false };
      } else if (item) {
        const id = item.getAttribute("data-item-id")!;
        let selectOnly = false;
        if (extend) {
          const next = new Set(s.selection);
          if (next.has(id)) next.delete(id);
          else next.add(id);
          s.select(next);
        } else if (!s.selection.has(id)) {
          s.select([id]);
        } else {
          selectOnly = true;
        }
        drag = { kind: "move", id, start: p, moved: false, selectOnly, origins: null, roots: new Set(), delta: { x: 0, y: 0 }, others: [] };
      } else {
        drag = { kind: "background", start: p, base: extend ? new Set(s.selection) : new Set(), moved: false };
      }
      e.preventDefault();
      pointerId = e.pointerId;
      el.setPointerCapture(e.pointerId);
    };

    const onPointerMove = (e: PointerEvent) => {
      const s = store();
      if (!drag || e.pointerId !== pointerId || !s.scene) {
        updateHover(e);
        return;
      }
      const p = local(e);
      const index = indexScene(s.scene);
      const zoom = s.viewport.zoom;

      switch (drag.kind) {
        case "background": {
          if (!drag.moved && !far(p, drag.start)) return;
          drag.moved = true;
          const rect = {
            x: Math.min(drag.start.x, p.x),
            y: Math.min(drag.start.y, p.y),
            width: Math.abs(p.x - drag.start.x),
            height: Math.abs(p.y - drag.start.y),
          };
          const a = world({ x: rect.x, y: rect.y });
          const hits = marqueeHits(index, { x: a.x, y: a.y, width: rect.width / zoom, height: rect.height / zoom });
          s.setGesture({ marquee: rect });
          s.select([...drag.base, ...hits]);
          return;
        }
        case "move": {
          if (!drag.moved && !far(p, drag.start)) return;
          if (!drag.moved) {
            drag.moved = true;
            // Ce qui bouge : la sélection (sans ce qui est déjà dans un élément sélectionné) et son contenu
            if (!store().selection.has(drag.id)) return;
            const moving = movingSet(index, store().selection);
            drag.roots = topLevel(index, store().selection);
            drag.origins = new Map([...moving].flatMap((id) => {
              const i = index.byId.get(id);
              return i ? [[id, box(i.frame)] as [Id, Box]] : [];
            }));
            drag.others = neighbours(index, new Set([...moving, ...[...drag.roots].flatMap((r) => ancestors(index, r))]));
          }
          if (!drag.origins) return;
          const primary = drag.origins.get(drag.id)!;
          let dx = (p.x - drag.start.x) / zoom;
          let dy = (p.y - drag.start.y) / zoom;
          let guides = NO_GUIDES;
          if (s.snapToGrid) {
            dx = snapped(primary.x + dx, GRID_STEP) - primary.x;
            dy = snapped(primary.y + dy, GRID_STEP) - primary.y;
          // Un surligneur se pose librement : pas de repères quand on ne déplace que des surligneurs
          } else if (s.alignmentGuides && !e.metaKey && drag.others.length && [...drag.roots].some((r) => index.byId.get(r)?.kind !== "highlight")) {
            // Le cadre qui englobe tout ce qui bouge se cale sur les voisins
            const origins = drag.origins;
            const bounds = [...drag.roots].flatMap((r) => origins.get(r) ?? []).reduce(union);
            const aligned = alignMove({ ...bounds, x: bounds.x + dx, y: bounds.y + dy }, drag.others, GUIDE_THRESHOLD / zoom);
            dx += aligned.dx;
            dy += aligned.dy;
            guides = aligned.guides;
          }
          drag.delta = { x: dx, y: dy };
          const frames = new Map<Id, Box>();
          for (const [id, f] of drag.origins) frames.set(id, { ...f, x: f.x + dx, y: f.y + dy });
          // Conteneur visé : celui sous le centre de l'élément tiré
          const dropContainer = drag.roots.has(drag.id)
            ? innermostContainer(index, center(frames.get(drag.id)!), new Set(drag.origins.keys()))
            : null;
          s.setGesture({ frames, dropContainer, guides });
          return;
        }
        case "resize": {
          const item = index.byId.get(drag.id);
          if (!item) return;
          let frame = resizedFrame(item, drag.frame, drag.edge, (p.x - drag.start.x) / zoom, (p.y - drag.start.y) / zoom, s.snapToGrid);
          let guides = NO_GUIDES;
          // Repères : pas pour ce qui garde ses proportions (images, vidéos, émojis), ni pour un surligneur
          const keepsRatio = item.kind === "image" || item.kind === "video" || item.kind === "emoji";
          if (!s.snapToGrid && s.alignmentGuides && !e.metaKey && !keepsRatio && item.kind !== "highlight") {
            drag.others ??= neighbours(index, new Set([drag.id, ...descendants(index, drag.id), ...ancestors(index, drag.id)]));
            const aligned = alignResize(frame, drag.edge, drag.others, GUIDE_THRESHOLD / zoom, MINIMUM_SIZE[item.kind]);
            frame = aligned.frame;
            guides = aligned.guides;
          }
          drag.result = frame;
          s.setGesture({ frames: new Map([[drag.id, frame]]), guides });
          return;
        }
        case "connect": {
          if (!drag.moved && !far(p, drag.start)) return;
          drag.moved = true;
          const point = world(p);
          // Ni l'élément de départ ni les conteneurs qui l'englobent
          const excluded = new Set([drag.from, ...ancestors(index, drag.from)]);
          // Les points d'accroche dépassent un peu du bord : la carte reste visée autour d'eux
          let target = hitItem(index, point, excluded);
          let targetSide: LinkSide | null = null;
          const near = s.gesture.target ? index.byId.get(s.gesture.target) : undefined;
          if (near) {
            const side = nearestSide(box(near.frame), point, ANCHOR_RADIUS / zoom);
            if (side) [target, targetSide] = [near.id, side];
          }
          if (target && !targetSide) {
            const item = index.byId.get(target);
            if (item) targetSide = nearestSide(box(item.frame), point, ANCHOR_RADIUS / zoom);
          }
          s.setGesture({ pending: { from: drag.from, fromSide: drag.fromSide, point }, target, targetSide });
          return;
        }
      }
    };

    const onPointerUp = (e: PointerEvent) => {
      if (!drag || e.pointerId !== pointerId) return;
      const s = store();
      const finished = drag;
      drag = null;
      pointerId = null;
      if (el.hasPointerCapture(e.pointerId)) el.releasePointerCapture(e.pointerId);

      switch (finished.kind) {
        case "background":
          // Simple clic sur le fond : tout est désélectionné
          if (!finished.moved) s.escape();
          s.endGesture();
          return;
        case "move": {
          const { x: dx, y: dy } = finished.delta;
          if (finished.moved && finished.origins && (dx !== 0 || dy !== 0)) {
            // L'aperçu reste affiché jusqu'à l'arrivée de la nouvelle scène (pas de saut en arrière)
            void s.edit({ type: "move", ids: [...s.selection], dx, dy }).then(() => store().endGesture());
            return;
          }
          if (!finished.moved && finished.selectOnly) s.select([finished.id]);
          s.endGesture();
          return;
        }
        case "resize": {
          const f = finished.result;
          if (f) {
            void s
              .edit({ type: "resize", id: finished.id, frame: [[f.x, f.y], [f.width, f.height]] })
              .then(() => store().endGesture());
          } else s.endGesture();
          return;
        }
        case "connect": {
          const { target, targetSide } = s.gesture;
          if (finished.moved && target) {
            const { direction, style, color } = s.linkDefaults;
            // Sur un point d'accroche : côtés choisis à la main ; sur la carte : Nuvora les calcule
            const fromSide = targetSide ? finished.fromSide : null;
            void s.edit({ type: "connect", from: finished.from, to: target, direction, style, color, fromSide, toSide: targetSide });
          }
          s.endGesture();
          return;
        }
      }
    };

    /** Cadres des éléments visibles à l'écran, sauf ceux donnés : les voisins des repères d'alignement */
    const neighbours = (index: SceneIndex, excluded: Set<Id>): Box[] => {
      const s = store();
      const view = visibleWorld(s.viewport, s.viewSize);
      return [...index.byId.values()].flatMap((i) => {
        const f = box(i.frame);
        return i.kind !== "highlight" && !excluded.has(i.id) && intersects(f, view) ? [f] : [];
      });
    };

    /** Élément survolé : ses poignées « + » apparaissent (les poignées elles-mêmes gardent le survol) */
    const updateHover = (e: PointerEvent) => {
      const s = store();
      // Pendant un glisser depuis la barre latérale (conteneur), pas de poignées sous le pointeur
      if (s.spacePanning || s.handMode || document.body.classList.contains("library-dragging")) return s.setHovered(null);
      const target = e.target as Element | null;
      const holder = target?.closest?.("[data-hover-id], [data-item-id]");
      s.setHovered(holder?.getAttribute("data-hover-id") ?? holder?.getAttribute("data-item-id") ?? null);
    };
    const onLeave = () => {
      if (!drag) store().setHovered(null);
    };

    // Clic droit : menu de l'élément ou du lien (sans capture du pointeur, la cible est la bonne)
    const onContextMenu = (e: MouseEvent) => {
      e.preventDefault();
      const s = store();
      if (!s.scene) return;
      const target = e.target as Element;
      if (target.closest("[data-interactive]") && !target.closest("[data-item-id]")) return;
      const link = target.closest("[data-link-id]");
      if (link) {
        const id = link.getAttribute("data-link-id")!;
        s.selectLink(id);
        s.openMenu({ x: e.clientX, y: e.clientY, kind: "link", id });
        return;
      }
      const item = target.closest("[data-item-id], [data-hover-id], [data-resize]");
      const id = item?.getAttribute("data-item-id") ?? item?.getAttribute("data-hover-id") ?? item?.getAttribute("data-id");
      if (id) s.openMenu({ x: e.clientX, y: e.clientY, kind: "item", id });
    };

    el.addEventListener("pointerdown", onPointerDown);
    el.addEventListener("contextmenu", onContextMenu);
    el.addEventListener("pointermove", onPointerMove);
    el.addEventListener("pointerup", onPointerUp);
    el.addEventListener("pointercancel", onPointerUp);
    el.addEventListener("pointerleave", onLeave);
    return () => {
      el.removeEventListener("pointerdown", onPointerDown);
      el.removeEventListener("contextmenu", onContextMenu);
      el.removeEventListener("pointermove", onPointerMove);
      el.removeEventListener("pointerup", onPointerUp);
      el.removeEventListener("pointercancel", onPointerUp);
      el.removeEventListener("pointerleave", onLeave);
    };
  }, [surface]);
}
