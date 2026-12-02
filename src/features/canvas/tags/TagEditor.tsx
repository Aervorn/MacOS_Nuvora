import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { useAppStore } from "../../../app/store";
import { ContextMenu, type MenuEntry } from "../../../ui/ContextMenu";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import type { LibraryTag } from "../../../bindings/LibraryTag";
import { tint } from "../ItemCard";
import { ITEM_COLORS, colorLabel } from "../labels";
import { addTags, normalizeTag, removeTags, sameTag, setTagColor, setTagFilter, useTagStore } from "./tags";

// Étiquettes dans le panneau de détails : les pastilles (× pour retirer, clic pour la couleur et le filtre) et un
// champ qui propose les étiquettes de la bibliothèque. Entrée ajoute, ⌫ dans le champ vide retire la dernière.

const NO_TAGS: LibraryTag[] = [];

export function TagEditor({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  const library = useAppStore((s) => s.index?.tags ?? NO_TAGS);
  const [text, setText] = useState("");
  const [focused, setFocused] = useState(false);
  const [highlight, setHighlight] = useState(-1);
  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuEntry[] } | null>(null);
  const tags = item.tags ?? [];

  const query = (normalizeTag(text) ?? "").toLowerCase();
  const suggestions = library
    .filter((l) => !tags.some((tag) => sameTag(tag, l.name)) && (!query || l.name.toLowerCase().includes(query)))
    .slice(0, 8);
  useEffect(() => setHighlight(-1), [text]);

  const add = (name: string) => {
    if (normalizeTag(name)) void addTags([item.id], [name]);
    setText("");
  };

  const pillMenu = (e: React.MouseEvent, tag: string) => {
    const current = library.find((l) => sameTag(l.name, tag))?.color ?? "gray";
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        { header: tag },
        ...ITEM_COLORS.filter((c) => c !== "plain").map((color) => ({
          label: colorLabel(t, color),
          swatch: tint(color) ?? undefined,
          checked: color === current,
          action: () => setTagColor(tag, color),
        })),
        "separator",
        { label: t("Filtrer le canvas par cette étiquette"), action: () => setTagFilter(tag) },
        { label: t("Retirer l'étiquette"), danger: true, action: () => void removeTags([item.id], [tag]) },
      ],
    });
  };

  return (
    <div className="tag-editor">
      <div className="tag-editor-field">
        {tags.map((tag) => {
          const color = library.find((l) => sameTag(l.name, tag))?.color ?? "gray";
          return (
            <span
              key={tag}
              className="tag-pill editable"
              style={{ "--tag": tint(color) ?? "var(--item-gray)" } as React.CSSProperties}
              title={t("Couleur, filtre")}
              onClick={(e) => pillMenu(e, tag)}
              onContextMenu={(e) => {
                e.preventDefault();
                pillMenu(e, tag);
              }}
            >
              {tag}
              <button
                className="tag-pill-remove"
                title={t("Retirer l'étiquette")}
                onClick={(e) => {
                  e.stopPropagation();
                  void removeTags([item.id], [tag]);
                }}
              >
                <X size={10} strokeWidth={2.5} />
              </button>
            </span>
          );
        })}
        <input
          className="tag-editor-input"
          value={text}
          placeholder={tags.length ? "" : t("Ajouter une étiquette…")}
          spellCheck={false}
          onChange={(e) => setText(e.target.value)}
          onFocus={() => setFocused(true)}
          onBlur={() => setTimeout(() => setFocused(false), 120)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || (e.key === "," && text.trim())) {
              e.preventDefault();
              add(highlight >= 0 && suggestions[highlight] ? suggestions[highlight].name : text);
            } else if (e.key === "Backspace" && !text && tags.length) {
              void removeTags([item.id], [tags[tags.length - 1]]);
            } else if (e.key === "ArrowDown" && suggestions.length) {
              e.preventDefault();
              setHighlight((h) => (h + 1) % suggestions.length);
            } else if (e.key === "ArrowUp" && suggestions.length) {
              e.preventDefault();
              setHighlight((h) => (h <= 0 ? suggestions.length - 1 : h - 1));
            } else if (e.key === "Escape") {
              e.stopPropagation();
              setText("");
              e.currentTarget.blur();
            }
          }}
        />
      </div>
      {focused && suggestions.length > 0 && (
        <div className="tag-suggestions">
          {suggestions.map((s, i) => (
            <button
              key={s.name}
              className={i === highlight ? "highlighted" : ""}
              onMouseDown={(e) => {
                e.preventDefault();
                add(s.name);
              }}
            >
              <span className="tag-dot" style={{ background: tint(s.color) ?? "var(--item-gray)" }} />
              {s.name}
            </button>
          ))}
        </div>
      )}
      {menu && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
    </div>
  );
}

/** Fenêtre « Nouvelle étiquette » (menu contextuel, pour une ou plusieurs cartes) */
export function NewTagDialog() {
  const { t } = useTranslation();
  const ids = useTagStore((s) => s.creatingFor);
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!ids) return;
    setText("");
    const timer = setTimeout(() => input.current?.focus(), 60);
    return () => clearTimeout(timer);
  }, [ids]);

  if (!ids) return null;
  const close = () => useTagStore.setState({ creatingFor: null });
  const valid = normalizeTag(text) !== null;

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <form
        className="dialog"
        onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          void addTags(ids, [text]);
          close();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            close();
          }
        }}
      >
        <h3>{t("Nouvelle étiquette")}</h3>
        <input ref={input} value={text} placeholder={t("Nom de l'étiquette")} spellCheck={false} onChange={(e) => setText(e.target.value)} />
        <div className="dialog-buttons">
          <button type="button" onClick={close}>
            {t("Annuler")}
          </button>
          <button type="submit" className="primary" disabled={!valid}>
            {t("Ajouter")}
          </button>
        </div>
      </form>
    </div>
  );
}
