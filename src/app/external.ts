import { listen } from "@tauri-apps/api/event";
import { ipc } from "../lib/ipc";
import { useCanvasStore } from "../features/canvas/canvasStore";
import { useAppStore } from "./store";

// Ce qui arrive d'ailleurs que la page (décembre 2026) : capture rapide et serveur MCP modifient la
// bibliothèque côté Rust (`src-tauri/src/external.rs`), puis préviennent la fenêtre principale.

export function setupExternalEvents() {
  // Le canvas ouvert a changé : sa scène et son historique sont relus (⌘Z annule ce qui vient d'arriver)
  void listen<string>("canvas-external", (event) => {
    const canvas = useCanvasStore.getState();
    if (canvas.id !== event.payload) return;
    void ipc
      .canvasRefresh(event.payload)
      .then((result) => useCanvasStore.getState().receiveEdited(result))
      .catch(() => undefined);
  }).catch(() => undefined);

  // Nouveau canvas, nombre de cartes, étiquettes : la barre latérale est relue
  void listen("library-changed", () => void useAppStore.getState().refresh().catch(() => undefined)).catch(() => undefined);

  // « Montrer dans Nuvora » (MCP)
  void listen<{ canvasID: string; cardID: string | null }>("reveal-card", (event) => {
    const { canvasID, cardID } = event.payload;
    const app = useAppStore.getState();
    if (cardID) void app.revealCard(canvasID, cardID);
    else void app.select(canvasID);
  }).catch(() => undefined);
}
