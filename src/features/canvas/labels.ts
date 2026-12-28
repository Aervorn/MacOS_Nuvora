import type { TFunction } from "i18next";
import i18n from "../../i18n";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { ItemColor } from "../../bindings/ItemColor";
import type { ItemKind } from "../../bindings/ItemKind";
import type { LinkDirection } from "../../bindings/LinkDirection";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { MarkdownBlock } from "../../bindings/MarkdownBlock";
import type { TextSize } from "../../bindings/TextSize";

// Noms affichés des types, couleurs et liens (`label` des énumérations en Swift), et titre court d'un élément.

export const ITEM_COLORS: ItemColor[] = ["plain", "yellow", "orange", "red", "pink", "purple", "blue", "teal", "green", "gray"];
/** Un surligneur a toujours une couleur : pas de « Neutre » */
export const HIGHLIGHT_COLORS: ItemColor[] = ITEM_COLORS.filter((c) => c !== "plain");
export const LINK_DIRECTIONS: LinkDirection[] = ["none", "forward", "backward", "both"];
export const LINK_STYLES: LinkStyle[] = ["solid", "dashed", "dotted"];
export const TEXT_SIZES: TextSize[] = ["small", "medium", "large", "huge"];

export function kindLabel(t: TFunction, kind: ItemKind): string {
  const labels: Record<ItemKind, string> = {
    note: t("Note"),
    voice: t("Note vocale"),
    image: t("Image"),
    video: t("Vidéo"),
    document: t("Document"),
    link: t("Lien web"),
    container: t("Conteneur"),
    text: t("Texte"),
    emoji: t("Émoji"),
    highlight: t("Surligneur"),
  };
  return labels[kind];
}

export function colorLabel(t: TFunction, color: ItemColor): string {
  const labels: Record<ItemColor, string> = {
    plain: t("Neutre"),
    yellow: t("Jaune"),
    orange: t("Orange"),
    red: t("Rouge"),
    pink: t("Rose"),
    purple: t("Violet"),
    blue: t("Bleu"),
    teal: t("Sarcelle"),
    green: t("Vert"),
    gray: t("Gris"),
  };
  return labels[color];
}

export function directionLabel(t: TFunction, direction: LinkDirection): string {
  const labels: Record<LinkDirection, string> = {
    none: t("Sans flèche"),
    forward: t("Vers la cible →"),
    backward: t("Vers la source ←"),
    both: t("Dans les deux sens ↔"),
  };
  return labels[direction];
}

export function textSizeLabel(t: TFunction, size: TextSize): string {
  const labels: Record<TextSize, string> = { small: t("Petit"), medium: t("Moyen"), large: t("Grand"), huge: t("Très grand") };
  return labels[size];
}

export function styleLabel(t: TFunction, style: LinkStyle): string {
  const labels: Record<LinkStyle, string> = { solid: t("Plein"), dashed: t("Tirets"), dotted: t("Pointillés") };
  return labels[style];
}

/** Titre d'une note : sa première ligne lisible, sans les marques (`NoteMarkdown::title`) */
export function noteTitle(blocks: MarkdownBlock[] | undefined): string {
  for (const block of blocks ?? []) {
    if (block.type === "task") {
      if (block.text) return block.text;
      continue;
    }
    const plain = block.text.split("\n")[0].replaceAll("**", "").replaceAll("`", "");
    if (plain) return plain;
  }
  return "";
}

/** Titre court d'un élément, pour les menus et les listes (`displayTitle`) */
export function displayTitle(t: TFunction, item: CanvasItem, blocks?: MarkdownBlock[]): string {
  switch (item.kind) {
    case "note":
    case "text":
      return noteTitle(blocks) || kindLabel(t, item.kind);
    case "emoji":
      return item.text || kindLabel(t, item.kind);
    case "container":
      return item.text || t("Sans titre");
    case "link": {
      if (item.text) return item.text;
      if (item.preview?.title) return item.preview.title;
      try {
        return item.url ? new URL(item.url).host.replace(/^www\./, "") : kindLabel(t, item.kind);
      } catch {
        return kindLabel(t, item.kind);
      }
    }
    default:
      return item.originalName ?? kindLabel(t, item.kind);
  }
}

/** Mode d'enregistrement automatique (`save.autosaveMinutes`) : 0 en continu, -1 désactivé, sinon des minutes */
export function autosaveLabel(t: TFunction, minutes: number): string {
  if (minutes === 0) return t("En continu");
  if (minutes === -1) return t("Désactivé");
  return minutes === 1 ? t("Toutes les minutes") : t("Toutes les {{count}} minutes", { count: minutes });
}

/** « 1:05 », « 1:02:03 » (comme `helpers::format_duration`) */
export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const total = Math.round(seconds);
  const [h, m, s] = [Math.floor(total / 3600), Math.floor((total % 3600) / 60), total % 60];
  const two = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

/** Taille d'un fichier, comme le Finder (unités de 1 000) */
export function fileSize(t: TFunction, bytes: number): string {
  const units = [t("octets"), t("Ko"), t("Mo"), t("Go")];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${new Intl.NumberFormat(i18n.language, { maximumFractionDigits: digits }).format(value)} ${units[unit]}`;
}
