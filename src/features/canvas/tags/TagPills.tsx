import { useAppStore } from "../../../app/store";
import { tint } from "../ItemCard";
import { sameTag } from "./tags";

// Étiquettes d'une carte : pastilles de la couleur de chaque étiquette. `overlay` : posées sur une image ou une
// vidéo, sur un fond qui reste lisible.

export function TagPills({ tags, overlay }: { tags: string[] | undefined; overlay?: boolean }) {
  const library = useAppStore((s) => s.index?.tags);
  if (!tags?.length) return null;
  return (
    <div className={`tag-pills${overlay ? " overlay" : ""}`}>
      {tags.map((tag) => {
        const color = library?.find((t) => sameTag(t.name, tag))?.color ?? "gray";
        return (
          <span key={tag} className="tag-pill" style={{ "--tag": tint(color) ?? "var(--item-gray)" } as React.CSSProperties}>
            {tag}
          </span>
        );
      })}
    </div>
  );
}
