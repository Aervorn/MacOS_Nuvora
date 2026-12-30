import { create } from "zustand";
import i18n from "../../i18n";
import { ipc, type Edited } from "../../lib/ipc";
import type { CanvasEdit } from "../../bindings/CanvasEdit";
import type { CanvasScene } from "../../bindings/CanvasScene";
import type { HistoryState } from "../../bindings/HistoryState";
import type { Id } from "../../bindings/Id";
import type { ItemColor } from "../../bindings/ItemColor";
import type { LinkDirection } from "../../bindings/LinkDirection";
import type { LinkSide } from "../../bindings/LinkSide";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { OpenedSession } from "../../bindings/OpenedSession";
import type { TextSize } from "../../bindings/TextSize";
import type { Viewport } from "../../bindings/Viewport";
import { GRID_STEP, box, centeredOn, fitting, toWorld, union, zoomed, type Box, type Point, type Size } from "./geometry";
import { snapped } from "./sceneIndex";
import { NO_GUIDES, type Guides } from "./guides";
import { indexScene } from "./sceneIndex";
import { updateSettings, useSettingsStore } from "../../app/settings";
import type { Settings } from "../../bindings/Settings";
import { errorText } from "../../app/errors";

// État du canvas ouvert, côté page (`CanvasStore.swift` sans le document) : la scène à dessiner, la vue,
// la sélection et le geste en cours. Le document reste dans Rust : un geste s'anime ici (`gesture`), puis
// sa fin part à Rust (`edit`), qui renvoie la nouvelle scène.
//
// Enregistrement (`scheduleSave` en Swift), selon le réglage :
// - en continu : 600 ms après le dernier mouvement de la vue ou la dernière modification ;
// - toutes les N minutes : à partir de la première modification ;
// - désactivé : seulement avec ⌘S.
// Dans tous les cas, tout de suite avant de changer de canvas et à la fermeture de la fenêtre.

const SAVE_DELAY = 600;

/** Réglage d'enregistrement automatique : 0 en continu, N minutes, -1 désactivé (`Prefs.autosave`) */
export type AutosaveMode = number;
export const AUTOSAVE_CONTINUOUS = 0;
export const AUTOSAVE_OFF = -1;
export const AUTOSAVE_CHOICES: AutosaveMode[] = [AUTOSAVE_CONTINUOUS, 1, 2, 5, 10, 15, 30, AUTOSAVE_OFF];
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
  /** Repères d'alignement du déplacement ou du redimensionnement en cours */
  guides: Guides;
}

const NO_GESTURE: Gesture = { frames: null, dropContainer: null, pending: null, target: null, targetSide: null, marquee: null, guides: NO_GUIDES };

/** Texte en cours de modification (`editingID` / `fullEditorID` en Swift) */
export interface Editing {
  id: Id;
  /** Dans la carte, titre d'un conteneur, ou éditeur complet (fenêtre flottante) */
  mode: "card" | "title" | "full";
  /** Note qui vient d'être créée : laissée vide, elle disparaît */
  isNew: boolean;
  /** Toute la saisie ne fait qu'une entrée d'historique */
  group: string;
}

/** Taille d'une nouvelle note (Swift : 240 × 160) */
export const NEW_NOTE_SIZE = { width: 240, height: 160 };
/** Nouveau texte libre : sa largeur ; la hauteur suit le texte */
export const NEW_TEXT_SIZE = { width: 280, height: 30 };
/** Nouvel émoji (carré) */
export const NEW_EMOJI_SIZE = 72;
/** Nouveau surligneur : de quoi couvrir quelques mots */
export const NEW_HIGHLIGHT_SIZE = { width: 200, height: 28 };
/** Corps du texte libre selon sa taille (comme `TextSize::points` en Rust) */
export const TEXT_SIZE_POINTS: Record<TextSize, number> = { small: 13, medium: 17, large: 26, huge: 40 };
/** Délai avant d'envoyer la saisie à Rust (enregistrement, rendu sur la carte) */
const TEXT_DELAY = 400;

/** Type des prochains liens, choisi dans la barre d'outils (défauts de la version Swift) */
export interface LinkDefaults {
  direction: LinkDirection;
  style: LinkStyle;
  color: ItemColor;
}

const DEFAULT_LINK: LinkDefaults = { direction: "forward", style: "solid", color: "plain" };

