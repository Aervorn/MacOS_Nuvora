import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { ContextMenu, type MenuEntry } from "../../ui/ContextMenu";
import { useCanvasStore } from "./canvasStore";
import { tint } from "./ItemCard";
import { HIGHLIGHT_COLORS, ITEM_COLORS, LINK_DIRECTIONS, LINK_STYLES, TEXT_SIZES, colorLabel, directionLabel, displayTitle, styleLabel, textSizeLabel } from "./labels";
import { indexScene } from "./sceneIndex";
import { exportFile, openWithDefaultApp, preview, revealFile, revealLabel } from "./media/mediaActions";
import { copyAddress, openLink, refreshPreview, showEditAddress } from "./links/linkActions";
import { togglePlayback } from "./voice/playback";
import { copyTranscript, noteFromTranscript, transcribe, useVoiceStore } from "./voice/voiceActions";
import { addTags, libraryTags, removeTags, sameTag, taggable, useTagStore } from "./tags/tags";
import { exportEntries } from "./export/exportActions";
import { showReplaceEmoji } from "./emoji/emojiActions";
import type { ItemColor } from "../../bindings/ItemColor";
import type { CanvasItem } from "../../bindings/CanvasItem";
import { useAppStore } from "../../app/store";

// Menus contextuels du canvas (`ItemMenu` et `ConnectionMenu` en Swift) et fenêtre « Libellé du lien ».
// Les actions d'un menu d'élément visent la sélection si l'élément en fait partie, sinon lui seul.

export function CanvasMenus() {
  const { t } = useTranslation();
  const menu = useCanvasStore((s) => s.menu);
  const scene = useCanvasStore((s) => s.scene);
  if (!menu || !scene) return <LinkLabelDialog />;
  const close = () => useCanvasStore.getState().closeMenu();
  const items = menu.kind === "item" ? itemMenu(t, menu.id) : linkMenu(t, menu.id);
  return (
    <>
      {items.length > 0 && <ContextMenu x={menu.x} y={menu.y} items={items} onClose={close} />}
      <LinkLabelDialog />
    </>
  );
}

/** Sous-menu des couleurs, avec la couleur actuelle cochée */
function colorMenu(t: TFunction, current: ItemColor | null, apply: (c: ItemColor) => void, colors = ITEM_COLORS): MenuEntry[] {
  return colors.map((color) => ({
    label: colorLabel(t, color),
    swatch: tint(color) ?? "var(--text-secondary)",
    checked: color === current,
    action: () => apply(color),
  }));
}

