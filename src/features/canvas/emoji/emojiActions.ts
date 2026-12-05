import { create } from "zustand";
import type { Id } from "../../../bindings/Id";
import { setOnActivateEmoji, useCanvasStore } from "../canvasStore";
import type { Point } from "../geometry";

// Émojis posés sur le canvas (décembre 2026) : sélecteur intégré pour en ajouter un, ou pour remplacer celui
// d'un élément (double-clic dessus). Les derniers choisis sont gardés dans le WebView (`localStorage`).

const RECENT_KEY = "nuvora.recentEmojis";
const RECENT_COUNT = 24;

interface EmojiState {
  picker: { mode: "add"; at?: Point } | { mode: "replace"; id: Id } | null;
  recent: string[];
}

function readRecent(): string[] {
  try {
    const value = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter((v): v is string => typeof v === "string").slice(0, RECENT_COUNT) : [];
  } catch {
    return [];
  }
}

export const useEmojiStore = create<EmojiState>(() => ({ picker: null, recent: readRecent() }));

export const showEmojiPicker = (at?: Point) => useEmojiStore.setState({ picker: { mode: "add", at } });
export const showReplaceEmoji = (id: Id) => useEmojiStore.setState({ picker: { mode: "replace", id } });
export const closeEmojiPicker = () => useEmojiStore.setState({ picker: null });

/** Émoji choisi : posé sur le canvas, ou à la place de celui de l'élément */
export function chooseEmoji(emoji: string) {
  const { picker, recent } = useEmojiStore.getState();
  if (!picker) return;
  const next = [emoji, ...recent.filter((e) => e !== emoji)].slice(0, RECENT_COUNT);
  useEmojiStore.setState({ picker: null, recent: next });
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // Stockage indisponible : les récents restent pour cette session
  }
  const canvas = useCanvasStore.getState();
  if (picker.mode === "add") void canvas.addEmoji(emoji, picker.at);
  else void canvas.edit({ type: "setText", id: picker.id, text: emoji });
}

setOnActivateEmoji((id) => showReplaceEmoji(id));
