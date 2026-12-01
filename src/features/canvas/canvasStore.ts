import { create } from "zustand";
import { ipc } from "../../lib/ipc";
import type { CanvasEdit } from "../../bindings/CanvasEdit";
import type { CanvasScene } from "../../bindings/CanvasScene";
import type { Id } from "../../bindings/Id";
import type { ItemColor } from "../../bindings/ItemColor";
import type { LinkDirection } from "../../bindings/LinkDirection";
import type { LinkSide } from "../../bindings/LinkSide";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { OpenedSession } from "../../bindings/OpenedSession";
import type { Viewport } from "../../bindings/Viewport";
import { box, centeredOn, fitting, union, zoomed, type Box, type Point, type Size } from "./geometry";
import { indexScene } from "./sceneIndex";

// État du canvas ouvert, côté page (`CanvasStore.swift` sans le document) : la scène à dessiner, la vue,
// la sélection et le geste en cours. Le document reste dans Rust : un geste s'anime ici (`gesture`), puis
// sa fin part à Rust (`edit`), qui renvoie la nouvelle scène.
//
// Enregistrement : 600 ms après le dernier mouvement de la vue ou la dernière modification (comme
// l'enregistrement continu de la version Swift ; les autres modes arrivent à l'étape 4), et tout de suite
// avant de changer de canvas.

const SAVE_DELAY = 600;
/** Après le dernier mouvement, le calque redevient net (voir `.world.moving` dans canvas.css) */
const SETTLE_DELAY = 150;

const DEFAULT_VIEWPORT: Viewport = { offsetX: 0, offsetY: 0, zoom: 1 };
export const NO_SELECTION: ReadonlySet<Id> = new Set();

/** Geste en cours, dessiné par la page avant d'être envoyé à Rust */
export interface Gesture {
  /** Cadres provisoires des éléments déplacés ou redimensionnés (coordonnées du canvas) */
  frames: Map<Id, Box> | null;
  /** Conteneur où tomberait l'élément déplacé */
  dropContainer: Id | null;
  /** Lien en train d'être tiré : élément de départ, côté de la poignée « + », position du pointeur (canvas) */
  pending: { from: Id; fromSide: LinkSide; point: Point } | null;
  /** Élément visé par le lien en cours */
  target: Id | null;
  /** Point d'accroche visé sur l'élément d'arrivée : lien aux côtés choisis à la main (sinon automatique) */
  targetSide: LinkSide | null;
  /** Rectangle de sélection, en coordonnées de l'écran */
  marquee: Box | null;
}

const NO_GESTURE: Gesture = { frames: null, dropContainer: null, pending: null, target: null, targetSide: null, marquee: null };

/** Type des prochains liens (le choix dans la barre d'outils arrive à l'étape 5 ; défauts de la version Swift) */
export interface LinkDefaults {
  direction: LinkDirection;
  style: LinkStyle;
  color: ItemColor;
}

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
  /** Dernier échec d'enregistrement ou de modification */
  saveError: string | null;

  selection: ReadonlySet<Id>;
  selectedLink: Id | null;
  /** Élément survolé (poignées de lien) */
  hovered: Id | null;
  gesture: Gesture;
  /** Magnétisme de la grille (réglage de l'étape 5 ; désactivé par défaut, comme en Swift) */
  snapToGrid: boolean;
  linkDefaults: LinkDefaults;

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

  select: (ids: Iterable<Id>) => void;
  selectAll: () => void;
  selectLink: (id: Id | null) => void;
  /** Échap : désélectionne tout */
  escape: () => void;
  setHovered: (id: Id | null) => void;
  setGesture: (gesture: Partial<Gesture>) => void;
  endGesture: () => void;

  /** Envoie une modification à Rust et affiche la nouvelle scène */
  edit: (edit: CanvasEdit) => Promise<void>;
  /** Flèches du clavier : décale la sélection d'un point (dix avec Maj) */
  nudge: (dx: number, dy: number) => void;
  /** Suppr : le lien sélectionné, sinon les éléments sélectionnés */
  deleteSelection: () => void;

  /** Enregistre tout de suite si la vue ou le contenu ont changé (avant de changer de canvas, à la fermeture) */
  flush: () => Promise<void>;
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
let settleTimer: ReturnType<typeof setTimeout> | undefined;
/** La vue ou le contenu ont changé depuis le dernier enregistrement */
let needsSave = false;
/** Le contenu a changé : la bibliothèque (date, nombre de cartes) est à relire après l'enregistrement */
let contentSaved = false;

/** Appelé après l'enregistrement d'un contenu modifié (la barre latérale relit la bibliothèque) */
let onContentSaved: () => void = () => undefined;
export const setOnContentSaved = (f: () => void) => {
  onContentSaved = f;
};

