import { create } from "zustand";
import type { ContainerRef } from "../../bindings/ContainerRef";
import type { Id } from "../../bindings/Id";
import { useAppStore } from "../../app/store";
import { ipc } from "../../lib/ipc";
import { useCanvasStore } from "../canvas/canvasStore";
import { toWorld } from "../canvas/geometry";
import { canDrop } from "./libraryTree";

// Glisser-déposer de la barre latérale (`draggable` / `dropDestination` en Swift) : un canvas ou un dossier
// sur un dossier (ou sur la racine) l'y range ; un conteneur sur le canvas ouvert l'y ajoute, synchronisé
// (avec ⌥ : copie indépendante).
//
// Fait avec les événements du pointeur plutôt qu'avec le glisser-déposer HTML : Tauri intercepte celui-ci
// pour les fichiers déposés dans la fenêtre (étape 6), et un glisser maison se comporte pareil partout.
// Les zones de dépôt se déclarent dans le DOM : `data-drop-folder="<id>"` (vide : la racine), et la surface
// du canvas (`.canvas-surface`). `data-drop-none` coupe une zone englobante (la liste des conteneurs).

export type DragPayload =
  | { kind: "canvas" | "folder"; id: Id; label: string }
  | { kind: "container"; container: ContainerRef; label: string };

export type DropTarget = { type: "folder"; id: Id | null } | { type: "canvas"; x: number; y: number } | null;

interface DragState {
  payload: DragPayload | null;
  x: number;
  y: number;
  target: DropTarget;
  /** ⌥ enfoncé : copie indépendante (conteneur) */
  copy: boolean;
}

export const useDragStore = create<DragState>(() => ({ payload: null, x: 0, y: 0, target: null, copy: false }));

/** Distance (points d'écran) au-delà de laquelle un appui devient un glisser */
const THRESHOLD = 4;
/** Survol d'un dossier fermé pendant un glisser : il s'ouvre (ms) */
const EXPAND_DELAY = 700;

/** Un glisser vient de finir : le clic qui suit (relâchement sur la ligne de départ) est ignoré */
let justDragged = false;
export const consumeDragClick = () => {
  const was = justDragged;
  justDragged = false;
  return was;
};

function targetAt(payload: DragPayload, x: number, y: number): DropTarget {
  const el = document.elementFromPoint(x, y);
  if (!el) return null;
  if (payload.kind === "container") {
    const surface = el.closest(".canvas-surface");
    return surface && useCanvasStore.getState().id ? { type: "canvas", x, y } : null;
  }
  const zone = el.closest<HTMLElement>("[data-drop-folder], [data-drop-none]");
  if (!zone || zone.dataset.dropFolder === undefined) return null;
  const folder = zone.dataset.dropFolder || null;
  const index = useAppStore.getState().index;
  return index && canDrop(index, payload, folder) ? { type: "folder", id: folder } : null;
}

async function drop(payload: DragPayload, target: NonNullable<DropTarget>, copy: boolean) {
  const app = useAppStore.getState();
  if (target.type === "folder" && payload.kind !== "container") {
    await app.run(() => (payload.kind === "canvas" ? ipc.canvasMove(payload.id, target.id) : ipc.folderMove(payload.id, target.id)));
  } else if (target.type === "canvas" && payload.kind === "container") {
    const surface = document.querySelector(".canvas-surface");
    if (!surface) return;
    const r = surface.getBoundingClientRect();
    const at = toWorld(useCanvasStore.getState().viewport, { x: target.x - r.left, y: target.y - r.top });
    await app.insertContainer(payload.container, !copy, at);
  }
}

/** À appeler sur `pointerdown` d'une ligne : le glisser ne commence qu'après quelques points de déplacement */
export function pressToDrag(e: React.PointerEvent, payload: DragPayload) {
  if (e.button !== 0 || (e.target as HTMLElement).closest("input, button")) return;
  const start = { x: e.clientX, y: e.clientY };
  let dragging = false;
  let expandTimer: ReturnType<typeof setTimeout> | undefined;
  let hovered: Id | null = null;

  const hoverFolder = (target: DropTarget) => {
    const id = target?.type === "folder" ? target.id : null;
    if (id === hovered) return;
    hovered = id;
    clearTimeout(expandTimer);
    const folder = id ? useAppStore.getState().index?.folders.find((f) => f.id === id) : undefined;
    if (folder && !folder.isExpanded)
      expandTimer = setTimeout(() => void useAppStore.getState().run(() => ipc.folderSetExpanded(folder.id, true)), EXPAND_DELAY);
  };

  const move = (ev: PointerEvent) => {
    if (!dragging) {
      if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) <= THRESHOLD) return;
      dragging = true;
      document.body.classList.add("library-dragging");
    }
    const target = targetAt(payload, ev.clientX, ev.clientY);
    hoverFolder(target);
    useDragStore.setState({ payload, x: ev.clientX, y: ev.clientY, target, copy: ev.altKey });
  };

  const finish = (ev: PointerEvent | null) => {
    window.removeEventListener("pointermove", move, true);
    window.removeEventListener("pointerup", up, true);
    window.removeEventListener("pointercancel", cancel, true);
    window.removeEventListener("keydown", key, true);
    clearTimeout(expandTimer);
    document.body.classList.remove("library-dragging");
    const { target, copy } = useDragStore.getState();
    useDragStore.setState({ payload: null, target: null, copy: false });
    if (!dragging) return;
    justDragged = true;
    // Le clic éventuel arrive juste après ; s'il n'arrive pas (relâché ailleurs), on l'oublie
    setTimeout(() => (justDragged = false), 0);
    if (ev && target) void drop(payload, target, ev.altKey || copy);
  };
  const up = (ev: PointerEvent) => finish(ev);
  const cancel = () => finish(null);
  const key = (ev: KeyboardEvent) => {
    if (ev.code === "Escape" && dragging) {
      ev.preventDefault();
      ev.stopPropagation();
      useDragStore.setState({ target: null });
      finish(null);
    } else if (ev.key === "Alt") useDragStore.setState({ copy: true });
  };

  window.addEventListener("pointermove", move, true);
  window.addEventListener("pointerup", up, true);
  window.addEventListener("pointercancel", cancel, true);
  window.addEventListener("keydown", key, true);
}
