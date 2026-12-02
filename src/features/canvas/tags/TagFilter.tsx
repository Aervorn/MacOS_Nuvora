import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Tag, X } from "lucide-react";
import { ContextMenu } from "../../../ui/ContextMenu";
import { tint } from "../ItemCard";
import { useCanvasStore } from "../canvasStore";
import { canvasTags, setTagFilter, tagColor, useTagStore } from "./tags";

// Filtre par étiquette, dans l'en-tête du canvas : un bouton (les étiquettes du canvas, avec leur nombre de
// cartes) et, quand le filtre est actif, une pastille pour l'enlever.

export function TagFilter() {
  const { t } = useTranslation();
  const filter = useTagStore((s) => s.filter);
  const scene = useCanvasStore((s) => s.scene);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const tags = canvasTags(scene);
  if (!tags.length && !filter) return null;

  return (
    <>
      {filter ? (
        <button
          className="tag-filter-active"
          style={{ "--tag": tint(tagColor(filter)) ?? "var(--item-gray)" } as React.CSSProperties}
          title={t("Enlever le filtre")}
          onClick={() => setTagFilter(null)}
        >
          <Tag size={12} />
          {filter}
          <X size={12} />
        </button>
      ) : (
        <button
          className="icon-button header-icon"
          title={t("Filtrer par étiquette")}
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            setMenu({ x: r.left, y: r.bottom + 6 });
          }}
        >
          <Tag size={15} strokeWidth={1.75} />
        </button>
      )}
      {menu && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          onClose={() => setMenu(null)}
          items={[
            { header: t("Filtrer par étiquette") },
            ...tags.map((tag) => ({
              label: `${tag.name}  ·  ${tag.count}`,
              swatch: tint(tagColor(tag.name)) ?? "var(--item-gray)",
              action: () => setTagFilter(tag.name),
            })),
          ]}
        />
      )}
    </>
  );
}
