import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { TFunction } from "i18next";
import i18n from "../../../i18n";
import { useAppStore } from "../../../app/store";
import { useSettingsStore } from "../../../app/settings";
import { ipc } from "../../../lib/ipc";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import type { Id } from "../../../bindings/Id";
import { setOnActivateFile, useCanvasStore } from "../canvasStore";
import type { Point } from "../geometry";
import { indexScene } from "../sceneIndex";
import { addLinkFromText } from "../links/linkActions";
import { enrichNewVoices } from "../voice/voiceActions";
import type { Edited } from "../../../lib/ipc";
import { errorText } from "../../../app/errors";

// Fichiers du canvas (étape 6a, partie « Fichiers » de `CanvasStore.swift`) : import par le dialogue, le
// dépôt et le collage, aperçu, ouverture, affichage dans le Finder, copie. Les fichiers sont copiés dans le
// dossier `assets/` du canvas par Rust ; la page les lit par le protocole `asset:` (`convertFileSrc`).

/** Chemin d'un fichier du canvas ouvert (`Canvases/<id>/assets/<nom>`) */
export function assetPath(asset: string | undefined | null): string | null {
  const dataDir = useAppStore.getState().info?.dataDir;
  const canvas = useCanvasStore.getState().id;
  if (!asset || !dataDir || !canvas) return null;
  return `${dataDir}/Canvases/${canvas}/assets/${asset}`;
}

/** Adresse lisible par la page (images, vidéos) */
export function assetUrl(asset: string | undefined | null): string | null {
  const path = assetPath(asset);
  return path ? convertFileSrc(path) : null;
}

/** Extension en minuscules (`pdf`, `docx`…) */
export const extensionOf = (name: string | undefined | null) => {
  const ext = name?.split(".").pop();
  return ext && ext !== name ? ext.toLowerCase() : "";
};

/** Montre une erreur en bandeau, comme les autres actions de la bibliothèque */
const report = (e: unknown) => useAppStore.setState({ error: errorText(e) });

/** Éléments créés par un import (le dernier, ou tous ceux qui sont sélectionnés) : les notes vocales sont complétées */
function enrichCreated(result: Edited) {
  const { createdItem, select } = result.outcome;
  enrichNewVoices(select ?? (createdItem ? [createdItem] : []));
}

/** Fichiers qui n'ont pas pu être copiés : signalés en bandeau, les autres sont posés */
function reportFailed(failed: string[]) {
  if (failed.length)
    useAppStore.setState({ error: i18n.t("Ces fichiers n'ont pas pu être copiés : {{names}}", { names: failed.join(" ; ") }) });
}

/** Importe des fichiers par leur chemin (dialogue, dépôt depuis le Finder), au point donné ou au centre de la vue */
export async function importPaths(paths: string[], at?: Point) {
  const canvas = useCanvasStore.getState();
  const id = canvas.id;
  if (!id || !paths.length) return;
  await canvas.endEditing();
  const center = at ?? canvas.nextCenter();
  try {
    const result = await ipc.canvasImportFiles(id, paths, center);
    useCanvasStore.getState().receiveEdited(result);
    enrichCreated(result);
    reportFailed(result.failed);
  } catch (e) {
    report(e);
  }
}

/** Importe des fichiers sans chemin (collés, glissés depuis une autre app) : leurs octets partent à Rust */
export async function importBlobs(files: File[], at?: Point) {
  const canvas = useCanvasStore.getState();
  const id = canvas.id;
  if (!id || !files.length) return;
  await canvas.endEditing();
  const start = at ?? canvas.nextCenter();
  for (const [i, file] of files.entries()) {
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const center = { x: start.x + i * 28, y: start.y + i * 28 };
      const result = await invoke<Parameters<typeof canvas.receiveEdited>[0]>("canvas_import_data", bytes, {
        headers: {
          "x-canvas": id,
          "x-name": encodeURIComponent(file.name || nameFor(file.type)),
          "x-center-x": String(center.x),
          "x-center-y": String(center.y),
        },
      });
      useCanvasStore.getState().receiveEdited(result);
      enrichCreated(result);
    } catch (e) {
      report(e);
    }
  }
}

