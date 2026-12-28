import { create } from "zustand";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { useSettingsStore } from "./settings";
import { updateErrorText } from "./errors";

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
}

export const useUpdater = create<UpdaterState>(() => ({
  status: "idle",
  version: null,
  notes: null,
  progress: null,
  error: null,
  failed: null,
  lastCheck: null,
}));

/** Les mises à jour ne marchent que dans l'app publiée */
export const updatesEnabled = !import.meta.env.DEV;

let pending: Update | null = null;

/** Cherche une mise à jour. `quiet` : au lancement, une erreur (hors ligne…) ne s'affiche pas. */
export async function checkForUpdates(quiet = false) {
  if (!updatesEnabled) return;
  const state = useUpdater.getState();
  if (state.status === "checking" || state.status === "downloading" || state.status === "installing") return;
  useUpdater.setState({ status: "checking", error: null });
  try {
    const update = await check();
    pending = update;
    useUpdater.setState(
      update
        ? { status: "available", version: update.version, notes: update.body ?? null, lastCheck: Date.now() }
        : { status: "upToDate", version: null, notes: null, lastCheck: Date.now() },
    );
  } catch (e) {
    useUpdater.setState(quiet ? { status: "idle" } : { status: "error", failed: "check", error: updateErrorText(e) });
  }
}

/** Télécharge, installe, puis relance Nuvora (le canvas ouvert est enregistré à la fermeture) */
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
    await relaunch();
  } catch (e) {
    useUpdater.setState({ status: "error", failed: "install", error: updateErrorText(e) });
  }
}

/** Au lancement : une recherche discrète, quelques secondes après l'ouverture, si le réglage le permet */
export function checkAtLaunch() {
  if (!updatesEnabled) return;
  setTimeout(() => {
    if (useSettingsStore.getState().settings?.checkForUpdates ?? true) void checkForUpdates(true);
  }, 4000);
}
