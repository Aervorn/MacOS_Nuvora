import { create } from "zustand";
import i18n from "../i18n";
import { ipc, type LibraryLoaded } from "../lib/ipc";
import type { CanvasEntry } from "../bindings/CanvasEntry";
import type { ContainerRef } from "../bindings/ContainerRef";
import type { Id } from "../bindings/Id";
import type { Language } from "../bindings/Language";
import type { LibraryIndex } from "../bindings/LibraryIndex";
import type { OpenedSession } from "../bindings/OpenedSession";
import { setOnContentSaved, useCanvasStore } from "../features/canvas/canvasStore";

// État global de l'app (zustand, comme Octopus).
// Piège noté pour Octopus : un sélecteur ne doit jamais renvoyer un nouveau tableau ou objet à chaque appel
// (`useStore((s) => s.x ?? [])`), sinon la page boucle et la fenêtre reste noire. Utiliser les constantes
// `NO_…` ci-dessous.

export const NO_CONTAINERS: ContainerRef[] = [];

/** Dernier canvas ouvert (`library.lastCanvas` dans la version Swift). Les réglages arrivent à l'étape 5. */
const LAST_CANVAS_KEY = "library.lastCanvas";

function readLastCanvas(): string | null {
  try {
    return localStorage.getItem(LAST_CANVAS_KEY);
  } catch {
    return null;
  }
}

function writeLastCanvas(id: Id | null) {
  try {
    if (id) localStorage.setItem(LAST_CANVAS_KEY, id);
    else localStorage.removeItem(LAST_CANVAS_KEY);
  } catch {
    // Stockage indisponible : on oublie simplement le dernier canvas
  }
}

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

  query: string;
  results: CanvasEntry[] | null;
  containers: ContainerRef[];

  load: () => Promise<void>;
  refresh: () => Promise<void>;
  select: (id: Id | null) => Promise<void>;
  setQuery: (query: string) => Promise<void>;
  run: (action: () => Promise<unknown>) => Promise<void>;
  importSwift: (replace: boolean) => Promise<void>;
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
  query: "",
  results: null,
  containers: NO_CONTAINERS,

  load: async () => {
    try {
      const loaded = await ipc.libraryLoad(language());
      const { index, ...info } = loaded;
      const t = i18n.t.bind(i18n);
      const notices: string[] = [];
      if (loaded.report.setAside)
        notices.push(t("library.json ne se lisait pas : il a été mis de côté sous le nom {{name}}.", { name: loaded.report.setAside }));
      if (loaded.report.missingCanvases.length)
        notices.push(t("Canvas introuvables sur le disque, retirés de la liste : {{names}}", { names: loaded.report.missingCanvases.join(", ") }));
      set({ info, index, error: null, notice: notices.join(" ") || null });
      const last = readLastCanvas();
      const start = index.canvases.find((c) => c.id === last)?.id ?? index.canvases[0]?.id ?? null;
      await get().select(start);
    } catch (e) {
      set({ error: String(e) });
    }
  },

  refresh: async () => {
    const index = await ipc.libraryGet();
    const containers = await ipc.libraryContainers(get().selectedId);
    set({ index, containers });
    const { query } = get();
    if (query.trim()) set({ results: await ipc.librarySearch(query) });
  },

  select: async (id) => {
    const canvas = useCanvasStore.getState();
    // Le canvas qu'on quitte est enregistré (saisie en cours comprise) avant d'en ouvrir un autre
    await canvas.endEditing();
    await canvas.flush();
    canvas.clear();
    set({ selectedId: id, opened: null, openError: null });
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
        if (get().selectedId === id) set({ openError: String(e) });
      }
    } else {
      await ipc.canvasClose().catch(() => undefined);
    }
    await get().refresh();
  },

  setQuery: async (query) => {
    set({ query });
    set({ results: query.trim() ? await ipc.librarySearch(query) : null });
  },

  /** Lance une action sur la bibliothèque, puis relit la bibliothèque ; une erreur s'affiche en bandeau */
  run: async (action) => {
    try {
      await action();
      set({ error: null });
    } catch (e) {
      set({ error: String(e) });
    }
    await get().refresh();
  },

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
      set({ error: String(e) });
    }
  },

  dismiss: () => set({ error: null, notice: null }),
}));

// Contenu du canvas enregistré : nombre de cartes et date à jour dans la barre latérale
setOnContentSaved(() => void useAppStore.getState().refresh());
