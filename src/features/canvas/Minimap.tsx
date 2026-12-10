import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCanvasStore } from "./canvasStore";
import { box, inset, union, visibleWorld, type Box } from "./geometry";
import { tint } from "./ItemCard";

// Miniature en bas à droite (`MinimapView` en Swift) : tout le contenu et la zone affichée ; cliquer ou
// glisser centre la vue sur ce point.

const WIDTH = 190;
const HEIGHT = 128;

export function Minimap({ raised }: { raised: boolean }) {
  const { t } = useTranslation();
  const scene = useCanvasStore((s) => s.scene);
  const viewport = useCanvasStore((s) => s.viewport);
  const viewSize = useCanvasStore((s) => s.viewSize);
  const centerOn = useCanvasStore((s) => s.centerOn);
  /** Zone représentée, figée pendant qu'on glisse pour que le repère ne bouge pas sous le curseur */
  const [dragWorld, setDragWorld] = useState<Box | null>(null);
  const pointer = useRef<number | null>(null);

  if (!scene || viewSize.width <= 0) return null;

  const visible = visibleWorld(viewport, viewSize);
  const content = scene.bounds ? box(scene.bounds) : visible;
  let world = inset(union(content, visible), -40, -40);
  if (!(world.width > 0 && world.height > 0)) world = { x: 0, y: 0, width: 1, height: 1 };
  if (dragWorld) world = dragWorld;

  const scale = Math.min(WIDTH / world.width, HEIGHT / world.height);
  const originX = (WIDTH - world.width * scale) / 2 - world.x * scale;
  const originY = (HEIGHT - world.height * scale) / 2 - world.y * scale;
  const map = (r: Box) => ({ x: r.x * scale + originX, y: r.y * scale + originY, width: r.width * scale, height: r.height * scale });

  const moveTo = (e: React.PointerEvent) => {
    const rect = e.currentTarget.getBoundingClientRect();
    centerOn({ x: (e.clientX - rect.left - originX) / scale, y: (e.clientY - rect.top - originY) / scale });
  };

  const frame = map(visible);

  return (
    <div className={`minimap ${raised ? "raised" : ""}`} title={t("Miniature : clique ou glisse pour te déplacer")}>
      <svg
        width={WIDTH}
        height={HEIGHT}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          pointer.current = e.pointerId;
          setDragWorld(world);
          moveTo(e);
        }}
        onPointerMove={(e) => {
          if (pointer.current === e.pointerId) moveTo(e);
        }}
        onPointerUp={() => {
          pointer.current = null;
          setDragWorld(null);
        }}
        onPointerCancel={() => {
          pointer.current = null;
          setDragWorld(null);
        }}
      >
        {scene.containers.map((item) => {
          const r = map(box(item.frame));
          const color = tint(item.color) ?? "var(--text-tertiary)";
          return (
            <rect
              key={item.id}
              {...r}
              rx={2}
              fill={color}
              fillOpacity={0.12}
              stroke={color}
              strokeOpacity={0.6}
              strokeWidth={1}
            />
          );
        })}
        {scene.items.map((item) => {
          const r = map(box(item.frame));
          return (
            <rect
              key={item.id}
              x={r.x}
              y={r.y}
              width={Math.max(r.width, 2)}
              height={Math.max(r.height, 2)}
              rx={1}
              fill={tint(item.color) ?? "var(--text-tertiary)"}
              fillOpacity={item.kind === "highlight" ? 0.4 : 0.85}
            />
          );
        })}
        <rect {...frame} rx={2} className="minimap-frame" />
      </svg>
    </div>
  );
}