/** Nom à donner à un fichier qui n'en a pas (une image copiée) : seulement pour son extension */
function nameFor(type: string): string {
  const ext = { "image/png": "png", "image/jpeg": "jpg", "image/gif": "gif", "image/tiff": "tiff", "image/webp": "webp" }[type];
  return ext ? `image.${ext}` : "fichier";
}

/** « Fichier… » (⌥⌘3) : choix de fichiers à importer */
export async function chooseFiles() {
  const chosen = await open({ multiple: true, directory: false, title: i18n.t("Importer des fichiers") });
  const paths = chosen === null ? [] : Array.isArray(chosen) ? chosen : [chosen];
  await importPaths(paths);
}

/** ⌘V sur le canvas : fichiers, image, adresse web (un lien), sinon texte (une note) */
export async function paste(data: DataTransfer) {
  const files = [...data.files];
  if (files.length) return importBlobs(files);
  const text = data.getData("text/plain");
  if (addLinkFromText(text)) return;
  if (text.trim()) await useCanvasStore.getState().addNote(undefined, "card", text);
}

const itemOf = (id: Id): CanvasItem | undefined => {
  const scene = useCanvasStore.getState().scene;
  return scene ? indexScene(scene).byId.get(id) : undefined;
};

/** Ce que la page sait montrer elle-même en grand : images, vidéos, PDF */
export const previewsInPage = (item: CanvasItem) =>
  item.kind === "image" || item.kind === "video" || (item.kind === "document" && extensionOf(item.asset) === "pdf");

/** Aperçu rapide (double-clic, espace) : dans la page si possible, sinon Quick Look de macOS */
export function preview(id: Id) {
  const item = itemOf(id);
  const path = assetPath(item?.asset);
  if (!item || !path) return;
  if (previewsInPage(item)) useCanvasStore.getState().setViewing(id);
  else void ipc.quickLook(path).catch(report);
}

export function openWithDefaultApp(id: Id) {
  const path = assetPath(itemOf(id)?.asset);
  if (path) void ipc.openPath(path).catch(report);
}

/** « Afficher dans le Finder », ou dans l'app qui le remplace (réglages) */
export function revealLabel(t: TFunction): string {
  const name = useSettingsStore.getState().fileManager.name;
  return t("Afficher dans {{name}}", { name: name === "Finder" ? t("le Finder") : name });
}

export function revealFile(id: Id) {
  const path = assetPath(itemOf(id)?.asset);
  if (path) void ipc.revealPath(path).catch(report);
}

/** « Enregistrer une copie… » : le fichier d'origine, sous son nom d'origine (avec son extension) */
export async function exportFile(id: Id) {
  const item = itemOf(id);
  const path = assetPath(item?.asset);
  if (!item || !path) return;
  const ext = extensionOf(item.asset);
  let name = item.originalName || item.asset!;
  if (ext && !extensionOf(name)) name += `.${ext}`;
  const target = await save({ defaultPath: name, title: i18n.t("Enregistrer une copie") });
  if (target) await ipc.exportFile(path, target).catch(report);
}

/** Durée et taille lues par la page sur une vidéo : envoyées une fois, hors historique */
export function mediaRead(item: CanvasItem, video: HTMLVideoElement) {
  const media = item.media;
  const duration = Number.isFinite(video.duration) ? video.duration : null;
  const width = video.videoWidth || null;
  const height = video.videoHeight || null;
  const known = media?.duration != null && media?.pixelWidth != null;
  if (known || (duration == null && width == null)) return;
  void useCanvasStore.getState().edit({ type: "setMedia", id: item.id, duration, pixelWidth: width, pixelHeight: height });
}

/** Double-clic sur un fichier (`activate` en Swift) */
setOnActivateFile((id) => preview(id));
