import { create } from "zustand";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { useSettingsStore } from "./settings";
import { updateErrorText } from "./errors";
import { useCanvasStore } from "../features/canvas/canvasStore";
import { showToast } from "aervorn-ui";
import i18n from "../i18n";

// Mises à jour (étape 8, `AppUpdater.swift` avec Sparkle dans la version Swift) : plugin `updater` de Tauri, comme
// Flux et Octopus. La release publie `latest.json` (signé avec la clé partagée `~/.tauri/flux-updater.key`) ;
// l'app le lit au lancement si le réglage le permet, et à la demande (menu, réglages, barre latérale).
// Désactivé en développement : un build de `tauri dev` ne doit pas se remplacer par la version publiée.

export type UpdateStatus = "idle" | "checking" | "upToDate" | "available" | "downloading" | "installing" | "error";

interface UpdaterState {
  status: UpdateStatus;
  /** Version proposée */
  version: string | null;
  /** Notes de version (Markdown simple, tirées du README) */
  notes: string | null;
  /** Téléchargement, entre 0 et 1 (`null` : taille inconnue) */
  progress: number | null;
  error: string | null;
  /** Ce qui a échoué : la recherche, ou le téléchargement et l'installation */
  failed: "check" | "install" | null;
  /** Dernière recherche (ms) */
  lastCheck: number | null;
  /** Fenêtre « Mise à jour disponible » (`features/updates/UpdateDialog.tsx`) */
  dialogOpen: boolean;
}

export const useUpdater = create<UpdaterState>(() => ({
  status: "idle",
  version: null,
  notes: null,
  progress: null,
  error: null,
  failed: null,
  lastCheck: null,
  dialogOpen: false,
}));

export const setUpdateDialogOpen = (dialogOpen: boolean) => useUpdater.setState({ dialogOpen });

/** Une version est proposée (trouvée, en cours d'installation, ou dont l'installation a échoué) */
export const updateOffered = (s: UpdaterState) =>
  s.version != null &&
  (s.status === "available" || s.status === "downloading" || s.status === "installing" || (s.status === "error" && s.failed === "install"));

/** Les mises à jour ne marchent que dans l'app publiée */
export const updatesEnabled = !import.meta.env.DEV;

let pending: Update | null = null;

/** D'où vient la recherche. Même comportement que Glypho :
 *  - `launch` : discrète, une erreur (hors ligne…) ne s'affiche pas, seule la ligne de la barre latérale change ;
 *  - `sidebar` : le résultat s'affiche dans la ligne, une erreur en toast ;
 *  - `menu` : une version trouvée ouvre la fenêtre, le reste s'affiche en toast ;
 *  - `settings` : une version trouvée ouvre la fenêtre, le reste s'affiche dans le panneau. */
export type CheckSource = "launch" | "sidebar" | "menu" | "settings";

/** Cherche une mise à jour */
export async function checkForUpdates(from: CheckSource) {
  if (!updatesEnabled) {
    if (from === "menu") showToast(i18n.t("Mises à jour désactivées dans les versions de développement."));
    return;
  }
  const { status } = useUpdater.getState();
  if (status === "checking") return;
  if (status === "downloading" || status === "installing") {
    if (from === "menu") setUpdateDialogOpen(true);
    return;
  }
  useUpdater.setState({ status: "checking", error: null });
  try {
    const update = await check();
    pending = update;
    useUpdater.setState(
      update
        ? { status: "available", version: update.version, notes: update.body ?? null, lastCheck: Date.now() }
        : { status: "upToDate", version: null, notes: null, lastCheck: Date.now() },
    );
    if (update && (from === "menu" || from === "settings")) setUpdateDialogOpen(true);
    else if (!update && from === "menu") showToast(i18n.t("Nuvora est à jour."));
  } catch (e) {
    if (from === "launch") return useUpdater.setState({ status: "idle" });
    const error = updateErrorText(e);
    useUpdater.setState({ status: "error", failed: "check", error });
    if (from !== "settings") showToast(i18n.t("La recherche a échoué : {{error}}", { error }));
  }
}

/** Télécharge, installe, enregistre le canvas ouvert, puis relance Nuvora */
export async function installUpdate() {
  if (!pending) return;
  let total = 0;
  let received = 0;
  useUpdater.setState({ status: "downloading", progress: null, error: null });
  try {
    await pending.downloadAndInstall((event) => {
      if (event.event === "Started") total = event.data.contentLength ?? 0;
      else if (event.event === "Progress") {
        received += event.data.chunkLength;
        useUpdater.setState({ progress: total > 0 ? Math.min(1, received / total) : null });
      } else if (event.event === "Finished") useUpdater.setState({ status: "installing", progress: 1 });
    });
    // Une saisie ou une note vocale a pu continuer pendant le téléchargement : elle est terminée et enregistrée
    const canvas = useCanvasStore.getState();
    await canvas.leave();
    const { unsaved, saveError } = useCanvasStore.getState();
    // Enregistrement impossible (disque plein…) : on ne relance pas, sinon les modifications seraient perdues
    if (unsaved && saveError) throw new Error(saveError);
    await relaunch();
  } catch (e) {
    useUpdater.setState({ status: "error", failed: "install", error: updateErrorText(e) });
  }
}

/** Au lancement : une recherche discrète, quelques secondes après l'ouverture, si le réglage le permet */
export function checkAtLaunch() {
  if (!updatesEnabled) return;
  setTimeout(() => {
    if (useSettingsStore.getState().settings?.checkForUpdates ?? true) void checkForUpdates("launch");
  }, 4000);
}
