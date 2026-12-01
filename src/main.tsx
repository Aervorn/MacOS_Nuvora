import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/canvas.css";
import { App } from "./app/App";
import { useSettingsStore } from "./app/settings";

// Les réglages d'abord : thème, polices et langue sont en place dès la première image
void useSettingsStore
  .getState()
  .load()
  .then(() =>
    ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
      <React.StrictMode>
        <App />
      </React.StrictMode>,
    ),
  );
