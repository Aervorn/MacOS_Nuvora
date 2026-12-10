import { useTranslation } from "react-i18next";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { Id } from "../../bindings/Id";
import type { LinkSide } from "../../bindings/LinkSide";
import { useCanvasStore } from "./canvasStore";
import { LINK_SIDES, anchorPoint, anchoredCurve, box, linkShape, maxX, maxY, midX, midY, type Box } from "./geometry";
import { indexScene } from "./sceneIndex";
import type { Guides } from "./guides";

// Ce qui se dessine par-dessus les éléments, dans le calque du canvas : cadre de sélection, poignées de
// taille (`ResizeHandles`), poignées « + » pour tirer un lien (`ConnectHandle`), lien en cours, élément ou
// conteneur visé. Les tailles sont données à l'écran comme en Swift, d'où les divisions par le zoom.

const EDGES: { dx: -1 | 0 | 1; dy: -1 | 0 | 1; cursor: string }[] = [
  { dx: -1, dy: -1, cursor: "nwse-resize" },
  { dx: 1, dy: -1, cursor: "nesw-resize" },
  { dx: -1, dy: 1, cursor: "nesw-resize" },
  { dx: 1, dy: 1, cursor: "nwse-resize" },
  { dx: 0, dy: -1, cursor: "ns-resize" },
  { dx: 0, dy: 1, cursor: "ns-resize" },
  { dx: -1, dy: 0, cursor: "ew-resize" },
  { dx: 1, dy: 0, cursor: "ew-resize" },
];

export function SelectionLayer() {
  const { t } = useTranslation();
  const scene = useCanvasStore((s) => s.scene);
  const zoom = useCanvasStore((s) => s.viewport.zoom);
  const selection = useCanvasStore((s) => s.selection);
  const hovered = useCanvasStore((s) => s.hovered);
  const gesture = useCanvasStore((s) => s.gesture);
  const linkDefaults = useCanvasStore((s) => s.linkDefaults);
  if (!scene) return null;

  const index = indexScene(scene);
  const frameOf = (item: CanvasItem): Box => gesture.frames?.get(item.id) ?? box(item.frame);
  const radius = (item: CanvasItem) => (item.kind === "container" ? 14 : item.kind === "highlight" ? 4 : item.kind === "text" || item.kind === "emoji" ? 6 : 12);
  const stroke = 1.5 / zoom;
  const busy = gesture.frames !== null || gesture.marquee !== null;

  const outline = (item: CanvasItem, faint: boolean) => {
    const f = frameOf(item);
    return (
      <div
        key={`outline-${item.id}`}
        className={`selection-outline ${faint ? "faint" : ""}`}
        style={{
          transform: `translate(${f.x}px, ${f.y}px)`,
          width: f.width,
          height: f.height,
          borderWidth: stroke,
          borderRadius: radius(item),
        }}
      />
    );
  };

  const selected = [...selection].flatMap((id) => {
    const item = index.byId.get(id);
    return item ? [item] : [];
  });
  const highlighted = [gesture.dropContainer, gesture.target].flatMap((id) => {
    const item = id && !selection.has(id) ? index.byId.get(id) : undefined;
    return item ? [item] : [];
  });

  // Poignées de taille : un seul élément sélectionné, pendant qu'on ne déplace rien
  const single = selected.length === 1 && !gesture.pending && !(gesture.frames && !gesture.frames.has(selected[0].id)) ? selected[0] : null;
  // Poignées « + » : élément survolé ; pendant qu'on tire un lien, seule celle du départ reste
  const source = gesture.pending ? index.byId.get(gesture.pending.from) : hovered && !busy ? index.byId.get(hovered) : undefined;

  return (
    <>
      {highlighted.map((item) => outline(item, true))}
      {selected.map((item) => outline(item, false))}
      {(gesture.guides.lines.length > 0 || gesture.guides.gaps.length > 0) && <AlignmentGuides guides={gesture.guides} zoom={zoom} />}
      {single && <ResizeHandles item={single} frame={frameOf(single)} zoom={zoom} />}
      {source && source.kind !== "highlight" && <ConnectHandles id={source.id} frame={frameOf(source)} zoom={zoom} title={t("Tirer vers un autre élément pour les relier")} />}
      {gesture.pending && gesture.target && index.byId.get(gesture.target) && (
        <AnchorPoints frame={frameOf(index.byId.get(gesture.target)!)} active={gesture.targetSide} zoom={zoom} />
      )}
      {gesture.pending && (
        <PendingLink
          from={frameOf(index.byId.get(gesture.pending.from)!)}
          fromSide={gesture.targetSide ? gesture.pending.fromSide : null}
          toSide={gesture.targetSide}
          to={
            gesture.target && index.byId.get(gesture.target)
              ? frameOf(index.byId.get(gesture.target)!)
              : { x: gesture.pending.point.x, y: gesture.pending.point.y, width: 0, height: 0 }
          }
          zoom={zoom}
          atStart={linkDefaults.direction === "backward" || linkDefaults.direction === "both"}
          atEnd={linkDefaults.direction === "forward" || linkDefaults.direction === "both"}
        />
      )}
    </>
  );
}

