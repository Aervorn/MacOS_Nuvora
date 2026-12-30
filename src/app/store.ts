import { create } from "zustand";
import { open } from "@tauri-apps/plugin-dialog";
import i18n from "../i18n";
import { ipc, type LibraryLoaded } from "../lib/ipc";
import type { ContainerRef } from "../bindings/ContainerRef";
import type { Id } from "../bindings/Id";
import type { Language } from "../bindings/Language";
import type { LibraryIndex } from "../bindings/LibraryIndex";
import type { OpenedSession } from "../bindings/OpenedSession";
import { setOnContentSaved, useCanvasStore } from "../features/canvas/canvasStore";
import { settingsNow, updateSettings } from "./settings";
import { errorText } from "./errors";

// État global de l'app (zustand, comme Octopus).
// Piège noté pour Octopus : un sélecteur ne doit jamais renvoyer un nouveau tableau ou objet à chaque appel
// (`useStore((s) => s.x ?? [])`), sinon la page boucle et la fenêtre reste noire. Utiliser les constantes
// `NO_…` ci-dessous.

export const NO_CONTAINERS: ContainerRef[] = [];

export type Renaming = { kind: "canvas" | "folder"; id: Id } | null;

/** Dernier canvas ouvert (`library.lastCanvas`), gardé dans les réglages */
const readLastCanvas = () => settingsNow().lastCanvas;
const writeLastCanvas = (id: Id | null) => updateSettings({ lastCanvas: id });

export const language = (): Language => (i18n.language.startsWith("fr") ? "fr" : "en");

interface AppState {
  info: Omit<LibraryLoaded, "index"> | null;
  index: LibraryIndex | null;
  /** Message d'erreur de la dernière action (affiché en bandeau) */
  error: string | null;
  /** Message d'information (import terminé, fichier mis de côté…) */
  notice: string | null;

  selectedId: Id | null;
  opened: OpenedSession | null;
  /** Le canvas sélectionné n'a pas pu être lu : il n'est pas ouvert, son fichier n'est jamais écrasé */
  openError: string | null;

  containers: ContainerRef[];
  /** Palette ⌘K ouverte */
  paletteOpen: boolean;
  /** Réglages affichés à la place du canvas (⌘,) */
  settingsOpen: boolean;
  /** Fenêtre « À propos de Nuvora » (menu de l'app) */
  aboutOpen: boolean;
  /** Vue chronologique (toutes les cartes par jour) affichée à la place du canvas (⌘Y) */
  timelineOpen: boolean;
  /** Canvas dont on choisit l'icône */
  iconPicker: Id | null;
  /** Ligne de la barre latérale en cours de renommage (nouveau canvas, nouveau dossier…) */
  renaming: Renaming;

  load: () => Promise<void>;
  refresh: () => Promise<void>;
  select: (id: Id | null) => Promise<void>;
  run: (action: () => Promise<unknown>) => Promise<void>;
  setPalette: (open: boolean) => void;
  setSettingsOpen: (open: boolean) => void;
  setAboutOpen: (open: boolean) => void;
  /** Revient au canvas ouvert (ferme réglages et chronologie) */
  showCanvas: () => void;
  setTimelineOpen: (open: boolean) => void;
  /** Ouvre le canvas d'une carte et cadre la vue dessus (vue chronologique, MCP) */
  revealCard: (canvasId: Id, id: Id) => Promise<void>;
  pickIcon: (id: Id | null) => void;
  setRenaming: (renaming: Renaming) => void;
  /** Nouveau canvas (ouvert, prêt à renommer) ; sans dossier donné, dans celui du canvas affiché */
  newCanvas: (folder?: Id | null) => Promise<void>;
  newFolder: (parent: Id | null) => Promise<void>;
  /** Ouvre le canvas d'un conteneur et cadre la vue dessus (`show`) */
  showContainer: (container: ContainerRef) => Promise<void>;
  /** Ajoute un conteneur au canvas ouvert : synchronisé ou copie indépendante, au point donné (canvas) */
  insertContainer: (container: ContainerRef, linked: boolean, at?: { x: number; y: number }) => Promise<void>;
  importSwift: (replace: boolean) => Promise<void>;
  /** Exporte un canvas (par défaut celui affiché) en dossier Markdown, dans un dossier choisi ; montré ensuite
      dans le Finder */
  exportMarkdown: (id?: Id) => Promise<void>;
  /** Envoie (ou copie) des éléments du canvas affiché dans un autre canvas */
  sendItems: (ids: Id[], target: Id, copy: boolean) => Promise<void>;
  /** Importe un dossier Markdown choisi comme nouveau canvas, puis l'ouvre */
  importMarkdown: (folder?: Id | null) => Promise<void>;
  dismiss: () => void;
}

