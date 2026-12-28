import { save } from "@tauri-apps/plugin-dialog";
import type { TFunction } from "i18next";
import { create } from "zustand";
import i18n from "../../../i18n";
import { useAppStore } from "../../../app/store";
import { errorText } from "../../../app/errors";
import { ipc } from "../../../lib/ipc";
import type { MenuEntry } from "../../../ui/ContextMenu";
import type { Id } from "../../../bindings/Id";
import { useCanvasStore } from "../canvasStore";
import { pendingThumbnails } from "../media/MediaCards";
import { exportPlan, type ExportFormat, type ExportPlan } from "./exportPlan";

// Export en PNG ou en PDF : choix du fichier, copie du canvas préparée à part (`ExportStage`), puis capture
// par Rust (`export.rs`).

/** Copie du canvas affichée le temps de la capture */
export const useExportStore = create<{ plan: ExportPlan | null }>(() => ({ plan: null }));

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const frame = () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));

/** Miniatures et images chargées (en deux passes : une image illisible demande ensuite sa miniature) */
async function settle() {
  for (let pass = 0; pass < 2; pass++) {
    await frame();
    await frame();
    await Promise.race([Promise.allSettled(pendingThumbnails()), wait(8000)]);
    await wait(200);
    const images = [...document.querySelectorAll<HTMLImageElement>(".export-stage img")];
    await Promise.race([Promise.allSettled(images.map((image) => image.decode())), wait(8000)]);
  }
  await document.fonts.ready;
}

/** `ids` : la sélection à exporter ; sans, tout le canvas */
export async function exportCanvas(format: ExportFormat, ids?: Id[]) {
  const store = useCanvasStore.getState();
  const id = store.id;
  if (!id || useExportStore.getState().plan) return;
  await store.endEditing();
  const name = useAppStore.getState().index?.canvases.find((c) => c.id === id)?.name || "Canvas";
  try {
    const path = await save({
      defaultPath: `${name.replace(/[/:\\]/g, "-")}.${format}`,
      filters: [{ name: format.toUpperCase(), extensions: [format] }],
      title: i18n.t("Exporter le canvas"),
    });
    const current = useCanvasStore.getState();
    if (!path || current.id !== id || !current.scene) return;
    const plan = exportPlan(current.scene, ids ?? null, format);
    if (!plan) throw new Error(i18n.t("Rien à exporter : le canvas est vide."));
    document.documentElement.classList.add("exporting");
    useExportStore.setState({ plan });
    await settle();
    await ipc.canvasExportImage(path, format === "png", plan.width, plan.height);
  } catch (e) {
    useAppStore.setState({ error: errorText(e) });
  } finally {
    useExportStore.setState({ plan: null });
    document.documentElement.classList.remove("exporting");
  }
}

/** Entrées PNG et PDF d'un menu */
export const exportEntries = (t: TFunction, ids?: Id[]): MenuEntry[] => [
  { label: t("Image PNG…"), action: () => void exportCanvas("png", ids) },
  { label: t("Document PDF…"), action: () => void exportCanvas("pdf", ids) },
];
