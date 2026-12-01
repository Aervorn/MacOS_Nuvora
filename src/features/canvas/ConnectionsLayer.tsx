import { memo } from "react";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { VisibleConnection } from "../../bindings/VisibleConnection";
import { box, connectionCurve, intersects, linkShape, pointAt, union, type Box } from "./geometry";
import { tint } from "./ItemCard";

// Les liens entre éléments (`ConnectionsLayer` en Swift), dessinés en SVG dans le calque du canvas, sous
// les cartes et au-dessus des conteneurs. Les épaisseurs et les flèches sont données à l'écran comme en
// Swift (trait de 1 à 3 points, flèche de 10 à 22 points), d'où les divisions par le zoom.

interface Props {
  connections: VisibleConnection[];
  zoom: number;
  /** Zone du canvas à dessiner (vue + marge) */
  area: Box;
}

/** Pointillés à l'écran, convertis dans le canvas */
function dash(style: LinkStyle, width: number): string | undefined {
  switch (style) {
    case "dashed":
      return `${width * 4} ${width * 3.5}`;
    case "dotted":
      return `0.01 ${width * 2.6}`;
    default:
      return undefined;
  }
}

export const ConnectionsLayer = memo(function ConnectionsLayer({ connections, zoom, area }: Props) {
  const width = Math.max(1, Math.min(3, 1.6 * zoom)) / zoom;
  const arrow = Math.max(10, Math.min(22, 14 * zoom)) / zoom;
  const drawn = connections
    .map((c) => ({ c, from: box(c.from), to: box(c.to) }))
    .filter(({ from, to }) => intersects(union(from, to), area));

  return (
    <>
      <svg className="links" width="1" height="1" aria-hidden>
        {drawn.map(({ c, from, to }) => {
          const color = tint(c.link.color) ?? "var(--link-plain)";
          const { direction } = c.link;
          const shape = linkShape(
            connectionCurve(from, to, 30 / zoom),
            arrow,
            direction === "backward" || direction === "both",
            direction === "forward" || direction === "both",
          );
          return (
            <g key={c.link.id} fill={color} stroke={color}>
              <path
                d={shape.line}
                fill="none"
                strokeWidth={width}
                strokeLinecap="round"
                strokeDasharray={dash(c.link.style, width)}
              />
              {shape.endArrow && <path d={shape.endArrow} stroke="none" />}
              {shape.startArrow && <path d={shape.startArrow} stroke="none" />}
            </g>
          );
        })}
      </svg>
      {drawn
        .filter(({ c }) => c.link.label)
        .map(({ c, from, to }) => {
          const mid = pointAt(connectionCurve(from, to, 30 / zoom), 0.5);
          return (
            <div key={c.link.id} className="link-label" style={{ transform: `translate(${mid.x}px, ${mid.y}px) translate(-50%, -50%)` }}>
              {c.link.label}
            </div>
          );
        })}
    </>
  );
});
