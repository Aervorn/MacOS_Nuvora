import { create } from "zustand";
import { ipc } from "../../lib/ipc";
import type { CanvasScene } from "../../bindings/CanvasScene";
import type { Id } from "../../bindings/Id";
import type { OpenedSession } from "../../bindings/OpenedSession";
import type { Viewport } from "../../bindings/Viewport";
import { box, centeredOn, fitting, zoomed, type Point, type Size } from "./geometry";

// État du canvas ouvert, côté page (partie « vue » de `CanvasStore.swift`).
// Le document reste dans Rust : la page garde la scène à dessiner, la position de la vue et l'état des
// gestes. La vue est enregistrée 600 ms après le dernier mouvement (comme l'enregistrement continu de la
// version Swift ; les autres modes arrivent à l'étape 4), et tout de suite avant de changer de canvas.

const SAVE_DELAY = 600;
/** Après le dernier mouvement, le calque redevient net (voir `.world.moving` dans canvas.css) */
const SETTLE_DELAY = 150;

const DEFAULT_VIEWPORT: Viewport = { offsetX: 0, offsetY: 0, zoom: 1 };

interface CanvasState {
  id: Id | null;
  scene: CanvasScene | null;
  viewport: Viewport;
  /** Taille de la zone du canvas à l'écran */
  viewSize: Size;
  /** Canvas jamais ouvert : cadrer tout le contenu dès que la taille de la vue est connue */
  needsFit: boolean;
  /** Mode main (H) : glisser n'importe où fait défiler */
  handMode: boolean;
  /** Espace enfoncée : glisser fait défiler */
  spacePanning: boolean;
  /** La vue bouge (défilement, zoom) : le calque est rendu en bitmap pendant ce temps */
  moving: boolean;
  /** Dernier échec d'enregistrement de la vue */
  saveError: string | null;

  open: (opened: OpenedSession) => void;
  clear: () => void;
  setViewSize: (size: Size) => void;
  setViewport: (viewport: Viewport) => void;
  pan: (dx: number, dy: number) => void;
  setZoom: (zoom: number, anchor?: Point) => void;
  centerOn: (point: Point) => void;
  zoomIn: () => void;
  zoomOut: () => void;
  zoomToActualSize: () => void;
  fitAll: () => void;
  setHandMode: (on: boolean) => void;
  setSpacePanning: (on: boolean) => void;
  /** Enregistre tout de suite la vue si elle a changé (avant de changer de canvas, à la fermeture) */
  flush: () => Promise<void>;
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
let settleTimer: ReturnType<typeof setTimeout> | undefined;
/** La vue a changé depuis le dernier enregistrement */
let viewDirty = false;

export const useCanvasStore = create<CanvasState>((set, get) => {
  const save = async () => {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    const { id, viewport } = get();
    if (!id || !viewDirty) return;
    viewDirty = false;
    try {
      await ipc.canvasSaveView(id, viewport);
      set({ saveError: null });
    } catch (e) {
      // Canvas supprimé ou fermé entre-temps : rien à faire de plus
      set({ saveError: String(e) });
    }
  };

  /** Toute nouvelle position de la vue passe par ici */
  const moveTo = (viewport: Viewport) => {
    set({ viewport, moving: true });
    viewDirty = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void save(), SAVE_DELAY);
    clearTimeout(settleTimer);
    settleTimer = setTimeout(() => set({ moving: false }), SETTLE_DELAY);
  };

  const center = (): Point => {
    const { width, height } = get().viewSize;
    return { x: width / 2, y: height / 2 };
  };

  return {
    id: null,
    scene: null,
    viewport: DEFAULT_VIEWPORT,
    viewSize: { width: 0, height: 0 },
    needsFit: false,
    handMode: false,
    spacePanning: false,
    moving: false,
    saveError: null,

    open: (opened) => {
      clearTimeout(saveTimer);
      viewDirty = false;
      set({
        id: opened.entry.id,
        scene: opened.scene,
        viewport: opened.viewport ?? DEFAULT_VIEWPORT,
        needsFit: !opened.viewport,
        spacePanning: false,
        saveError: null,
      });
      if (!opened.viewport) get().fitAll();
    },

    clear: () => {
      clearTimeout(saveTimer);
      viewDirty = false;
      set({ id: null, scene: null, needsFit: false });
    },

    setViewSize: (size) => {
      set({ viewSize: size });
      if (get().needsFit) get().fitAll();
    },

    setViewport: moveTo,

    pan: (dx, dy) => {
      if (dx === 0 && dy === 0) return;
      const v = get().viewport;
      moveTo({ ...v, offsetX: v.offsetX + dx, offsetY: v.offsetY + dy });
    },

    setZoom: (zoom, anchor) => moveTo(zoomed(get().viewport, zoom, anchor ?? center())),

    centerOn: (point) => moveTo(centeredOn(get().viewport, point, get().viewSize)),

    zoomIn: () => get().setZoom(get().viewport.zoom * 1.25),
    zoomOut: () => get().setZoom(get().viewport.zoom / 1.25),
    zoomToActualSize: () => get().setZoom(1),

    /** Tout afficher (la sélection arrive à l'étape 3b) */
    fitAll: () => {
      const { viewSize, scene } = get();
      if (viewSize.width <= 0 || viewSize.height <= 0) {
        set({ needsFit: true });
        return;
      }
      set({ needsFit: false });
      if (!scene?.bounds) {
        moveTo({ offsetX: viewSize.width / 2, offsetY: viewSize.height / 2, zoom: 1 });
        return;
      }
      moveTo(fitting(box(scene.bounds), viewSize));
    },

    setHandMode: (on) => set({ handMode: on }),
    setSpacePanning: (on) => set({ spacePanning: on }),

    flush: save,
  };
});

/** Petite forme lisible du zoom : « 125 % » */
export const zoomLabel = (zoom: number) => `${Math.round(zoom * 100)} %`;