/** Menu contextuel ouvert sur le canvas : un élément ou un lien */
export interface CanvasMenu {
  x: number;
  y: number;
  kind: "item" | "link";
  id: Id;
}


/** Taille d'un nouveau conteneur (Swift : 480 × 320) */
export const NEW_CONTAINER_SIZE = { width: 480, height: 320 };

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
  /** Le contenu a changé depuis le dernier enregistrement (voyant orange) */
  unsaved: boolean;
  /** Heure du dernier enregistrement réussi */
  lastSaved: number | null;
  autosave: AutosaveMode;
  /** Ce que ⌘Z annulerait et ⇧⌘Z rétablirait */
  history: HistoryState;
  editing: Editing | null;
  /** Texte en cours de saisie (envoyé à Rust peu après chaque frappe) */
  draft: string;
  menu: CanvasMenu | null;
  /** Panneau de détails à droite du canvas (gardé d'une fois sur l'autre, fermé par défaut comme en Swift) */
  showInspector: boolean;
  /** Lien dont on modifie le libellé (fenêtre « Libellé du lien ») */
  labelEditing: Id | null;
  /** Image, vidéo ou PDF montré en grand par-dessus le canvas (aperçu rapide) */
  viewing: Id | null;
  /** Fichier qu'on renomme (fenêtre « Renommer ») */
  renamingFile: Id | null;

  selection: ReadonlySet<Id>;
  selectedLink: Id | null;
  /** Élément survolé (poignées de lien) */
  hovered: Id | null;
  gesture: Gesture;
  /** Magnétisme de la grille (réglage « Aligner les éléments sur la grille », désactivé par défaut) */
  snapToGrid: boolean;
  /** Repères d'alignement sur les éléments voisins (réglage, activé par défaut ; sans effet avec la grille) */
  alignmentGuides: boolean;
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

  /** Envoie une modification à Rust et affiche la nouvelle scène ; même `group` : une entrée d'historique */
  edit: (edit: CanvasEdit, group?: string) => Promise<void>;
  undo: () => Promise<void>;
  redo: () => Promise<void>;
  setAutosave: (mode: AutosaveMode) => void;
  /** Flèches du clavier : décale la sélection d'un point (dix avec Maj) */
  nudge: (dx: number, dy: number) => void;
  /** Suppr : le lien sélectionné, sinon les éléments sélectionnés */
  deleteSelection: () => void;

  /** Modifie le texte d'une note (dans la carte ou l'éditeur complet) ou le titre d'un conteneur */
  beginEditing: (id: Id, mode?: Editing["mode"], options?: { isNew?: boolean; group?: string }) => void;
  setDraft: (text: string) => void;
  /** Fin de la saisie : envoyée à Rust ; une note neuve laissée vide disparaît */
  endEditing: () => Promise<void>;
  /** Envoie tout de suite la saisie en cours, sans la terminer (arrière-plan, ⌘S) */
  syncText: () => Promise<void>;
  /** Nouvelle note, prête à écrire : au point donné (canvas), sinon au centre de la vue, décalée à chaque fois ;
      `full` : ouverte dans l'éditeur complet */
  addNote: (at?: Point, mode?: "card" | "full", text?: string) => Promise<void>;
  /** Nouveau texte libre, sans carte, prêt à écrire : au point donné, sinon au centre de la vue */
  addText: (at?: Point) => Promise<void>;
  /** Nouvel émoji, sans carte : au point donné, sinon au centre de la vue */
  addEmoji: (emoji: string, at?: Point) => Promise<void>;
  /** Nouveau surligneur : au point donné, sinon au centre de la vue */
  addHighlight: (at?: Point) => Promise<void>;
  setTextSize: (ids: Id[], size: TextSize) => void;
  /** Point où poser ce qui arrive sans position (centre de la vue, décalé de 24 points à chaque fois) */
  nextCenter: () => Point;
  /** Affiche la scène renvoyée par Rust après une modification faite par une commande (import de fichiers…) */
  receiveEdited: (result: Edited) => void;
  setViewing: (id: Id | null) => void;
  setRenamingFile: (id: Id | null) => void;
  /** Double-clic sur un élément (`activate`) */
  activate: (id: Id) => void;
  toggleTask: (id: Id, line: number) => void;
  /** Hauteur mesurée d'une note : elle s'agrandit pour montrer tout son texte (hors historique) */
  noteMeasured: (id: Id, height: number) => void;

  /** Éléments visés par une action du menu : la sélection si l'élément en fait partie, sinon lui seul */
  targets: (id: Id) => Id[];
  openMenu: (menu: CanvasMenu) => void;
  closeMenu: () => void;
  /** Change le type des prochains liens, et celui du lien sélectionné */
  setLinkDefaults: (patch: Partial<LinkDefaults>) => void;
  duplicate: (ids?: Id[]) => void;
  /** ⌘G : range les éléments dans un nouveau conteneur */
  group: (ids?: Id[]) => void;
  /** ⇧⌘G : supprime les conteneurs en gardant leur contenu */
  ungroup: (ids?: Id[]) => void;
  /** ⌘L : relie les deux éléments sélectionnés, de gauche à droite */
  connectSelection: () => void;
  bringToFront: (ids?: Id[]) => void;
  sendToBack: (ids?: Id[]) => void;
  setColor: (ids: Id[], color: ItemColor) => void;
  /** Nouveau conteneur ; sans point donné et avec une sélection, la groupe (⌥⌘5) */
  addContainer: (at?: Point) => Promise<void>;
  updateLink: (id: Id, patch: { direction?: LinkDirection; style?: LinkStyle; color?: ItemColor; label?: string }) => void;
  reverseLink: (id: Id) => void;
  /** Côtés du lien rendus à Nuvora (« Ancrage automatique ») */
  autoAnchor: (id: Id) => void;
  editLinkLabel: (id: Id | null) => void;
  detachShared: (id: Id) => void;
  toggleInspector: () => void;
  /** Sélectionne un élément et centre la vue dessus, sans changer le zoom (`reveal`) */
  reveal: (id: Id, frame: Box) => void;
  /** Sélectionne un élément et cadre la vue dessus (`focus`) ; plus tard si la vue n'est pas encore là */
  focus: (id: Id) => void;
  /** Ajoute un conteneur d'un canvas de la bibliothèque (`insertContainer`) : au point donné (canvas), sinon
      au centre de la vue, décalé à chaque fois. Le même canvas : synchronisé, le conteneur est montré ;
      copie, il est dupliqué */
  insertContainer: (source: { canvasID: Id; id: Id }, linked: boolean, at?: Point) => Promise<void>;

  /** Enregistre tout de suite si la vue ou le contenu ont changé (⌘S, changement de canvas, fermeture) */
  flush: () => Promise<void>;
  /** Avant de quitter ce canvas : saisie et note vocale en cours terminées, puis tout est enregistré */
  leave: () => Promise<void>;
  /** Passage à l'arrière-plan : enregistre, sauf si l'enregistrement automatique est désactivé */
  flushIfAutosaving: () => Promise<void>;
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
/** Aperçu d'un fichier au double-clic (fourni par `media/mediaActions.ts`, qui dépend de ce store) */
let onActivateFile: (id: Id) => void = () => undefined;
export const setOnActivateFile = (f: (id: Id) => void) => {
  onActivateFile = f;
};
/** Double-clic sur un lien web (ouvert par `links/linkActions.ts`) */
let onActivateLink: (id: Id) => void = () => undefined;
export const setOnActivateLink = (f: (id: Id) => void) => {
  onActivateLink = f;
};
/** Double-clic sur un émoji (sélecteur ouvert par `emoji/emojiActions.ts`, pour le remplacer) */
let onActivateEmoji: (id: Id) => void = () => undefined;
export const setOnActivateEmoji = (f: (id: Id) => void) => {
  onActivateEmoji = f;
};
/** Double-clic sur une note vocale (lue par `voice/voiceActions.ts`) */
let onActivateVoice: (id: Id) => void = () => undefined;
export const setOnActivateVoice = (f: (id: Id) => void) => {
  onActivateVoice = f;
};
/** Avant de quitter le canvas : la note vocale en cours d'enregistrement y est gardée (`voice/voiceActions.ts`).
    Rejette si elle n'a pas pu l'être ; le prochain appel réessaie. */
