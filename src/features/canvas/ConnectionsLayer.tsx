import { memo } from "react";
import type { LinkStyle } from "../../bindings/LinkStyle";
import type { VisibleConnection } from "../../bindings/VisibleConnection";
import type { Id } from "../../bindings/Id";
import { anchoredCurve, box, curvePath, intersects, linkShape, pointAt, union, type Box } from "./geometry";
import { tint } from "./ItemCard";

// Les liens entre éléments (`ConnectionsLayer` en Swift), dessinés en SVG dans le calque du canvas, sous
// les cartes et au-dessus des conteneurs. Les épaisseurs et les flèches sont données à l'écran comme en
// Swift (trait de 1 à 3 points, flèche de 10 à 22 points), d'où les divisions par le zoom.

interface Props {
  connections: VisibleConnection[];
  zoom: number;
  /** Zone du canvas à dessiner (vue + marge) */
  area: Box;
  /** Cadres provisoires des éléments en cours de déplacement ou de redimensionnement */
  frames: Map<Id, Box> | null;
  selected: Id | null;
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

export const ConnectionsLayer = memo(function ConnectionsLayer({ connections, zoom, area, frames, selected }: Props) {
  // Traits fins (DA de décembre 2026 ; Swift : 1,6 et 14)
  const baseWidth = Math.max(1, Math.min(2.4, 1.25 * zoom));
  const arrow = Math.max(9, Math.min(18, 11 * zoom)) / zoom;
  /** Zone cliquable le long du trait (au moins 14 points d'écran, comme en Swift) */
  const hitWidth = Math.max(14, baseWidth + 10) / zoom;
  const drawn = connections
    .map((c) => ({ c, from: frames?.get(c.fromID) ?? box(c.from), to: frames?.get(c.toID) ?? box(c.to) }))
    .filter(({ from, to }) => intersects(union(from, to), area));

  return (
    <>
      <svg className="links" width="1" height="1" aria-hidden>
        {drawn.map(({ c, from, to }) => {
          const isSelected = c.link.id === selected;
          const color = isSelected ? "var(--accent)" : (tint(c.link.color) ?? "var(--link-plain)");
          const width = (baseWidth * (isSelected ? 1.3 : 1)) / zoom;
          const { direction } = c.link;
          const curve = anchoredCurve(from, to, c.fromSide, c.toSide, 30 / zoom);
          const shape = linkShape(
            curve,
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
              <path className="link-hit" d={curvePath(curve)} fill="none" stroke="transparent" strokeWidth={hitWidth} data-link-id={c.link.id} />
            </g>
          );
        })}
      </svg>
      {drawn
        .filter(({ c }) => c.link.label)
        .map(({ c, from, to }) => {
          const mid = pointAt(anchoredCurve(from, to, c.fromSide, c.toSide, 30 / zoom), 0.5);
          return (
            <div key={c.link.id} className="link-label" style={{ transform: `translate(${mid.x}px, ${mid.y}px) translate(-50%, -50%)` }}>
              {c.link.label}
            </div>
          );
        })}
    </>
  );
});
