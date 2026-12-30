import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { getCurrentWindow } from "@tauri-apps/api/window";
import i18n from "../i18n";
import { ipc, type FileManagerInfo } from "../lib/ipc";
import type { Settings } from "../bindings/Settings";
import type { Theme } from "../bindings/Theme";

// Réglages de l'app (étape 5d, `Prefs` et `@AppStorage` de la version Swift). Ils sont gardés par Rust dans
// `settings.json` (repris de la version Swift au premier lancement) ; la page en garde une copie ici,
// l'envoie entière à Rust à chaque changement, et applique ce qui touche l'apparence (mode clair / sombre,
// thème, polices, langue).

/** Teinte de chaque thème (`AppTheme.accent`) ; `null` : la couleur d'accentuation de macOS */
export const THEME_ACCENTS: Record<Theme, string | null> = {
  system: null,
  aurora: "rgb(107 77 245)",
  ocean: "rgb(18 153 199)",
  forest: "rgb(51 158 107)",
  sunset: "rgb(237 120 46)",
  rose: "rgb(230 84 140)",
  graphite: "rgb(115 122 138)",
};

export const THEMES = Object.keys(THEME_ACCENTS) as Theme[];

/** Réglages par défaut (`Settings::default` en Rust), si `settings.json` ne peut pas être lu */
const DEFAULT_SETTINGS: Settings = {
  appearance: "system",
  theme: "system",
  language: "system",
  uiFont: "",
  canvasFont: "",
  fileManager: "auto",
  fileManagerPath: "",
  autosaveMinutes: 0,
  gridStyle: "dots",
  snapToGrid: false,
  alignmentGuides: true,
  showMinimap: true,
  linkDirection: "forward",
  linkStyle: "solid",
  linkColor: "plain",
  showInspector: false,
  showContainers: true,
  sidebarCollapsed: false,
  lastCanvas: null,
  autoTranscribe: true,
  transcriptionLocale: "system",
  fetchLinkPreviews: true,
  /** Ne sert plus qu'à la reprise par aervorn-ui (`previousAuto`, `updater.ts`), qui garde ensuite son propre choix */
  checkForUpdates: true,
  globalCapture: true,
  alwaysShowInbox: true,
  captureIdeaShortcut: "control+alt+super+KeyN",
  captureTabShortcut: "control+alt+super+KeyS",
  mcpEnabled: false,
  mcpToken: "",
};

/** Langue de l'interface : la langue choisie, sinon celle du Mac */
export const resolvedLanguage = (choice: Settings["language"]): "fr" | "en" =>
  choice === "fr" || choice === "en" ? choice : navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en";

/** Pile de polices CSS : la famille choisie, puis celle de macOS */
const fontStack = (family: string, fallback: string) => (family ? `"${family.replace(/"/g, "")}", ${fallback}` : fallback);

/** Applique ce qui se voit sans relancer l'app */
function applyAppearance(settings: Settings, previous: Settings | null) {
  const root = document.documentElement;
  root.dataset.appearance = settings.appearance;
  const accent = THEME_ACCENTS[settings.theme];
  if (accent) root.style.setProperty("--accent", accent);
  else root.style.removeProperty("--accent");
  root.style.setProperty("--font-ui", fontStack(settings.uiFont, "var(--font-system)"));
  root.style.setProperty("--font-canvas", fontStack(settings.canvasFont, "var(--font-system)"));

  if (!previous || previous.appearance !== settings.appearance) {
    // La fenêtre aussi (barre de titre, boutons rouge / jaune / vert) ; `null` : suit macOS
    const theme = settings.appearance === "system" ? null : settings.appearance;
    void getCurrentWindow().setTheme(theme).catch(() => undefined);
  }
  if (!previous || previous.language !== settings.language) {
    const language = resolvedLanguage(settings.language);
    if (i18n.language !== language) void i18n.changeLanguage(language);
    // Menus de macOS (`src-tauri/src/menu.rs`) dans la même langue
    void invoke("set_menu_language", { language }).catch(() => undefined);
    root.lang = language;
  }
}

interface SettingsState {
  settings: Settings | null;
  /** Les réglages viennent d'être repris de la version Swift (message au premier lancement) */
  importedFromSwift: boolean;
  /** Familles de polices installées (lues à la première ouverture des réglages) */
  fonts: string[] | null;
  /** App qui montre les fichiers (« Afficher dans le Finder » ou « Afficher dans Path Finder ») */
  fileManager: FileManagerInfo;

  /** Au lancement, avant d'afficher la page */
  load: () => Promise<void>;
  update: (patch: Partial<Settings>) => void;
  /** Réglages changés dans l'autre fenêtre (la capture suit la langue, le thème et les polices) */
  receive: (settings: Settings) => void;
  loadFonts: () => Promise<void>;
  refreshFileManager: () => Promise<void>;
}

/** Les changements partent dans l'ordre */
let saving: Promise<void> = Promise.resolve();

export const useSettingsStore = create<SettingsState>((set, get) => ({
  settings: null,
  importedFromSwift: false,
  fonts: null,
  fileManager: { name: "Finder", detected: null },

  load: async () => {
    try {
      const loaded = await ipc.settingsLoad();
      applyAppearance(loaded.settings, null);
      set({ settings: loaded.settings, importedFromSwift: loaded.importedFromSwift });
      void get().refreshFileManager();
    } catch (e) {
      // Sans réglages, l'app reste utilisable avec ceux par défaut
      console.error("Réglages illisibles", e);
      applyAppearance(DEFAULT_SETTINGS, null);
      set({ settings: DEFAULT_SETTINGS });
    }
  },

  update: (patch) => {
    const current = get().settings;
    if (!current) return;
    const changed = (Object.keys(patch) as (keyof Settings)[]).some((key) => patch[key] !== current[key]);
    if (!changed) return;
    const settings = { ...current, ...patch };
    applyAppearance(settings, current);
    set({ settings });
    saving = saving.then(() => ipc.settingsSave(settings)).catch((e) => console.error("Réglages non enregistrés", e));
    if ("fileManager" in patch || "fileManagerPath" in patch) void saving.then(() => get().refreshFileManager());
    if ("language" in patch) void ipc.librarySetLanguage(resolvedLanguage(settings.language)).catch(() => undefined);
  },

  receive: (settings) => {
    applyAppearance(settings, get().settings);
    set({ settings });
  },

  loadFonts: async () => {
    if (get().fonts) return;
    set({ fonts: await ipc.fontFamilies().catch(() => []) });
  },

  refreshFileManager: async () => {
    const info = await ipc.fileManagerInfo().catch(() => null);
    if (info) set({ fileManager: info });
  },
}));

/** Les réglages (chargés avant le premier affichage de la page) */
export const useSettings = <T,>(select: (s: Settings) => T): T => useSettingsStore((state) => select(state.settings!));
export const settingsNow = () => useSettingsStore.getState().settings!;
export const updateSettings = (patch: Partial<Settings>) => useSettingsStore.getState().update(patch);
