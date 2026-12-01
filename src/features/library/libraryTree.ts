import type { Id } from "../../bindings/Id";
import type { LibraryIndex } from "../../bindings/LibraryIndex";

// Calculs sur l'arbre des dossiers pour la barre latérale et la palette (copiés de `LibraryIndex` en Rust :
// `folder_tree`, `can_move`, `path`). Ce qui est enregistré reste décidé par Rust ; ces fonctions servent à
// afficher (compteurs, chemins) et à refuser d'avance un dépôt impossible.

/** Tri comme `localizedStandardCompare` (Finder) : sans casse ni accents, nombres par valeur */
export const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
export const byName = <T extends { name: string }>(a: T, b: T) => collator.compare(a.name, b.name);

/** Un dossier et tous ses sous-dossiers */
export function folderTree(index: LibraryIndex, root: Id): Set<Id> {
  const tree = new Set<Id>([root]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const f of index.folders) {
      if (f.parentID && tree.has(f.parentID) && !tree.has(f.id)) {
        tree.add(f.id);
        grew = true;
      }
    }
  }
  return tree;
}

/** Un dossier peut aller dans `parent` (`null` : la racine) : pas dans lui-même ni dans ses sous-dossiers */
export const canMoveFolder = (index: LibraryIndex, folder: Id, parent: Id | null) =>
  parent === null || !folderTree(index, folder).has(parent);

/** Nombre de canvas d'un dossier et de ses sous-dossiers */
export function canvasCountInTree(index: LibraryIndex, folder: Id): number {
  const tree = folderTree(index, folder);
  return index.canvases.filter((c) => c.folderID && tree.has(c.folderID)).length;
}

/** Chemin d'un dossier, de la racine jusqu'à lui (« Projets › Maison ») ; vide pour la racine */
export function folderPath(index: LibraryIndex, folder: Id | null | undefined): string {
  const names: string[] = [];
  const seen = new Set<Id>();
  let current = folder ?? null;
  while (current && !seen.has(current)) {
    seen.add(current);
    const f = index.folders.find((x) => x.id === current);
    if (!f) break;
    names.unshift(f.name);
    current = f.parentID ?? null;
  }
  return names.join(" › ");
}

export type LibraryTarget = { kind: "canvas" | "folder"; id: Id };

/** Dossier où se trouve un canvas ou un dossier (`null` : la racine) */
export function parentOf(index: LibraryIndex, target: LibraryTarget): Id | null {
  return target.kind === "canvas"
    ? (index.canvases.find((c) => c.id === target.id)?.folderID ?? null)
    : (index.folders.find((f) => f.id === target.id)?.parentID ?? null);
}

/** Le canvas ou le dossier peut être rangé dans `folder` (et ce n'est pas déjà là qu'il est) */
export const canDrop = (index: LibraryIndex, target: LibraryTarget, folder: Id | null) =>
  parentOf(index, target) !== folder && (target.kind === "canvas" || canMoveFolder(index, target.id, folder));

/** Dossiers où l'on peut ranger un canvas ou un dossier (menu « Déplacer vers »), triés par chemin */
export function moveDestinations(index: LibraryIndex, target: LibraryTarget): { id: Id; title: string }[] {
  return index.folders
    .filter((f) => target.kind === "canvas" || canMoveFolder(index, target.id, f.id))
    .map((f) => ({ id: f.id, title: folderPath(index, f.id) }))
    .sort((a, b) => collator.compare(a.title, b.title));
}