let beforeLeave: () => Promise<void> = () => Promise.resolve();
export const setBeforeLeave = (f: () => Promise<void>) => {
  beforeLeave = f;
};
let textTimer: ReturnType<typeof setTimeout> | undefined;
/** Dernier texte envoyé à Rust pour la note en cours */
let sentText = "";
let groupCounter = 0;
/** Décalage des nouvelles notes posées au centre (8 positions, 24 points) */
let cascade = 0;
/** Les modifications de texte partent dans l'ordre */
let textChain: Promise<void> = Promise.resolve();
/** Hauteurs mesurées en attente d'envoi (un seul envoi pour toutes les notes d'une image) */
const pendingHeights = new Map<Id, number>();
let fitTimer: ReturnType<typeof setTimeout> | undefined;
/** Numéro de la dernière modification du contenu : le voyant ne repasse au vert que si rien n'a changé
    pendant l'enregistrement */
let editCounter = 0;
let settleTimer: ReturnType<typeof setTimeout> | undefined;
/** La vue ou le contenu ont changé depuis le dernier enregistrement */
let needsSave = false;
/** Dernier enregistrement parti ; ne rejette jamais (l'échec va dans `saveError`) */
let saving: Promise<void> = Promise.resolve();
/** Le contenu a changé : la bibliothèque (date, nombre de cartes) est à relire après l'enregistrement */
let contentSaved = false;