function itemMenu(t: TFunction, id: string): MenuEntry[] {
  const s = useCanvasStore.getState();
  const index = indexScene(s.scene!);
  const item = index.byId.get(id);
  if (!item) return [];
  const targets = s.targets(id);
  const colors = new Set(targets.map((tid) => index.byId.get(tid)?.color));
  const isContainer = item.kind === "container";
  const kinds = targets.map((tid) => index.byId.get(tid)?.kind);
  const highlightsOnly = kinds.every((k) => k === "highlight");

  const specific: MenuEntry[] = [];
  if (item.kind === "note")
    specific.push(
      { label: t("Modifier dans la carte"), action: () => s.beginEditing(id, "card") },
      { label: t("Ouvrir l'éditeur complet"), action: () => s.beginEditing(id, "full") },
      { label: t("Copier le Markdown"), action: () => void navigator.clipboard.writeText(item.text) },
    );
  if (item.kind === "text") {
    const texts = targets.filter((tid) => index.byId.get(tid)?.kind === "text");
    const sizes = new Set(texts.map((tid) => index.byId.get(tid)?.textSize ?? "medium"));
    specific.push(
      { label: t("Modifier le texte"), action: () => s.beginEditing(id, "card") },
      {
        label: t("Taille du texte"),
        submenu: TEXT_SIZES.map((size) => ({
          label: textSizeLabel(t, size),
          checked: sizes.size === 1 && sizes.has(size),
          action: () => s.setTextSize(texts, size),
        })),
      },
      { label: t("Copier le Markdown"), action: () => void navigator.clipboard.writeText(item.text) },
    );
  }
  if (item.kind === "emoji") specific.push({ label: t("Changer l'émoji…"), action: () => showReplaceEmoji(id) });
  if (item.kind === "image" || item.kind === "video" || item.kind === "document")
    specific.push(
      { label: t("Aperçu rapide"), action: () => preview(id) },
      { label: t("Ouvrir avec l'app par défaut"), action: () => openWithDefaultApp(id) },
    );
  if (item.kind === "voice") {
    specific.push(
      { label: t("Lire ou mettre en pause"), action: () => togglePlayback(id) },
      {
        label: item.transcript ? t("Transcrire à nouveau") : t("Transcrire"),
        disabled: useVoiceStore.getState().transcribing.has(id),
        action: () => transcribe(id),
      },
    );
    if (item.transcript)
      specific.push(
        { label: t("Copier la transcription"), action: () => copyTranscript(id) },
        { label: t("Créer une note avec la transcription"), action: () => noteFromTranscript(id) },
      );
  }
  // Actions sur le fichier (`fileActions` en Swift) ; une note vocale les a aussi
  if (item.asset && item.kind !== "link")
    specific.push(
      { label: t("Renommer…"), action: () => s.setRenamingFile(id) },
      { label: revealLabel(t), action: () => revealFile(id) },
      { label: t("Enregistrer une copie…"), action: () => void exportFile(id) },
    );
  if (item.kind === "link")
    specific.push(
      { label: t("Ouvrir dans le navigateur"), action: () => openLink(id) },
      { label: t("Copier l'adresse"), action: () => copyAddress(id) },
      { label: t("Renommer…"), action: () => s.setRenamingFile(id) },
      { label: t("Modifier l'adresse…"), action: () => showEditAddress(id) },
      { label: t("Actualiser l'aperçu"), action: () => refreshPreview(id) },
    );
  if (isContainer) {
    specific.push(
      { label: item.collapsed ? t("Développer") : t("Réduire"), action: () => void s.edit({ type: "toggleCollapse", id }) },
      { label: t("Renommer…"), action: () => s.beginEditing(id, "title") },
      { label: t("Dégrouper"), shortcut: "⇧⌘G", action: () => s.ungroup([id]) },
    );
    if (item.sharedID) specific.push({ label: t("Ne plus synchroniser"), action: () => s.detachShared(id) });
  }

  return [
    { header: targets.length > 1 ? t("{{count}} éléments", { count: targets.length }) : displayTitle(t, item, s.scene!.notes[id]) },
    ...specific,
    ...(specific.length ? ["separator" as const] : []),
    {
      label: t("Couleur"),
      submenu: colorMenu(t, colors.size === 1 ? ([...colors][0] ?? null) : null, (color) => s.setColor(targets, color), highlightsOnly ? HIGHLIGHT_COLORS : ITEM_COLORS),
    },
    ...tagMenu(t, targets.map((tid) => index.byId.get(tid))),
    ...sendMenus(t, targets),
    { label: t("Exporter la sélection"), submenu: exportEntries(t, targets) },
    ...(targets.length === 2 && !kinds.includes("highlight")
      ? [{ label: t("Relier les deux éléments"), shortcut: "⌘L", action: () => s.connectSelection() }]
      : []),
    ...(!isContainer || targets.length > 1
      ? [{ label: t("Grouper dans un conteneur"), shortcut: "⌘G", action: () => s.group(targets) }]
      : []),
    { label: t("Dupliquer"), shortcut: "⌘D", action: () => s.duplicate(targets) },
    { label: t("Premier plan"), shortcut: "⇧⌘]", action: () => s.bringToFront(targets) },
    { label: t("Arrière-plan"), shortcut: "⇧⌘[", action: () => s.sendToBack(targets) },
    "separator",
    { label: t("Supprimer"), danger: true, action: () => void s.edit({ type: "delete", ids: targets }) },
  ];
}

/** Sous-menus « Envoyer vers » (déplacer) et « Copier vers » : les autres canvas, boîte de réception d'abord */
function sendMenus(t: TFunction, ids: string[]): MenuEntry[] {
  const app = useAppStore.getState();
  const index = app.index;
  const current = useCanvasStore.getState().id;
  if (!index || !current) return [];
  const folderName = (id: string | null | undefined) => (id ? index.folders.find((f) => f.id === id)?.name : undefined);
  const others = index.canvases
    .filter((c) => c.id !== current)
    .map((c) => ({ id: c.id, label: c.id === index.inboxID ? `📥 ${c.name}` : [folderName(c.folderID), c.name].filter(Boolean).join(" / ") }))
    .sort((a, b) => (a.id === index.inboxID ? -1 : b.id === index.inboxID ? 1 : a.label.localeCompare(b.label)));
  if (!others.length) return [];
  const entries = (copy: boolean): MenuEntry[] => others.map((c) => ({ label: c.label, action: () => void app.sendItems(ids, c.id, copy) }));
  return [
    { label: t("Envoyer vers"), submenu: entries(false) },
    { label: t("Copier vers"), submenu: entries(true) },
  ];
}

