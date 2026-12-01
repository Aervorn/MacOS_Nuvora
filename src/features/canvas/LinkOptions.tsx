import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronUp } from "lucide-react";
import type { ItemColor } from "../../bindings/ItemColor";
import type { LinkDirection } from "../../bindings/LinkDirection";
import type { LinkStyle } from "../../bindings/LinkStyle";
import { useCanvasStore } from "./canvasStore";
import { tint } from "./ItemCard";
import { ITEM_COLORS, LINK_DIRECTIONS, LINK_STYLES, colorLabel, directionLabel, styleLabel } from "./labels";

// Type des liens, dans la barre flottante (`linkOptions` de `CanvasToolbar.swift`) : celui du lien
// sélectionné, sinon celui des prochains liens. Un choix s'applique aux deux.

export function LinkOptions() {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const defaults = useCanvasStore((s) => s.linkDefaults);
  const selected = useCanvasStore((s) =>
    s.selectedLink ? s.scene?.connections.find((c) => c.link.id === s.selectedLink)?.link : undefined,
  );
  const current = { direction: selected?.direction ?? defaults.direction, style: selected?.style ?? defaults.style, color: selected?.color ?? defaults.color };
  const s = useCanvasStore.getState;

  // Fermé au clic ailleurs et avec Échap
  useEffect(() => {
    if (!open) return;
    const close = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    // `pointerdown` et pas `mousedown` : le canvas bloque le comportement par défaut de ses appuis, ce qui
    // empêche WebKit d'envoyer `mousedown`
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("keydown", key, true);
    };
  }, [open]);

  return (
    <div className="link-options" ref={ref}>
      <button className="link-options-button" title={t("Type de lien : sens, trait et couleur")} onClick={() => setOpen(!open)}>
        <LinkSample {...current} />
        <ChevronUp size={10} strokeWidth={3} className="muted" />
      </button>
      {open && (
        <div className="link-options-panel">
          <strong>{selected ? t("Lien sélectionné") : t("Prochains liens")}</strong>

          <span className="link-options-label">{t("Sens")}</span>
          <div className="segmented wide">
            {LINK_DIRECTIONS.map((direction) => (
              <button
                key={direction}
                className={direction === current.direction ? "selected" : ""}
                title={directionLabel(t, direction)}
                onClick={() => s().setLinkDefaults({ direction })}
              >
                <LinkSample direction={direction} style="solid" color="plain" small />
              </button>
            ))}
          </div>

          <span className="link-options-label">{t("Trait")}</span>
          <div className="segmented wide">
            {LINK_STYLES.map((style) => (
              <button key={style} className={style === current.style ? "selected" : ""} onClick={() => s().setLinkDefaults({ style })}>
                {styleLabel(t, style)}
              </button>
            ))}
          </div>

          <span className="link-options-label">{t("Couleur")}</span>
          <div className="link-options-colors">
            {ITEM_COLORS.map((color) => (
              <button
                key={color}
                className={`color-dot ${color === current.color ? "selected" : ""}`}
                style={{ background: tint(color) ?? "var(--text-secondary)" }}
                title={colorLabel(t, color)}
                onClick={() => s().setLinkDefaults({ color })}
              />
            ))}
          </div>

          <div className="link-options-separator" />
          {selected ? (
            <div className="link-options-actions">
              <button
                onClick={() => {
                  setOpen(false);
                  s().editLinkLabel(selected.id);
                }}
              >
                {selected.label ? t("Modifier le libellé…") : t("Ajouter un libellé…")}
              </button>
              <button onClick={() => s().reverseLink(selected.id)}>{t("Inverser le sens")}</button>
            </div>
          ) : (
            <p className="muted link-options-hint">
              {t(
                "Ces réglages s'appliquent aux liens que tu vas tracer. Sélectionne un lien pour le modifier ; double-clique dessus pour lui donner un libellé.",
              )}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

/** Petit dessin d'un lien : sens, trait et couleur (`LinkSample`) */
export function LinkSample({
  direction,
  style,
  color,
  small,
}: {
  direction: LinkDirection;
  style: LinkStyle;
  color: ItemColor;
  small?: boolean;
}) {
  const [w, h] = small ? [28, 12] : [44, 16];
  const y = h / 2;
  const stroke = tint(color) ?? "currentColor";
  const dash = style === "dashed" ? "4 3.5" : style === "dotted" ? "0.01 3.2" : undefined;
  const head = (x: number, dir: 1 | -1) => `M${x} ${y}L${x - dir * 6} ${y - 3.5}L${x - dir * 6} ${y + 3.5}Z`;
  const atEnd = direction === "forward" || direction === "both";
  const atStart = direction === "backward" || direction === "both";
  return (
    <svg width={w} height={h} className="link-sample" aria-hidden>
      <line
        x1={atStart ? 6 : 2}
        x2={atEnd ? w - 6 : w - 2}
        y1={y}
        y2={y}
        stroke={stroke}
        strokeWidth={1.6}
        strokeLinecap="round"
        strokeDasharray={dash}
      />
      {atEnd && <path d={head(w - 1, 1)} fill={stroke} />}
      {atStart && <path d={head(1, -1)} fill={stroke} />}
    </svg>
  );
}