export const useAppStore = create<AppState>((set, get) => ({
  info: null,
  index: null,
  error: null,
  notice: null,
  selectedId: null,
  opened: null,
  openError: null,
  containers: NO_CONTAINERS,
  paletteOpen: false,
  settingsOpen: false,
  aboutOpen: false,
  timelineOpen: false,
  iconPicker: null,
  renaming: null,

  load: async () => {
    try {
      const loaded = await ipc.libraryLoad(language());
      const { index: loadedIndex, ...info } = loaded;
      // Boîte de réception toujours affichée : créée vide au besoin
      const index = settingsNow().alwaysShowInbox ? await ipc.libraryEnsureInbox().catch(() => loadedIndex) : loadedIndex;
      const t = i18n.t.bind(i18n);
      const notices: string[] = [];
      if (loaded.report.setAside && loaded.report.rebuiltCanvases > 0)
        notices.push(
          t(
            "library.json ne se lisait pas : Nuvora a reconstruit ta bibliothèque à partir des canvas présents sur le disque (canvas retrouvés : {{found}}). Vérifie leurs noms et leurs dossiers. L'ancien fichier est gardé sous le nom {{name}}.",
            { found: loaded.report.rebuiltCanvases, name: loaded.report.setAside },
          ),
        );
      else if (loaded.report.setAside)
        notices.push(t("library.json ne se lisait pas : il a été mis de côté sous le nom {{name}}.", { name: loaded.report.setAside }));
      if (loaded.report.missingCanvases.length)
        notices.push(t("Canvas introuvables sur le disque, retirés de la liste : {{names}}", { names: loaded.report.missingCanvases.join(", ") }));
      set({ info, index, error: notices.join(" ") || null, notice: null });
      const last = readLastCanvas();
      const start = index.canvases.find((c) => c.id === last)?.id ?? index.canvases[0]?.id ?? null;
      await get().select(start);
    } catch (e) {
      set({ error: errorText(e) });
    }
  },

  refresh: async () => {
    const index = await ipc.libraryGet();
    const containers = await ipc.libraryContainers(get().selectedId);
    set({ index, containers });
  },

  select: async (id) => {
    const canvas = useCanvasStore.getState();
    // Déjà ouvert : on y revient (réglages, chronologie) sans le relire, ce qui viderait son historique ⌘Z
    if (id && canvas.id === id) return set({ settingsOpen: false, timelineOpen: false });
    // Le canvas qu'on quitte est enregistré (saisie et note vocale en cours comprises) avant d'en ouvrir un autre
    await canvas.leave();
    // Enregistrement impossible (disque plein…) : on reste, sinon ses modifications seraient perdues
    const { id: current, unsaved, saveError } = useCanvasStore.getState();
    if (unsaved && saveError && get().index?.canvases.some((c) => c.id === current))
      return set({ error: i18n.t("Ce canvas n'a pas pu être enregistré, il reste ouvert : {{error}}", { error: saveError }) });
    canvas.clear();
    // Choisir un canvas referme les réglages (comme en Swift)
    set({ selectedId: id, opened: null, openError: null, settingsOpen: false, timelineOpen: false });
    writeLastCanvas(id);
    if (id) {
      try {
        const opened = await ipc.canvasOpen(id);
        // Une autre sélection a pu arriver pendant la lecture
        if (get().selectedId === id) {
          useCanvasStore.getState().open(opened);
          set({ opened });
        }
      } catch (e) {
        if (get().selectedId === id) set({ openError: errorText(e) });
      }
    } else {
      await ipc.canvasClose().catch(() => undefined);
    }
    await get().refresh();
  },

  /** Lance une action sur la bibliothèque, puis relit la bibliothèque ; une erreur s'affiche en bandeau */
  run: async (action) => {
    try {
      await action();
      set({ error: null });
    } catch (e) {
      set({ error: errorText(e) });
    }
    await get().refresh();
  },

  setPalette: (paletteOpen) => set({ paletteOpen }),
  setSettingsOpen: (settingsOpen) => {
    // Le canvas laisse la place aux réglages : la saisie en cours est terminée (et enregistrée)
    if (settingsOpen) void useCanvasStore.getState().endEditing();
    set({ settingsOpen, paletteOpen: false });
  },
  setAboutOpen: (aboutOpen) => set({ aboutOpen }),
  showCanvas: () => set({ settingsOpen: false, timelineOpen: false }),
  setTimelineOpen: (timelineOpen) => {
    if (timelineOpen) void useCanvasStore.getState().endEditing();
    set({ timelineOpen, settingsOpen: false, paletteOpen: false });
  },
  revealCard: async (canvasId, id) => {
    set({ timelineOpen: false, settingsOpen: false });
    if (get().selectedId !== canvasId) await get().select(canvasId);
    const canvas = useCanvasStore.getState();
    if (canvas.id === canvasId) canvas.focus(id);
  },
  pickIcon: (iconPicker) => set({ iconPicker }),
  setRenaming: (renaming) => set({ renaming }),

  newCanvas: async (folder) => {
    const { index, selectedId } = get();
    const target = folder !== undefined ? folder : (index?.canvases.find((c) => c.id === selectedId)?.folderID ?? null);
    await get().run(async () => {
      const entry = await ipc.canvasCreate(null, target);
      await get().select(entry.id);
      set({ renaming: { kind: "canvas", id: entry.id } });
    });
  },

  newFolder: async (parent) =>
    get().run(async () => {
      const folder = await ipc.folderCreate(null, parent);
      set({ renaming: { kind: "folder", id: folder.id } });
    }),

  showContainer: async (container) => {
    if (get().selectedId !== container.canvasID) await get().select(container.canvasID);
    const canvas = useCanvasStore.getState();
    if (canvas.id === container.canvasID) canvas.focus(container.id);
  },

  insertContainer: (container, linked, at) =>
    get().run(() => useCanvasStore.getState().insertContainer(container, linked, at)),

  importSwift: async (replace) => {
    // Rust ferme le canvas ouvert pendant la copie : sa vue est enregistrée avant
    const canvas = useCanvasStore.getState();
    await canvas.endEditing();
    await canvas.flush();
    canvas.clear();
    try {
      const { report, library } = await ipc.swiftImport(replace, language());
      const { index, ...info } = library;
      set({
        info,
        index,
        error: null,
        notice: i18n.t("Import terminé : {{canvases}} canvas et {{folders}} dossiers copiés depuis la version Swift.", {
          canvases: report.canvasCount,
          folders: report.folderCount,
        }),
      });
      await get().select(index.canvases[0]?.id ?? null);
    } catch (e) {
      // La bibliothèque a été rouverte côté Rust même en cas d'échec : on la relit, puis on montre l'erreur
      await get().load();
      set({ error: errorText(e) });
    }
  },

  exportMarkdown: async (id) => {
    const target = id ?? get().selectedId;
    if (!target) return;
    const canvas = useCanvasStore.getState();
    if (canvas.id === target) {
      await canvas.endEditing();
      await canvas.flush();
    }
    const destination = await open({ directory: true, title: i18n.t("Exporter en Markdown dans…") });
    if (typeof destination !== "string") return;
    try {
      const folder = await ipc.canvasExportMarkdown(target, destination);
      set({ error: null, notice: i18n.t("Canvas exporté dans {{path}}", { path: folder }) });
      await ipc.revealPath(folder).catch(() => undefined);
    } catch (e) {
      set({ error: errorText(e) });
    }
  },

  sendItems: async (ids, target, copy) => {
    const canvas = useCanvasStore.getState();
    const source = canvas.id;
    if (!source || !ids.length) return;
    await canvas.endEditing();
    await canvas.flush();
    try {
      const count = await ipc.canvasSendItems(source, ids, target, copy);
      const name = get().index?.canvases.find((c) => c.id === target)?.name ?? "";
      const message = copy
        ? count === 1
          ? i18n.t("1 élément copié dans {{name}}", { name })
          : i18n.t("{{count}} éléments copiés dans {{name}}", { count, name })
        : count === 1
          ? i18n.t("1 élément envoyé dans {{name}}", { name })
          : i18n.t("{{count}} éléments envoyés dans {{name}}", { count, name });
      set({ error: null, notice: message });
    } catch (e) {
      set({ error: errorText(e) });
    }
    await get().refresh();
  },

  importMarkdown: async (folder) => {
    const source = await open({ directory: true, title: i18n.t("Dossier Markdown à importer") });
    if (typeof source !== "string") return;
    await get().run(async () => {
      const entry = await ipc.canvasImportMarkdown(source, folder ?? null);
      await get().select(entry.id);
    });
  },

  dismiss: () => set({ error: null, notice: null }),
}));

// Contenu du canvas enregistré : nombre de cartes et date à jour dans la barre latérale
setOnContentSaved(() => void useAppStore.getState().refresh());
