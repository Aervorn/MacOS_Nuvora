import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCanvasStore } from "../canvasStore";
import { toWorld } from "../geometry";
import { importPaths } from "./mediaActions";
import { addLink } from "../links/linkActions";
import { droppedAddress } from "../links/webAddress";

// Dépôt de fichiers depuis le Finder sur le canvas (`drop` en Swift). Tauri reçoit le dépôt à la place de la
// page et donne les chemins et la position (en points de la fenêtre, voir plus bas) ; les fichiers sont copiés là
// où on les lâche. Le texte glissé depuis une autre app passe par le glisser-déposer HTML (`onDrop` de la
// surface, dans `CanvasScreen`).

/** Le pointeur est-il au-dessus de la surface du canvas ? Renvoie le point du canvas visé. */
function pointOnSurface(x: number, y: number) {
  const surface = document.querySelector<HTMLElement>(".canvas-surface");
  if (!surface) return null;
  const r = surface.getBoundingClientRect();
  if (x < r.left || x > r.right || y < r.top || y > r.bottom) return null;
  return toWorld(useCanvasStore.getState().viewport, { x: x - r.left, y: y - r.top });
}

/** Renvoie `true` pendant qu'on survole le canvas avec des fichiers (pour le montrer) */
export function useFileDrop(): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let live = true;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "leave") return setOver(false);
        // Sur macOS, la position est déjà en points de la fenêtre, comme `clientX` / `clientY`, bien que Tauri
        // la présente comme des pixels physiques (wry 0.58 : `draggingLocation`, y compté depuis le haut de la
        // vue). Ne pas la diviser par `devicePixelRatio` : le point visé serait décalé vers le haut et la gauche.
        const { x, y } = payload.position;
        const point = pointOnSurface(x, y);
        if (payload.type === "enter" || payload.type === "over") setOver(point !== null);
        else if (payload.type === "drop") {
          setOver(false);
          if (point && payload.paths.length) void importPaths(payload.paths, point);
        }
      })
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      })
      .catch(() => undefined);
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);
  return over;
}

/** Le glisser-déposer HTML n'accepte un dépôt que si `dragover` est annulé */
export function allowTextDrop(e: React.DragEvent<HTMLElement>) {
  if (!e.dataTransfer.types.includes("Files")) e.preventDefault();
}

/** Texte glissé depuis une autre app (pas des fichiers) : un lien si c'est une adresse, sinon une note, là où on
 *  le lâche */
export function dropText(e: React.DragEvent<HTMLElement>) {
  const types = [...e.dataTransfer.types];
  if (types.includes("Files")) return;
  const uris = e.dataTransfer.getData("text/uri-list");
  const text = e.dataTransfer.getData("text/plain") || uris;
  if (!text.trim()) return;
  const at = pointOnSurface(e.clientX, e.clientY);
  if (!at) return;
  e.preventDefault();
  const address = droppedAddress(uris, text);
  if (address) void addLink(address.href, at);
  else void useCanvasStore.getState().addNote(at, "card", text);
}
