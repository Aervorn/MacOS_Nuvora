import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "./store";
import { updateSettings, useSettingsStore } from "./settings";
import { checkForUpdates } from "./updater";
import { ipc } from "../lib/ipc";
import { useCanvasStore } from "../features/canvas/canvasStore";
import { chooseFiles } from "../features/canvas/media/mediaActions";
import { showAddLink } from "../features/canvas/links/linkActions";
import { openRecorder } from "../features/canvas/voice/voiceActions";
import { showEmojiPicker } from "../features/canvas/emoji/emojiActions";
import { exportCanvas } from "../features/canvas/export/exportActions";

// Menus de macOS (`src-tauri/src/menu.rs`) : chaque élément propre à Nuvora arrive ici par son identifiant.
//
// WebKit donne d'abord les raccourcis à la page : quand elle en traite un (`preventDefault`), le menu ne le voit
// pas. Mais si la page le laisse passer, ou selon l'ordre où macOS les distribue, le menu peut aussi l'envoyer :
// un élément de menu qui suit de près (500 ms) le même raccourci déjà traité au clavier est ignoré, pour qu'une
// action ne parte jamais deux fois.

/** Raccourci de chaque élément, sous la forme lue au clavier (`combo`) ; même liste que `ITEMS` en Rust */
export const SHORTCUTS: Record<string, string> = {
  settings: "cmd+,",
  "new-canvas": "cmd+n",
  "new-folder": "cmd+shift+n",
  palette: "cmd+k",
  save: "cmd+s",
  undo: "cmd+z",
  redo: "cmd+shift+z",
  "select-all": "cmd+a",
  "insert-note": "cmd+alt+1",
  "insert-voice": "cmd+alt+2",
  "insert-file": "cmd+alt+3",
  "insert-link": "cmd+alt+4",
  "insert-container": "cmd+alt+5",
  "insert-text": "cmd+alt+6",
  "insert-emoji": "cmd+alt+7",
  "insert-highlight": "cmd+alt+8",
  duplicate: "cmd+d",
  group: "cmd+g",
  ungroup: "cmd+shift+g",
  connect: "cmd+l",
  "bring-to-front": "cmd+shift+]",
  "send-to-back": "cmd+shift+[",
  "zoom-in": "cmd+=",
  "zoom-out": "cmd+-",
  "actual-size": "cmd+0",
  "fit-all": "cmd+1",
  timeline: "cmd+y",
};

/** Touche physique (indépendante de ⌥, qui change les caractères) : « Digit1 » → « 1 », « KeyN » → « n » */
const KEY_OF_CODE: Record<string, string> = {
  BracketLeft: "[",
  BracketRight: "]",
  Equal: "=",
  Minus: "-",
  Comma: ",",
  NumpadAdd: "=",
  NumpadSubtract: "-",
};

export function combo(e: KeyboardEvent): string | null {
  if (!e.metaKey) return null;
  const key = e.code.startsWith("Key")
    ? e.code.slice(3).toLowerCase()
    : e.code.startsWith("Digit")
      ? e.code.slice(5)
      : e.code.startsWith("Numpad") && /\d$/.test(e.code)
        ? e.code.slice(-1)
        : (KEY_OF_CODE[e.code] ?? e.key.toLowerCase());
  // « + » s'obtient avec ⇧ sur certains claviers : même raccourci que ⌘=
  const shift = e.shiftKey && key !== "=";
  return ["cmd", shift ? "shift" : "", e.altKey ? "alt" : "", e.ctrlKey ? "ctrl" : "", key].filter(Boolean).join("+");
}

/** Derniers raccourcis tapés : combinaison, moment, et si la page l'a traité */
const recent: { combo: string; time: number; handled: boolean }[] = [];

function remember(e: KeyboardEvent) {
  const c = combo(e);
  if (!c) return;
  const entry = { combo: c, time: performance.now(), handled: false };
  recent.push(entry);
  if (recent.length > 8) recent.shift();
  // Après tous les gestionnaires de la page : l'a-t-elle pris ?
  setTimeout(() => {
    entry.handled = e.defaultPrevented;
  }, 0);
}

function justHandled(id: string): boolean {
  const c = SHORTCUTS[id];
  if (!c) return false;
  const now = performance.now();
  return recent.some((r) => r.combo === c && r.handled && now - r.time < 500);
}

/** Un champ de saisie a le clavier : Annuler, Rétablir et Tout sélectionner agissent sur son texte */
function typing(): boolean {
  const el = document.activeElement as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
}

/** Le canvas est affiché (pas les réglages, pas la chronologie, pas l'accueil) */
const canvasShown = () => {
  const app = useAppStore.getState();
  return !!useCanvasStore.getState().id && !app.settingsOpen && !app.timelineOpen;
};

function run(id: string) {
  const app = useAppStore.getState();
  const canvas = useCanvasStore.getState();
  switch (id) {
    case "about":
      return app.setAboutOpen(true);
    case "check-updates":
      app.setSettingsOpen(true);
      return void checkForUpdates();
    case "settings":
      app.setPalette(false);
      return app.setSettingsOpen(!app.settingsOpen);
    case "new-canvas":
      return void app.newCanvas();
    case "new-folder":
      return void app.newFolder(null);
    case "palette":
      return app.setPalette(!app.paletteOpen);
    case "capture":
      return void ipc.captureOpen();
    case "export-markdown":
      return void app.exportMarkdown();
    case "import-markdown":
      return void app.importMarkdown();
    case "timeline":
      return app.setTimelineOpen(!app.timelineOpen);
    case "toggle-sidebar":
      return updateSettings({ sidebarCollapsed: !(useSettingsStore.getState().settings?.sidebarCollapsed ?? false) });
    case "undo":
      if (typing()) return void document.execCommand("undo");
      return canvasShown() ? void canvas.undo() : undefined;
    case "redo":
      if (typing()) return void document.execCommand("redo");
      return canvasShown() ? void canvas.redo() : undefined;
    case "select-all":
      if (typing()) return void document.execCommand("selectAll");
      return canvasShown() ? canvas.selectAll() : undefined;
  }
  if (!canvasShown()) return;
  switch (id) {
    case "save":
      return void canvas.flush();
    case "export-png":
      return void exportCanvas("png");
    case "export-pdf":
      return void exportCanvas("pdf");
    case "insert-note":
      return void canvas.addNote();
    case "insert-voice":
      return openRecorder();
    case "insert-file":
      return void chooseFiles();
    case "insert-link":
      return showAddLink();
    case "insert-container":
      return void canvas.addContainer();
    case "insert-text":
      return void canvas.addText();
    case "insert-emoji":
      return showEmojiPicker();
    case "insert-highlight":
      return void canvas.addHighlight();
    case "duplicate":
      return canvas.duplicate();
    case "group":
      return canvas.group();
    case "ungroup":
      return canvas.ungroup();
    case "connect":
      return canvas.connectSelection();
    case "bring-to-front":
      return canvas.bringToFront();
    case "send-to-back":
      return canvas.sendToBack();
    case "zoom-in":
      return canvas.zoomIn();
    case "zoom-out":
      return canvas.zoomOut();
    case "actual-size":
      return canvas.zoomToActualSize();
    case "fit-all":
      return canvas.fitAll();
    case "toggle-inspector":
      return canvas.toggleInspector();
  }
}

/** Au lancement : écoute du clavier (avant les gestionnaires de la page) et des menus */
export function setupMenus() {
  window.addEventListener("keydown", remember, true);
  void listen<string>("menu", (event) => {
    if (!justHandled(event.payload)) run(event.payload);
  }).catch(() => undefined);
}