/** Repères d'alignement : lignes de bord ou de centre, et espacements égaux (segments à embouts) */
function AlignmentGuides({ guides, zoom }: { guides: Guides; zoom: number }) {
  const tick = 4 / zoom;
  const width = 1 / zoom;
  const segment = (axis: "x" | "y", start: number, end: number, at: number, key: string) =>
    axis === "x" ? (
      <path key={key} d={`M${start},${at}H${end}M${start},${at - tick}V${at + tick}M${end},${at - tick}V${at + tick}`} />
    ) : (
      <path key={key} d={`M${at},${start}V${end}M${at - tick},${start}H${at + tick}M${at - tick},${end}H${at + tick}`} />
    );
  return (
    <svg className="alignment-guides" width="1" height="1" aria-hidden strokeWidth={width}>
      {guides.lines.map((l, i) => (
        <path key={`l${i}`} d={l.axis === "x" ? `M${l.pos},${l.from}V${l.to}` : `M${l.from},${l.pos}H${l.to}`} />
      ))}
      {guides.gaps.flatMap((g, i) => g.segments.map((s, j) => segment(g.axis, s.start, s.end, s.at, `g${i}-${j}`)))}
    </svg>
  );
}

/** Quatre coins (ronds visibles) et quatre côtés (bandes le long du bord, marquées en leur milieu) */
function ResizeHandles({ item, frame, zoom }: { item: CanvasItem; frame: Box; zoom: number }) {
  const dot = 8 / zoom;
  const inset = 6 / zoom;
  const band = 10 / zoom;
  return (
    <>
      {EDGES.map(({ dx, dy, cursor }) => {
        const corner = dx !== 0 && dy !== 0;
        // Hauteur figée d'un conteneur réduit : pas de poignée verticale
        if (item.kind === "container" && item.collapsed && dx === 0) return null;
        // Texte libre : sa hauteur suit le texte, seuls les côtés gauche et droit ; émoji : les coins (carré)
        if (item.kind === "text" && (dx === 0 || dy !== 0)) return null;
        if (item.kind === "emoji" && !corner) return null;
        const x = dx < 0 ? frame.x : dx > 0 ? maxX(frame) : midX(frame);
        const y = dy < 0 ? frame.y : dy > 0 ? maxY(frame) : midY(frame);
        let w: number;
        let h: number;
        let cx: number;
        let cy: number;
        if (corner) {
          w = h = dot + inset * 2;
          cx = x + dx * (inset + dot / 2);
          cy = y + dy * (inset + dot / 2);
        } else {
          // Le long du côté, en laissant les coins libres
          w = dx === 0 ? Math.max(0, frame.width - 28 / zoom) : band;
          // Un texte libre est bas : sa bande prend toute sa hauteur
          h = dy === 0 ? (item.kind === "text" ? frame.height : Math.max(0, frame.height - 28 / zoom)) : band;
          cx = x;
          cy = y;
          // Surligneur : on le déplace par son bord, la poignée n'en prend que le milieu
          if (item.kind === "highlight") {
            if (dx === 0) w = Math.min(w, 28 / zoom);
            else h = Math.min(h, 28 / zoom, frame.height * 0.6);
          }
        }
        return (
          <div
            key={`${dx},${dy}`}
            className={`resize-handle ${corner ? "corner" : "side"}`}
            data-resize
            data-id={item.id}
            // Garde le survol de l'élément : sans ça, passer sur une poignée de taille (entre la carte et
            // ses « + ») effaçait les poignées « + » d'un élément sélectionné avant qu'on les atteigne
            data-hover-id={item.id}
            data-dx={dx}
            data-dy={dy}
            style={
              {
                transform: `translate(${cx - w / 2}px, ${cy - h / 2}px)`,
                width: w,
                height: h,
                cursor,
                "--dot": `${dot}px`,
                "--mark-w": `${(dx === 0 ? 24 : 3) / zoom}px`,
                "--mark-h": `${dy === 0 ? Math.min(24 / zoom, frame.height * 0.6) : 3 / zoom}px`,
              } as React.CSSProperties
            }
          />
        );
      })}
    </>
  );
}

