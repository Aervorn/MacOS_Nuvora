import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { useAppStore } from "../../app/store";
import { ipc } from "../../lib/ipc";
import type { ItemColor } from "../../bindings/ItemColor";
import { ITEM_COLORS, colorLabel } from "../canvas/labels";
import { CanvasIcon, DEFAULT_SYMBOL, EMOJIS, SYMBOLS, tintOf } from "./canvasIcons";

/** Dernier caractère visible d'un texte (un emoji composé compte pour un) */
function lastGrapheme(text: string): string | null {
  const parts = [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text)].map((s) => s.segment);
  const last = parts.at(-1);
  return last && last.trim() ? last : null;
}

/** Choix de l'icône d'un canvas (`IconPicker.swift`) : symboles teintés, emoji, ou une image à soi. Chaque choix
 *  s'applique tout de suite. */
export function IconPicker() {
  const { t } = useTranslation();
  const id = useAppStore((s) => s.iconPicker);
  const entry = useAppStore((s) => s.index?.canvases.find((c) => c.id === s.iconPicker));
  const run = useAppStore((s) => s.run);
  const close = () => useAppStore.getState().pickIcon(null);
  const [custom, setCustom] = useState("");

  useEffect(() => {
    if (!id) return;
    setCustom("");
    const key = (e: KeyboardEvent) => {
      if (e.code === "Escape" || (e.code === "Enter" && !(e.target as HTMLElement).closest("input"))) {
        e.preventDefault();
        e.stopPropagation();
        useAppStore.getState().pickIcon(null);
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [id]);

  if (!id || !entry) return null;

  const setIcon = (icon: string | null) => run(() => ipc.canvasSetIcon(id, icon));
  const setColor = (color: ItemColor) => run(() => ipc.canvasSetColor(id, color === "plain" ? null : color));
  const reset = () =>
    run(async () => {
      await ipc.canvasSetIcon(id, null);
      await ipc.canvasSetColor(id, null);
    });

  const chooseImage = async () => {
    const path = await open({
      multiple: false,
      directory: false,
      title: t("Choisir une image"),
      filters: [{ name: t("Images"), extensions: ["png", "jpg", "jpeg", "gif", "webp", "heic", "svg"] }],
    });
    if (typeof path === "string") await run(() => ipc.canvasImportIcon(id, path));
  };

  const color = entry.color ?? "plain";
  const symbolTint = tintOf(entry.color) ?? "var(--text)";

  return (
    <div className="dialog-backdrop" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div className="dialog icon-picker" role="dialog" aria-label={t("Choisir une icône")}>
        <div className="icon-picker-header">
          <CanvasIcon icon={entry.icon} color={entry.color} size={22} />
          <h3>{entry.name}</h3>
          <button className="button" onClick={() => void reset()}>
            {t("Icône par défaut")}
          </button>
        </div>

        <div className="icon-picker-body">
          <div className="icon-picker-title">{t("Symboles")}</div>
          <div className="icon-picker-colors">
            {ITEM_COLORS.map((c) => (
              <button
                key={c}
                className={`color-dot small ${c === color ? "selected" : ""}`}
                style={{ background: tintOf(c) ?? "var(--text-secondary)" }}
                title={colorLabel(t, c)}
                onClick={() => void setColor(c)}
              />
            ))}
          </div>
          <div className="icon-grid">
            {SYMBOLS.map(([name, Icon]) => {
              const selected = (entry.icon ?? DEFAULT_SYMBOL) === name;
              return (
                <button key={name} className={`icon-cell ${selected ? "selected" : ""}`} onClick={() => void setIcon(name)}>
                  <Icon size={17} strokeWidth={1.75} style={{ color: symbolTint }} />
                </button>
              );
            })}
          </div>

          <div className="icon-picker-title">{t("Emoji")}</div>
          <div className="icon-grid">
            {EMOJIS.map((emoji) => (
              <button
                key={emoji}
                className={`icon-cell emoji ${entry.icon === `emoji:${emoji}` ? "selected" : ""}`}
                onClick={() => void setIcon(`emoji:${emoji}`)}
              >
                {emoji}
              </button>
            ))}
          </div>
          <div className="icon-picker-row">
            <input
              className="text-field"
              placeholder={t("Un autre emoji")}
              value={custom}
              onChange={(e) => {
                setCustom(e.target.value);
                // Le dernier caractère saisi devient l'icône
                const last = lastGrapheme(e.target.value);
                if (last) void setIcon(`emoji:${last}`);
              }}
            />
            <span className="muted small">{t("Clique dans le champ, puis ⌃⌘Espace pour choisir parmi tous les emoji.")}</span>
          </div>

          <div className="icon-picker-title">{t("Image personnelle")}</div>
          <div className="icon-picker-row">
            <button className="button" onClick={() => void chooseImage()}>
              {t("Choisir une image…")}
            </button>
            <span className="muted small">{t("PNG, JPEG ou SVG. L'image est copiée dans le dossier de Nuvora.")}</span>
          </div>
        </div>

        <div className="dialog-buttons">
          <button className="primary" onClick={close}>
            {t("Terminé")}
          </button>
        </div>
      </div>
    </div>
  );
}