/** Sous-menu « Étiquettes » : celles de la bibliothèque, cochées si toutes les cartes visées les ont ; un clic
 *  les ajoute à toutes (ou les retire si toutes les avaient). Rien si la cible n'a que des conteneurs. */
function tagMenu(t: TFunction, items: (CanvasItem | undefined)[]): MenuEntry[] {
  const cards = taggable(items);
  if (!cards.length) return [];
  const ids = cards.map((c) => c.id);
  const entries: MenuEntry[] = libraryTags().map((tag) => {
    const all = cards.every((c) => c.tags?.some((x) => sameTag(x, tag.name)));
    return {
      label: tag.name,
      swatch: tint(tag.color) ?? undefined,
      checked: all,
      action: () => void (all ? removeTags(ids, [tag.name]) : addTags(ids, [tag.name])),
    };
  });
  return [
    {
      label: t("Étiquettes"),
      submenu: [
        ...entries,
        ...(entries.length ? (["separator"] as MenuEntry[]) : []),
        { label: t("Nouvelle étiquette…"), action: () => useTagStore.setState({ creatingFor: ids }) },
      ],
    },
  ];
}

function linkMenu(t: TFunction, id: string): MenuEntry[] {
  const s = useCanvasStore.getState();
  const visible = s.scene!.connections.find((c) => c.link.id === id);
  if (!visible) return [];
  const link = visible.link;
  return [
    {
      label: t("Sens"),
      submenu: LINK_DIRECTIONS.map((direction) => ({
        label: directionLabel(t, direction),
        checked: direction === link.direction,
        action: () => s.updateLink(id, { direction }),
      })),
    },
    { label: t("Inverser le sens"), action: () => s.reverseLink(id) },
    {
      label: t("Trait"),
      submenu: LINK_STYLES.map((style) => ({
        label: styleLabel(t, style),
        checked: style === link.style,
        action: () => s.updateLink(id, { style }),
      })),
    },
    { label: t("Couleur"), submenu: colorMenu(t, link.color, (color) => s.updateLink(id, { color })) },
    { label: link.label ? t("Modifier le libellé…") : t("Ajouter un libellé…"), action: () => s.editLinkLabel(id) },
    ...(link.fromSide || link.toSide ? [{ label: t("Ancrage automatique"), action: () => s.autoAnchor(id) }] : []),
    "separator",
    { label: t("Supprimer le lien"), danger: true, action: () => void s.edit({ type: "deleteConnection", id }) },
  ];
}

/** Fenêtre « Libellé du lien » (alerte en Swift) */
function LinkLabelDialog() {
  const { t } = useTranslation();
  const id = useCanvasStore((s) => s.labelEditing);
  const current = useCanvasStore((s) => s.scene?.connections.find((c) => c.link.id === s.labelEditing)?.link.label ?? "");
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!id) return;
    setText(current);
    // Après le relâchement du double-clic, qui ôterait la sélection
    const timer = setTimeout(() => {
      input.current?.focus();
      input.current?.select();
    }, 80);
    return () => clearTimeout(timer);
    // Seulement à l'ouverture (le libellé actuel ne doit pas écraser la saisie)
  }, [id]);

  if (!id) return null;
  const s = useCanvasStore.getState();
  const close = () => s.editLinkLabel(null);
  const save = () => {
    if (text.trim() !== current) s.updateLink(id, { label: text });
    close();
  };

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <form
        className="dialog"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            close();
          }
        }}
      >
        <h3>{t("Libellé du lien")}</h3>
        <input ref={input} value={text} placeholder={t("Libellé")} onChange={(e) => setText(e.target.value)} />
        <div className="dialog-buttons">
          <button type="button" onClick={close}>
            {t("Annuler")}
          </button>
          <button type="submit" className="primary">
            {t("OK")}
          </button>
        </div>
      </form>
    </div>
  );
}