/** Appelé après l'enregistrement d'un contenu modifié (la barre latérale relit la bibliothèque) */
let onContentSaved: () => void = () => undefined;
export const setOnContentSaved = (f: () => void) => {
  onContentSaved = f;
};

export const useCanvasStore = create<CanvasState>((set, get) => {
  const saveNow = async () => {
    clearTimeout(saveTimer);
    saveTimer = undefined;
    const { id, viewport } = get();
    if (!id || !needsSave) return;
    needsSave = false;
    const refresh = contentSaved;
    contentSaved = false;
    const counter = editCounter;
    try {
      await ipc.canvasSave(id, viewport);
      if (get().id !== id) return;
      set({ saveError: null, lastSaved: Date.now(), ...(counter === editCounter ? { unsaved: false } : {}) });
      if (refresh) onContentSaved();
    } catch (e) {
      // Canvas supprimé ou fermé entre-temps : rien à faire de plus
      if (get().id !== id) return;
      // Reste à enregistrer : ⌘S, la prochaine modification ou le changement de canvas réessaieront
      needsSave = true;
      contentSaved ||= refresh;
      set({ saveError: errorText(e) });
    }
  };

  /** Un seul enregistrement à la fois : celui qui est déjà parti est attendu (son échec aussi) avant de conclure
      que tout est enregistré */
  const save = () => (saving = saving.then(saveNow));

  /** Programme l'enregistrement selon le réglage ; `content` : le contenu a changé (pas seulement la vue) */
  const scheduleSave = (content = false) => {
    needsSave = true;
    if (content) {
      contentSaved = true;
      editCounter += 1;
      if (!get().unsaved) set({ unsaved: true });
    }
    const mode = get().autosave;
    if (mode === AUTOSAVE_OFF) {
      clearTimeout(saveTimer);
      saveTimer = undefined;
    } else if (mode === AUTOSAVE_CONTINUOUS) {
      clearTimeout(saveTimer);
      saveTimer = setTimeout(() => void save(), SAVE_DELAY);
    } else if (!saveTimer) {
      // Toutes les N minutes : un seul enregistrement programmé, à partir de la première modification
      saveTimer = setTimeout(() => void save(), mode * 60_000);
    }
  };

  /** Envoie la saisie en cours (sans terminer la modification) */
  const sendText = (editing: Editing) => {
    textChain = textChain.then(async () => {
      if (get().editing?.id !== editing.id) return;
      const text = get().draft;
      if (text === sentText) return;
      sentText = text;
      await get().edit({ type: "setText", id: editing.id, text }, editing.group);
    });
  };

  /** Nouvelle scène venue de Rust (modification, annulation) : sélection nettoyée, enregistrement programmé */
  const receive = (id: Id, result: Edited) => {
    if (get().id !== id) return;
    const { scene, outcome, history } = result;
    // Ce qui a disparu (supprimé, masqué dans un conteneur réduit) n'est plus sélectionné
    const visible = indexScene(scene).byId;
    const current = get().selection;
    const kept = [...current].filter((s) => visible.has(s));
    const links = new Set(scene.connections.map((c) => c.link.id));
    const selectedLink = get().selectedLink;
    set({
      scene,
      history,
      selection: kept.length === current.size ? current : new Set(kept),
      selectedLink: selectedLink && links.has(selectedLink) ? selectedLink : null,
    });
    if (outcome.selectedLink) set({ selectedLink: outcome.selectedLink, selection: NO_SELECTION });
    // Copies, contenu d'un conteneur dégroupé, nouvel élément : sélectionnés
    if (outcome.select) set({ selection: new Set(outcome.select.filter((s) => visible.has(s))), selectedLink: null });
    else if (outcome.createdItem) set({ selection: new Set([outcome.createdItem]), selectedLink: null });
    if (outcome.changed) scheduleSave(true);
  };

  /** Envoie les hauteurs mesurées, un peu après la dernière. Pas pendant un geste : la carte retrouverait sa taille
      d'avant (comme `interaction == nil` en Swift) ; elles partent alors à la fin du geste. */
  const sendHeights = () => {
    clearTimeout(fitTimer);
    fitTimer = setTimeout(() => {
      if (get().gesture.frames) return;
      const heights = [...pendingHeights].map(([id, height]) => ({ id, height }));
      pendingHeights.clear();
      if (heights.length) void get().edit({ type: "fitNotes", heights });
    }, 80);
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
    unsaved: false,
    lastSaved: null,
    history: { undo: null, redo: null },
    editing: null,
    draft: "",
    menu: null,
    labelEditing: null,
    viewing: null,
    renamingFile: null,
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
    unsaved: false,
    lastSaved: null,
    autosave: AUTOSAVE_CONTINUOUS,
    history: { undo: null, redo: null },
    editing: null,
    draft: "",
    menu: null,
    labelEditing: null,
    viewing: null,
    renamingFile: null,
    showInspector: false,
    selection: NO_SELECTION,
    selectedLink: null,
    hovered: null,
    gesture: NO_GESTURE,
    snapToGrid: false,
    alignmentGuides: true,
    linkDefaults: DEFAULT_LINK,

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
      clearTimeout(textTimer);
      clearTimeout(fitTimer);
      pendingHeights.clear();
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
    endGesture: () => {
      set({ gesture: NO_GESTURE });
      // Hauteurs mesurées pendant le geste
      if (pendingHeights.size) sendHeights();
    },

    edit: async (edit, group) => {
      const id = get().id;
      if (!id) return;
      try {
        receive(id, await ipc.canvasEdit(id, edit, group));
      } catch (e) {
        set({ saveError: errorText(e) });
      }
    },

    undo: async () => {
      const id = get().id;
      if (!id || !get().history.undo) return;
      try {
        receive(id, await ipc.canvasUndo(id));
      } catch (e) {
        set({ saveError: errorText(e) });
      }
    },

    redo: async () => {
      const id = get().id;
      if (!id || !get().history.redo) return;
      try {
        receive(id, await ipc.canvasRedo(id));
      } catch (e) {
        set({ saveError: errorText(e) });
      }
    },

    setAutosave: (mode) => {
      updateSettings({ autosaveMinutes: mode });
      set({ autosave: mode });
      // Le nouveau réglage s'applique à ce qui attend d'être enregistré
      clearTimeout(saveTimer);
      saveTimer = undefined;
      if (needsSave) scheduleSave();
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

    beginEditing: (id, mode, options) => {
      const { scene, editing } = get();
      if (editing?.id === id && (!mode || editing.mode === mode)) return;
      if (editing) void get().endEditing();
      const item = scene ? indexScene(scene).byId.get(id) : undefined;
      if (!item || (item.kind !== "note" && item.kind !== "text" && item.kind !== "container")) return;
      const resolved = mode ?? (item.kind === "container" ? "title" : "card");
      if (resolved !== "title" && item.kind === "container") return;
      if (resolved === "title" && item.kind !== "container") return;
      groupCounter += 1;
      sentText = item.text;
      set({
        editing: { id, mode: resolved, isNew: options?.isNew ?? false, group: options?.group ?? `text-${id}-${groupCounter}` },
        draft: item.text,
        selection: new Set([id]),
        selectedLink: null,
      });
    },

    setDraft: (text) => {
      const editing = get().editing;
      if (!editing) return;
      set({ draft: text });
      clearTimeout(textTimer);
      textTimer = setTimeout(() => sendText(editing), TEXT_DELAY);
    },

    endEditing: async () => {
      const editing = get().editing;
      if (!editing) return;
      clearTimeout(textTimer);
      const text = get().draft;
      // Comparé maintenant : une autre saisie peut commencer avant l'envoi, et changer `sentText`
      const changed = text !== sentText;
      set({ editing: null, draft: "" });
      const id = get().id;
      if (!id) return;
      textChain = textChain.then(async () => {
        if (editing.isNew && text.trim() === "") {
          // Note neuve laissée vide : elle disparaît, et l'historique avec elle (même groupe que sa création)
          await get().edit({ type: "delete", ids: [editing.id] }, editing.group);
        } else if (changed) {
          await get().edit({ type: "setText", id: editing.id, text }, editing.group);
        }
        await ipc.canvasEndGroup(id).catch(() => undefined);
      });
      await textChain;
    },

    syncText: async () => {
      const editing = get().editing;
      if (!editing) return;
      clearTimeout(textTimer);
      sendText(editing);
      await textChain;
    },

    nextCenter: () => {
      cascade = (cascade + 1) % 8;
      const { viewport, viewSize } = get();
      const c = toWorld(viewport, { x: viewSize.width / 2, y: viewSize.height / 2 });
      return { x: c.x + cascade * 24, y: c.y + cascade * 24 };
    },
    receiveEdited: (result) => {
      const id = get().id;
      if (id) receive(id, result);
    },
    setViewing: (viewing) => set({ viewing }),
    setRenamingFile: (renamingFile) => set({ renamingFile }),

    addNote: async (at, mode = "card", text = "") => {
      await get().endEditing();
      const { viewport, viewSize, snapToGrid } = get();
      const { width, height } = NEW_NOTE_SIZE;
      let origin: Point;
      if (at) origin = { x: at.x - width / 2, y: at.y - height / 2 };
      else {
        cascade = (cascade + 1) % 8;
        const c = toWorld(viewport, { x: viewSize.width / 2, y: viewSize.height / 2 });
        origin = { x: c.x - width / 2 + cascade * 24, y: c.y - height / 2 + cascade * 24 };
      }
      if (snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
      const id = get().id;
      if (!id) return;
      groupCounter += 1;
      const group = `new-note-${groupCounter}`;
      try {
        const result = await ipc.canvasEdit(id, { type: "addNote", frame: [[origin.x, origin.y], [width, height]], text }, group);
        receive(id, result);
        const created = result.outcome.createdItem;
        // Note collée (texte déjà là) : rien à saisir ; sinon, prête à écrire
        if (created && !text) get().beginEditing(created, mode, { isNew: true, group });
      } catch (e) {
        set({ saveError: errorText(e) });
      }
    },

    addText: async (at) => {
      await get().endEditing();
      const { width, height } = NEW_TEXT_SIZE;
      const center = at ?? get().nextCenter();
      let origin = { x: center.x - width / 2, y: center.y - height / 2 };
      if (get().snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
      const id = get().id;
      if (!id) return;
      groupCounter += 1;
      const group = `new-text-${groupCounter}`;
      try {
        const result = await ipc.canvasEdit(id, { type: "addText", frame: [[origin.x, origin.y], [width, height]], text: "", size: null }, group);
        receive(id, result);
        const created = result.outcome.createdItem;
        if (created) get().beginEditing(created, "card", { isNew: true, group });
      } catch (e) {
        set({ saveError: errorText(e) });
      }
    },

    addEmoji: async (emoji, at) => {
      await get().endEditing();
      const side = NEW_EMOJI_SIZE;
      const center = at ?? get().nextCenter();
      let origin = { x: center.x - side / 2, y: center.y - side / 2 };
      if (get().snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
      await get().edit({ type: "addEmoji", frame: [[origin.x, origin.y], [side, side]], emoji });
    },

    addHighlight: async (at) => {
      await get().endEditing();
      const { width, height } = NEW_HIGHLIGHT_SIZE;
      const center = at ?? get().nextCenter();
      let origin = { x: center.x - width / 2, y: center.y - height / 2 };
      if (get().snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
      await get().edit({ type: "addHighlight", frame: [[origin.x, origin.y], [width, height]] });
    },

    setTextSize: (ids, size) => {
      if (ids.length) void get().edit({ type: "setTextSize", ids, size });
    },

    activate: (id) => {
      const item = get().scene ? indexScene(get().scene!).byId.get(id) : undefined;
      // Notes et conteneurs : saisie ; images, vidéos, documents : aperçu (`media/mediaActions.ts`) ; liens web :
      // ouverts dans le navigateur (`links/linkActions.ts`) ; notes vocales : lues (`voice/voiceActions.ts`).
      if (item?.kind === "note" || item?.kind === "text" || item?.kind === "container") get().beginEditing(id);
      else if (item?.kind === "emoji") onActivateEmoji(id);
      else if (item && ["image", "video", "document"].includes(item.kind)) onActivateFile(id);
      else if (item?.kind === "link") onActivateLink(id);
      else if (item?.kind === "voice") onActivateVoice(id);
    },

    toggleTask: (id, line) => {
      const editing = get().editing;
      textChain = textChain.then(async () => {
        // Saisie en cours dans cette note : son texte part d'abord, la case est cochée dans la même entrée
        if (editing?.id === id) {
          clearTimeout(textTimer);
          const text = get().draft;
          if (text !== sentText) {
            sentText = text;
            await get().edit({ type: "setText", id, text }, editing.group);
          }
        }
        await get().edit({ type: "toggleTask", id, line }, editing?.id === id ? editing.group : undefined);
        const now = get().editing;
        if (now?.id === id) {
          const item = indexScene(get().scene!).byId.get(id);
          if (item) {
            sentText = item.text;
            set({ draft: item.text });
          }
        }
      });
    },

    noteMeasured: (id, height) => {
      const item = get().scene ? indexScene(get().scene!).byId.get(id) : undefined;
      if (!item) return;
      // Une note ne fait que grandir ; un texte libre prend la hauteur de son texte, dans les deux sens
      const current = box(item.frame).height;
      if (item.kind === "note" ? height <= current + 0.5 : item.kind !== "text" || Math.abs(height - current) <= 0.5) return;
      pendingHeights.set(id, height);
      sendHeights();
    },

    targets: (id) => {
      const selection = get().selection;
      return selection.has(id) ? [...selection] : [id];
    },
    openMenu: (menu) => set({ menu }),
    closeMenu: () => set({ menu: null }),

    setLinkDefaults: (patch) => {
      const linkDefaults = { ...get().linkDefaults, ...patch };
      updateSettings({ linkDirection: linkDefaults.direction, linkStyle: linkDefaults.style, linkColor: linkDefaults.color });
      set({ linkDefaults });
      const selected = get().selectedLink;
      if (selected) get().updateLink(selected, patch);
    },

    duplicate: (ids) => {
      const list = ids ?? [...get().selection];
      if (list.length) void get().edit({ type: "duplicate", ids: list });
    },
    group: (ids) => {
      const list = ids ?? [...get().selection];
      if (list.length) void get().edit({ type: "group", ids: list, title: i18n.t("Conteneur") });
    },
    ungroup: (ids) => {
      const list = ids ?? [...get().selection];
      if (list.length) void get().edit({ type: "ungroup", ids: list });
    },
    connectSelection: () => {
      const { selection, scene, linkDefaults } = get();
      if (selection.size !== 2 || !scene) return;
      const index = indexScene(scene);
      const [from, to] = [...selection]
        .map((id) => index.byId.get(id)!)
        .sort((a, b) => a.frame[0][0] - b.frame[0][0])
        .map((i) => i.id);
      void get().edit({ type: "connect", from, to, ...linkDefaults, fromSide: null, toSide: null });
    },
    bringToFront: (ids) => {
      const list = ids ?? [...get().selection];
      if (list.length) void get().edit({ type: "bringToFront", ids: list });
    },
    sendToBack: (ids) => {
      const list = ids ?? [...get().selection];
      if (list.length) void get().edit({ type: "sendToBack", ids: list });
    },
    setColor: (ids, color) => void get().edit({ type: "setColor", ids, color }),

    addContainer: async (at) => {
      await get().endEditing();
      const { selection, viewport, viewSize, snapToGrid } = get();
      if (!at && selection.size) return get().group();
      const { width, height } = NEW_CONTAINER_SIZE;
      let origin: Point;
      if (at) origin = { x: at.x - width / 2, y: at.y - height / 2 };
      else {
        cascade = (cascade + 1) % 8;
        const c = toWorld(viewport, { x: viewSize.width / 2, y: viewSize.height / 2 });
        origin = { x: c.x - width / 2 + cascade * 24, y: c.y - height / 2 + cascade * 24 };
      }
      if (snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
      await get().edit({ type: "addContainer", frame: [[origin.x, origin.y], [width, height]], title: i18n.t("Conteneur") });
    },

    updateLink: (id, patch) =>
      void get().edit({
        type: "updateConnection",
        id,
        direction: patch.direction ?? null,
        style: patch.style ?? null,
        color: patch.color ?? null,
        label: patch.label ?? null,
      }),
    reverseLink: (id) => void get().edit({ type: "reverseConnection", id }),
    autoAnchor: (id) => void get().edit({ type: "setConnectionSides", id, fromSide: null, toSide: null }),
    editLinkLabel: (id) => set({ labelEditing: id }),
    detachShared: (id) => void get().edit({ type: "detachShared", id }),
    toggleInspector: () => {
      const showInspector = !get().showInspector;
      updateSettings({ showInspector });
      set({ showInspector });
    },
    focus: (id) => {
      void get().endEditing();
      set({ selection: new Set([id]), selectedLink: null });
      get().fitAll();
    },

    insertContainer: async (source, linked, at) => {
      await get().endEditing();
      const id = get().id;
      if (!id) return;
      if (source.canvasID === id) {
        if (linked) get().focus(source.id);
        else {
          set({ selection: new Set([source.id]), selectedLink: null });
          get().duplicate([source.id]);
        }
        return;
      }
      let point = at;
      if (!point) {
        cascade = (cascade + 1) % 8;
        const { viewport, viewSize } = get();
        const c = toWorld(viewport, { x: viewSize.width / 2, y: viewSize.height / 2 });
        point = { x: c.x + cascade * 24, y: c.y + cascade * 24 };
      }
      // Une erreur (canvas source illisible…) remonte à l'appelant, qui l'affiche en bandeau
      const result = await ipc.containerInsert(source.canvasID, source.id, id, linked, point);
      receive(id, result);
      // Comme en Swift : la vue cadre le conteneur ; déposé à un endroit précis, on reste où on est
      const shown = result.outcome.createdItem ?? result.outcome.select?.[0];
      if (shown && !at) get().focus(shown);
    },

    reveal: (id, frame) => {
      void get().endEditing();
      set({ selection: new Set([id]), selectedLink: null });
      get().centerOn({ x: frame.x + frame.width / 2, y: frame.y + frame.height / 2 });
    },

    flush: async () => {
      await get().syncText();
      await save();
    },
    leave: async () => {
      let lost: unknown = null;
      await beforeLeave().catch((e) => (lost = e));
      await get().endEditing();
      await get().flush();
      // Note vocale pas encore écrite dans le canvas : comme un enregistrement raté, on ne part pas sans elle
      if (lost !== null) set({ unsaved: true, saveError: errorText(lost) });
    },
    flushIfAutosaving: async () => {
      await get().syncText();
      if (get().autosave !== AUTOSAVE_OFF) await save();
    },
  };
});

/** Petite forme lisible du zoom, dans la langue de l'interface : « 125 % » (espace fine insécable), « 125% » */
export const zoomLabel = (zoom: number, language: string) =>
  new Intl.NumberFormat(language, { style: "percent", maximumFractionDigits: 0 }).format(zoom);

/** Réglages qui concernent le canvas (`settings.json`) : repris ici au lancement et à chaque changement,
 *  qu'il vienne des réglages ou de la barre d'outils du canvas */
function syncFromSettings(settings: Settings | null) {
  if (!settings) return;
  const canvas = useCanvasStore.getState();
  const link = canvas.linkDefaults;
  const patch: Partial<CanvasState> = {};
  if (canvas.showInspector !== settings.showInspector) patch.showInspector = settings.showInspector;
  if (canvas.snapToGrid !== settings.snapToGrid) patch.snapToGrid = settings.snapToGrid;
  if (canvas.alignmentGuides !== settings.alignmentGuides) patch.alignmentGuides = settings.alignmentGuides;
  if (link.direction !== settings.linkDirection || link.style !== settings.linkStyle || link.color !== settings.linkColor)
    patch.linkDefaults = { direction: settings.linkDirection, style: settings.linkStyle, color: settings.linkColor };
  if (Object.keys(patch).length) useCanvasStore.setState(patch);
  // Par `setAutosave` : ce qui attend d'être enregistré suit le nouveau réglage
  if (canvas.autosave !== settings.autosaveMinutes) canvas.setAutosave(settings.autosaveMinutes);
}

useSettingsStore.subscribe((state) => syncFromSettings(state.settings));
syncFromSettings(useSettingsStore.getState().settings);
