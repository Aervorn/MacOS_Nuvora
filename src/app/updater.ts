import { getIdentifier, getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { createUpdater, pluginBackend } from "aervorn-ui";
import { useSettingsStore } from "./settings";
import { useCanvasStore } from "../features/canvas/canvasStore";
import i18n from "../i18n";

/** Avant la relance : la saisie ou la note vocale en cours est terminée, et le canvas ouvert enregistré.
 *  Si ce n'est pas possible (disque plein…), l'erreur annule la relance. Rien n'est perdu : le canvas reste ouvert
 *  avec ses modifications, et « Relancer Nuvora » repasse par ici, donc réessaie d'enregistrer. */
export async function saveBeforeRelaunch() {
  await useCanvasStore.getState().leave();
  // Modifié pendant l'enregistrement (forme d'onde, MCP…) : un second passage enregistre le reste
  const { unsaved, saveError } = useCanvasStore.getState();
  if (unsaved && !saveError) await useCanvasStore.getState().leave();
  const now = useCanvasStore.getState();
  if (!now.unsaved) return;
  // Affiché tel quel par aervorn-ui, à la suite de « … n'a pas pu se relancer : »
  throw new Error(
    now.saveError
      ? i18n.t("le canvas ouvert n'a pas pu être enregistré ({{error}}). Tes modifications sont toujours là : règle le problème, puis réessaie avant de quitter l'app.", { error: now.saveError })
      : i18n.t("le canvas ouvert change encore. Réessaie dans un instant."),
  );
}

/** Mises à jour : logique, textes et interface viennent d'aervorn-ui, comme dans les autres apps. */
export const updater = createUpdater({
  name: "Nuvora",
  backend: pluginBackend(check, relaunch),
  version: getVersion,
  identifier: getIdentifier,
  dev: import.meta.env.DEV,
  language: () => i18n.language,
  beforeRelaunch: saveBeforeRelaunch,
  // Réglage de la 0.5.3 et avant (`settings.json`), repris une seule fois
  previousAuto: () => useSettingsStore.getState().settings?.checkForUpdates,
});
