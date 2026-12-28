import { create } from "zustand";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useAppStore } from "../../../app/store";
import { useSettingsStore } from "../../../app/settings";
import { ipc } from "../../../lib/ipc";
import type { Id } from "../../../bindings/Id";
import { setOnActivateLink, useCanvasStore } from "../canvasStore";
import { GRID_STEP, type Point } from "../geometry";
import { indexScene, snapped } from "../sceneIndex";
import { parseWebAddress } from "./webAddress";
import { errorText } from "../../../app/errors";

// Liens web (étape 6b, partie « Liens web » de `CanvasStore.swift`) : ajout, nouvelle adresse, aperçu, ouverture.
// L'aperçu (titre, image, icône) est lu par Rust (`nuvora-storage/src/web.rs`) et posé sur le lien hors
// historique ; ses images vont dans `assets/` comme les fichiers importés.

/** Carte d'un nouveau lien : 300 × 250 si l'aperçu est récupéré (image), 300 × 96 sinon (comme `edit.rs`) */
export const LINK_CARD = { width: 300, heightWithImage: 250, height: 96 };

interface LinkState {
  /** Liens dont l'aperçu est en cours de récupération */
  fetching: ReadonlySet<Id>;
  /** Fenêtre « Ajouter un lien web » ou « Modifier l'adresse » */
  dialog: { mode: "add"; at?: Point } | { mode: "edit"; id: Id } | null;
}

export const useLinkStore = create<LinkState>(() => ({ fetching: new Set(), dialog: null }));

const report = (e: unknown) => useAppStore.setState({ error: errorText(e) });
const fetchesPreviews = () => useSettingsStore.getState().settings?.fetchLinkPreviews ?? true;

const urlOf = (id: Id): string | undefined => {
  const scene = useCanvasStore.getState().scene;
  return scene ? (indexScene(scene).byId.get(id)?.url ?? undefined) : undefined;
};

export const showAddLink = (at?: Point) => useLinkStore.setState({ dialog: { mode: "add", at } });
export const showEditAddress = (id: Id) => useLinkStore.setState({ dialog: { mode: "edit", id } });
export const closeLinkDialog = () => useLinkStore.setState({ dialog: null });

/** Nouveau lien, au point donné ou au centre de la vue (`addLink`) ; l'aperçu suit si les réglages le permettent */
export async function addLink(href: string, at?: Point) {
  const canvas = useCanvasStore.getState();
  const id = canvas.id;
  if (!id) return;
  await canvas.endEditing();
  const fetch = fetchesPreviews();
  const width = LINK_CARD.width;
  const height = fetch ? LINK_CARD.heightWithImage : LINK_CARD.height;
  const center = at ?? canvas.nextCenter();
  let origin = { x: center.x - width / 2, y: center.y - height / 2 };
  if (canvas.snapToGrid) origin = { x: snapped(origin.x, GRID_STEP), y: snapped(origin.y, GRID_STEP) };
  try {
    const result = await ipc.canvasEdit(id, { type: "addLink", frame: [[origin.x, origin.y], [width, height]], url: href });
    useCanvasStore.getState().receiveEdited(result);
    const created = result.outcome.createdItem;
    if (fetch && created) refreshPreview(created);
  } catch (e) {
    report(e);
  }
}

/** Texte collé ou déposé : un lien si c'est une adresse (renvoie `false` sinon) */
export function addLinkFromText(text: string, at?: Point): boolean {
  const address = parseWebAddress(text);
  if (!address) return false;
  void addLink(address.href, at);
  return true;
}

/** Nouvelle adresse (`setAddress`) : `false` si ce n'en est pas une */
export async function setAddress(id: Id, raw: string): Promise<boolean> {
  const address = parseWebAddress(raw);
  if (!address) return false;
  if (address.href === urlOf(id)) return true;
  await useCanvasStore.getState().edit({ type: "setAddress", id, url: address.href });
  if (fetchesPreviews()) refreshPreview(id);
  return true;
}

/** Récupère l'aperçu d'un lien (`refreshPreview`) ; rien si c'est déjà en cours */
export function refreshPreview(item: Id) {
  const canvas = useCanvasStore.getState().id;
  const url = urlOf(item);
  if (!canvas || !url || useLinkStore.getState().fetching.has(item)) return;
  const update = (add: boolean) => {
    const fetching = new Set(useLinkStore.getState().fetching);
    if (add) fetching.add(item);
    else fetching.delete(item);
    useLinkStore.setState({ fetching });
  };
  update(true);
  ipc
    .canvasLinkPreview(canvas, item, url)
    .then((result) => {
      if (result && useCanvasStore.getState().id === canvas) useCanvasStore.getState().receiveEdited(result);
    })
    .catch(report)
    .finally(() => update(false));
}

/** Ouvre le lien dans le navigateur par défaut */
export function openLink(id: Id) {
  const url = urlOf(id);
  if (url) void openUrl(url).catch(report);
}

export function copyAddress(id: Id) {
  const url = urlOf(id);
  if (url) void navigator.clipboard.writeText(url).catch(report);
}

/** Double-clic sur un lien (`activate` en Swift) */
setOnActivateLink((id) => openLink(id));
