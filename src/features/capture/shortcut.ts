// Raccourcis de capture (décembre 2026) : lus au clavier dans les réglages, enregistrés au format de
// `tauri-plugin-global-shortcut` (`control+alt+super+KeyN`), affichés à la façon de macOS (⌃⌥⌘N).

import i18n from "../../i18n";

const MODIFIERS: [string, string][] = [
  ["control", "⌃"],
  ["alt", "⌥"],
  ["shift", "⇧"],
  ["super", "⌘"],
];

/** Touches qui ont un nom plutôt qu'un symbole : traduites */
const KEY_NAMES: Record<string, () => string> = { Space: () => i18n.t("Espace") };

const KEY_SYMBOLS: Record<string, string> = {
  Enter: "↩",
  Tab: "⇥",
  Backspace: "⌫",
  Delete: "⌦",
  Escape: "⎋",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  Backslash: "\\",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

/** Touches seules qui ne font pas un raccourci */
const MODIFIER_CODES = new Set(["MetaLeft", "MetaRight", "AltLeft", "AltRight", "ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "CapsLock", "Fn"]);

/** Raccourci tapé (`null` : seulement des touches de modification, ou aucune) */
export function shortcutFromEvent(e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): string | null {
  if (MODIFIER_CODES.has(e.code) || !e.code) return null;
  const mods = [e.ctrlKey && "control", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "super"].filter(Boolean);
  if (!mods.length) return null;
  return [...mods, e.code].join("+");
}

/** « control+alt+super+KeyN » → « ⌃⌥⌘N » ; vide : chaîne vide */
export function displayShortcut(shortcut: string): string {
  if (!shortcut.trim()) return "";
  const parts = shortcut.split("+").map((p) => p.trim());
  const lower = parts.map((p) => p.toLowerCase());
  const mods = MODIFIERS.filter(([name]) => lower.includes(name) || (name === "super" && (lower.includes("cmd") || lower.includes("command"))))
    .map(([, symbol]) => symbol)
    .join("");
  const key = parts.find((p) => !["control", "ctrl", "alt", "option", "shift", "super", "cmd", "command"].includes(p.toLowerCase())) ?? "";
  const label = key.startsWith("Key") ? key.slice(3) : key.startsWith("Digit") ? key.slice(5) : (KEY_NAMES[key]?.() ?? KEY_SYMBOLS[key] ?? key);
  return mods + (label.length === 1 ? label.toUpperCase() : label);
}