export const useCanvasStore = create<CanvasState>((set, get) => {
  const save = async () => {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    const { id, viewport } = get();
    if (!id || !needsSave) return;
    needsSave = false;
    const refresh = contentSaved;
    contentSaved = false;
    try {
      await ipc.canvasSave(id, viewport);
      set({ saveError: null });
      if (refresh) onContentSaved();
    } catch (e) {
      // Canvas supprimé ou fermé entre-temps : rien à faire de plus
      set({ saveError: String(e) });
    }
  };

  const scheduleSave = () => {
    needsSave = true;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void save(), SAVE_DELAY);
  };

  /** Toute nouvelle position de la vue passe par ici */
  const moveTo = (viewport: Viewport) => {
    set({ viewport, moving: true });
    scheduleSave();
    clearTimeout(settleTimer);
    settleTimer = setTimeout(() => set({ moving: false }), SETTLE_DELAY);
  };

  const center = (): Point => {
    const { width, height } = get().viewSize;
    return { x: width / 2, y: height / 2 };
  };

  const reset = {
    selection: NO_SELECTION,
    selectedLink: null,
    hovered: null,
    gesture: NO_GESTURE,
    spacePanning: false,
    saveError: null,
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
    selection: NO_SELECTION,
    selectedLink: null,
    hovered: null,
    gesture: NO_GESTURE,
    snapToGrid: false,
    linkDefaults: { direction: "forward", style: "solid", color: "plain" },

    open: (opened) => {
      clearTimeout(saveTimer);
      needsSave = false;
      contentSaved = false;
      set({
        ...reset,
        id: opened.entry.id,
        scene: opened.scene,
        viewport: opened.viewport ?? DEFAULT_VIEWPORT,
        needsFit: !opened.viewport,
      });
      if (!opened.viewport) get().fitAll();
    },

    clear: () => {
      clearTimeout(saveTimer);
      needsSave = false;
      contentSaved = false;
      set({ ...reset, id: null, scene: null, needsFit: false });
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

    /** Tout afficher, ou la sélection s'il y en a une (`fitAll`) */
    fitAll: () => {
      const { viewSize, scene, selection } = get();
      if (viewSize.width <= 0 || viewSize.height <= 0) {
        set({ needsFit: true });
        return;
      }
      set({ needsFit: false });
      let target: Box | null = scene?.bounds ? box(scene.bounds) : null;
      if (scene && selection.size) {
        const index = indexScene(scene);
        const frames = [...selection].flatMap((id) => {
          const item = index.byId.get(id);
          return item ? [box(item.frame)] : [];
        });
        if (frames.length) target = frames.reduce(union);
      }
      if (!target) {
        moveTo({ offsetX: viewSize.width / 2, offsetY: viewSize.height / 2, zoom: 1 });
        return;
      }
      moveTo(fitting(target, viewSize));
    },

    setHandMode: (on) => set({ handMode: on }),
    setSpacePanning: (on) => set({ spacePanning: on }),

    select: (ids) => set({ selection: new Set(ids), selectedLink: null }),
    selectAll: () => {
      const scene = get().scene;
      if (scene) set({ selection: new Set(indexScene(scene).byId.keys()), selectedLink: null });
    },
    selectLink: (id) => set({ selectedLink: id, selection: NO_SELECTION }),
    escape: () => set({ selection: NO_SELECTION, selectedLink: null }),
    setHovered: (id) => {
      if (get().hovered !== id) set({ hovered: id });
    },
    setGesture: (gesture) => set({ gesture: { ...get().gesture, ...gesture } }),
    endGesture: () => set({ gesture: NO_GESTURE }),

    edit: async (edit) => {
      const id = get().id;
      if (!id) return;
      try {
        const { scene, outcome } = await ipc.canvasEdit(id, edit);
        if (get().id !== id) return;
        // Sélection nettoyée : ce qui a disparu (supprimé, masqué dans un conteneur réduit) n'y est plus
        const visible = indexScene(scene).byId;
        const current = get().selection;
        const kept = [...current].filter((s) => visible.has(s));
        const links = new Set(scene.connections.map((c) => c.link.id));
        const selectedLink = get().selectedLink;
        set({
          scene,
          selection: kept.length === current.size ? current : new Set(kept),
          selectedLink: selectedLink && links.has(selectedLink) ? selectedLink : null,
          saveError: null,
        });
        if (outcome.selectedLink) set({ selectedLink: outcome.selectedLink, selection: NO_SELECTION });
        if (outcome.changed) {
          contentSaved = true;
          scheduleSave();
        }
      } catch (e) {
        set({ saveError: String(e) });
      }
    },

    nudge: (dx, dy) => {
      const { selection } = get();
      if (selection.size) void get().edit({ type: "move", ids: [...selection], dx, dy });
    },

    deleteSelection: () => {
      const { selectedLink, selection } = get();
      if (selectedLink) void get().edit({ type: "deleteConnection", id: selectedLink });
      else if (selection.size) void get().edit({ type: "delete", ids: [...selection] });
    },

    flush: save,
  };
});

/** Petite forme lisible du zoom : « 125 % » */
export const zoomLabel = (zoom: number) => `${Math.round(zoom * 100)} %`;
