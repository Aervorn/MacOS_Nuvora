import type { TFunction } from "i18next";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { ItemColor } from "../../bindings/ItemColor";
import type { ItemKind } from "../../bindings/ItemKind";
import type { LinkDirection } from "../../bindings/LinkDirection";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { MarkdownBlock } from "../../bindings/MarkdownBlock";

// Noms affichés des types, couleurs et liens (`label` des énumérations en Swift), et titre court d'un élément.

export const ITEM_COLORS: ItemColor[] = ["plain", "yellow", "orange", "red", "pink", "purple", "blue", "teal", "green", "gray"];
export const LINK_DIRECTIONS: LinkDirection[] = ["none", "forward", "backward", "both"];
export const LINK_STYLES: LinkStyle[] = ["solid", "dashed", "dotted"];

export function kindLabel(t: TFunction, kind: ItemKind): string {
  const labels: Record<ItemKind, string> = {
    note: t("Note"),
    voice: t("Note vocale"),
    image: t("Image"),
    video: t("Vidéo"),
    document: t("Document"),
    link: t("Lien web"),
    container: t("Conteneur"),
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
      return noteTitle(blocks) || kindLabel(t, item.kind);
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
