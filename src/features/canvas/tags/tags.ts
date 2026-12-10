import { create } from "zustand";
import { useAppStore } from "../../../app/store";
import { ipc } from "../../../lib/ipc";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import type { CanvasScene } from "../../../bindings/CanvasScene";
import type { Id } from "../../../bindings/Id";
import type { ItemColor } from "../../../bindings/ItemColor";
import { useCanvasStore } from "../canvasStore";
import { indexScene } from "../sceneIndex";

// Étiquettes des cartes (DA de décembre 2026, pas dans la version Swift). Posées sur les éléments du canvas
// (`CanvasEdit::SetTags`) et inscrites dans la bibliothèque, qui garde leur couleur (une par étiquette, choisie
// d'après le nom, modifiable) et sert aux suggestions. Le filtre estompe les cartes qui n'ont pas l'étiquette.

/** Même étiquette sans tenir compte des majuscules (comme `same_tag` en Rust) */
export const sameTag = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Ce qu'on tape, comme Rust le gardera (`normalize_tag`) : sans `#`, espaces simples, 40 caractères */
export function normalizeTag(raw: string): string | null {
  const tag = raw.trim().replace(/^#+/, "").split(/\s+/).filter(Boolean).join(" ").slice(0, 40).trim();
  return tag || null;
}

/** Couleur d'une étiquette (celle de la bibliothèque ; grise tant qu'elle n'y est pas inscrite) */
export function tagColor(name: string): ItemColor {
  return useAppStore.getState().index?.tags?.find((t) => sameTag(t.name, name))?.color ?? "gray";
}

/** Toutes les étiquettes de la bibliothèque, pour les suggestions et le menu */
export const libraryTags = () => useAppStore.getState().index?.tags ?? [];

/** Étiquettes du canvas ouvert et le nombre de cartes qui les portent, par ordre alphabétique */
export function canvasTags(scene: CanvasScene | null): { name: string; count: number }[] {
  if (!scene) return [];
  const counts = new Map<string, { name: string; count: number }>();
  for (const item of indexScene(scene).byId.values())
    for (const tag of item.tags ?? []) {
      const key = tag.toLowerCase();
      const entry = counts.get(key);
      if (entry) entry.count += 1;
      else counts.set(key, { name: tag, count: 1 });
    }
  return [...counts.values()].sort((a, b) => a.name.localeCompare(b.name));
}

/** Ajoute des étiquettes à des éléments (les conteneurs sont ignorés par Rust), puis les inscrit */
export async function addTags(ids: Id[], names: string[]) {
  const tags = names.map(normalizeTag).filter((t): t is string => t !== null);
  if (!ids.length || !tags.length) return;
  await useCanvasStore.getState().edit({ type: "setTags", ids, add: tags, remove: [] });
  const app = useAppStore.getState();
  await app.run(() => ipc.libraryRegisterTags(tags));
}

export async function removeTags(ids: Id[], names: string[]) {
  if (!ids.length || !names.length) return;
  await useCanvasStore.getState().edit({ type: "setTags", ids, add: [], remove: names });
}

/** Couleur d'une étiquette, pour toute la bibliothèque */
export function setTagColor(name: string, color: ItemColor) {
  void useAppStore.getState().run(() => ipc.librarySetTagColor(name, color));
}

/** Éléments qui peuvent porter des étiquettes (pas les conteneurs) */
export const taggable = (items: (CanvasItem | undefined)[]) =>
  items.filter((i): i is CanvasItem => !!i && i.kind !== "container" && i.kind !== "highlight");

// ── Filtre ───────────────────────────────────────────────────────────────────

interface TagState {
  /** Étiquette du filtre : les cartes qui ne l'ont pas sont estompées */
  filter: string | null;
  /** Fenêtre « Nouvelle étiquette » pour ces éléments */
  creatingFor: Id[] | null;
}

export const useTagStore = create<TagState>(() => ({ filter: null, creatingFor: null }));

export const setTagFilter = (filter: string | null) => useTagStore.setState({ filter });

// Un autre canvas : plus de filtre
useCanvasStore.subscribe((state, previous) => {
  if (state.id !== previous.id && useTagStore.getState().filter) setTagFilter(null);
});
