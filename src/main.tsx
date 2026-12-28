import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n";
import "./styles/tokens.css";
import "aervorn-ui/base.css";
import "./styles/app.css";
import "./styles/canvas.css";
import { App } from "./app/App";
import { useSettingsStore } from "./app/settings";
import { setupMenus } from "./app/menu";
import { setupExternalEvents } from "./app/external";
import { listen } from "@tauri-apps/api/event";
import type { Settings } from "./bindings/Settings";
import { CaptureWindow } from "./features/capture/CaptureWindow";

// Deux fenêtres partagent cette page : la principale, et la petite fenêtre de capture rapide (`#capture`)
const isCapture = window.location.hash === "#capture";

if (!isCapture) {
  // Menus de macOS : écoutés dès le départ (et le clavier, pour ne pas faire une action deux fois)
  setupMenus();
  // Capture rapide et MCP : ce qui change côté Rust est relu
  setupExternalEvents();
} else {
  // La fenêtre de capture reste chargée, masquée, entre deux captures : elle suit les réglages
  void listen<Settings>("settings-changed", (e) => useSettingsStore.getState().receive(e.payload)).catch(() => undefined);
}

// Les réglages d'abord : thème, polices et langue sont en place dès la première image
void useSettingsStore
  .getState()
  .load()
  .then(() =>
    ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
      <React.StrictMode>
        {isCapture ? <CaptureWindow /> : <App />}
      </React.StrictMode>,
    ),
  );