/** Un « + » au milieu de chaque côté pour tirer un lien */
function ConnectHandles({ id, frame, zoom, title }: { id: Id; frame: Box; zoom: number; title: string }) {
  const zone = 22 / zoom;
  const offset = 11 / zoom;
  const points: { side: LinkSide; x: number; y: number }[] = [
    { side: "right", x: maxX(frame) + offset, y: midY(frame) },
    { side: "left", x: frame.x - offset, y: midY(frame) },
    { side: "top", x: midX(frame), y: frame.y - offset },
    { side: "bottom", x: midX(frame), y: maxY(frame) + offset },
  ];
  return (
    <>
      {points.map((p) => (
        <div
          key={p.side}
          className="connect-handle"
          data-connect={id}
          data-side={p.side}
          data-hover-id={id}
          title={title}
          style={
            {
              transform: `translate(${p.x - zone / 2}px, ${p.y - zone / 2}px)`,
              width: zone,
              height: zone,
              "--dot": `${8 / zoom}px`,
              "--dot-over": `${12 / zoom}px`,
              "--ring": `${1.5 / zoom}px`,
            } as React.CSSProperties
          }
        />
      ))}
    </>
  );
}

/** Points d'accroche de la carte visée par le lien en cours : lâcher sur l'un d'eux fixe les côtés */
function AnchorPoints({ frame, active, zoom }: { frame: Box; active: LinkSide | null; zoom: number }) {
  return (
    <>
      {LINK_SIDES.map((side) => {
        const p = anchorPoint(frame, side);
        const size = (side === active ? 12 : 8) / zoom;
        return (
          <div
            key={side}
            className={`anchor-point ${side === active ? "active" : ""}`}
            style={{ transform: `translate(${p.x - size / 2}px, ${p.y - size / 2}px)`, width: size, height: size, borderWidth: 1.5 / zoom }}
          />
        );
      })}
    </>
  );
}

/** Lien en train d'être tiré, avec le type des prochains liens */
function PendingLink({
  from,
  to,
  fromSide,
  toSide,
  zoom,
  atStart,
  atEnd,
}: {
  from: Box;
  to: Box;
  fromSide: LinkSide | null;
  toSide: LinkSide | null;
  zoom: number;
  atStart: boolean;
  atEnd: boolean;
}) {
  const arrow = 16 / zoom;
  const shape = linkShape(anchoredCurve(from, to, fromSide, toSide, 30 / zoom), arrow, atStart, atEnd);
  return (
    <svg className="links pending-link" width="1" height="1" aria-hidden>
      <path d={shape.line} fill="none" strokeWidth={2 / zoom} strokeLinecap="round" />
      {shape.endArrow && <path d={shape.endArrow} stroke="none" />}
      {shape.startArrow && <path d={shape.startArrow} stroke="none" />}
    </svg>
  );
}
