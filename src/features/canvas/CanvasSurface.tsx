import { useEffect, useMemo, useRef } from "react";
import type { CollapsedSummary } from "../../bindings/CollapsedSummary";
import type { Id } from "../../bindings/Id";
import { useSettings } from "../../app/settings";
import { useCanvasStore } from "./canvasStore";
import { ConnectionsLayer } from "./ConnectionsLayer";
import { CULL_MARGIN, box, gridScreenStep, inset, intersects, visibleWorld } from "./geometry";
import { ItemCard } from "./ItemCard";
import { SelectionLayer } from "./SelectionLayer";
import { useCanvasInput } from "./useCanvasInput";
import { useCanvasPointer } from "./useCanvasPointer";

// La surface infinie (`CanvasView.swift`) : fond, conteneurs, liens, puis les autres éléments.
// Les surligneurs sont dessinés en dernier, au-dessus de tout.
// Un seul calque « monde » reçoit la transformation (décalage + zoom) ; les cartes y sont posées dans les
// coordonnées du canvas et ne bougent pas quand on fait défiler. Seuls les éléments dans la vue (plus une
// marge de 200 points d'écran) sont dessinés.

const NO_SUMMARIES = new Map<Id, CollapsedSummary>();

export function CanvasSurface() {
  const ref = useRef<HTMLDivElement>(null);
  // Fond : points, quadrillage ou uni (réglage « Fond »)
  const gridStyle = useSettings((s) => s.gridStyle);
  const scene = useCanvasStore((s) => s.scene);
  const viewport = useCanvasStore((s) => s.viewport);
  const viewSize = useCanvasStore((s) => s.viewSize);
  const moving = useCanvasStore((s) => s.moving);
  const panReady = useCanvasStore((s) => s.spacePanning || s.handMode);
  const setViewSize = useCanvasStore((s) => s.setViewSize);
  const frames = useCanvasStore((s) => s.gesture.frames);
  const marquee = useCanvasStore((s) => s.gesture.marquee);
  const selectedLink = useCanvasStore((s) => s.selectedLink);
  // Saisie dans une carte (pas dans l'éditeur complet, qui laisse la carte afficher son rendu)
  const editingId = useCanvasStore((s) => (s.editing && s.editing.mode !== "full" ? s.editing.id : null));

  useCanvasInput(ref);
  useCanvasPointer(ref);

  // Taille de la vue (cadrage initial, miniature, zoom au centre)
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setViewSize({ width, height });
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [setViewSize]);

  const { offsetX, offsetY, zoom } = viewport;
  const area = useMemo(() => {
    const margin = CULL_MARGIN / zoom;
    return inset(visibleWorld(viewport, viewSize), -margin, -margin);
  }, [viewport, viewSize, zoom]);

  const summaries = useMemo(
    () => (scene?.collapsed.length ? new Map(scene.collapsed.map((c) => [c.containerID, c])) : NO_SUMMARIES),
    [scene],
  );
  const containers = useMemo(() => scene?.containers.filter((i) => intersects(box(i.frame), area)) ?? [], [scene, area]);
  const visibleItems = useMemo(() => scene?.items.filter((i) => intersects(box(i.frame), area)) ?? [], [scene, area]);
  // Pendant un déplacement, les cartes déplacées passent au-dessus des autres (l'ordre enregistré ne change pas)
  const items = useMemo(() => {
    const cards = visibleItems.filter((i) => i.kind !== "highlight");
    return frames ? [...cards.filter((i) => !frames.has(i.id)), ...cards.filter((i) => frames.has(i.id))] : cards;
  }, [visibleItems, frames]);
  const highlights = useMemo(() => visibleItems.filter((i) => i.kind === "highlight"), [visibleItems]);

  // Fond : points ou quadrillage dont le pas suit le zoom (`GridBackground`)
  const step = gridScreenStep(zoom);
  const dot = Math.max(0.8, Math.min(1.6, zoom * 1.2));
  const background: React.CSSProperties =
    gridStyle === "dots"
      ? {
          backgroundImage: `radial-gradient(circle, var(--grid-dot) ${dot}px, transparent ${dot + 0.5}px)`,
          backgroundSize: `${step}px ${step}px`,
          backgroundPosition: `${offsetX - step / 2}px ${offsetY - step / 2}px`,
        }
      : gridStyle === "lines"
        ? {
            backgroundImage:
              "linear-gradient(to right, var(--grid-line) 1px, transparent 1px), linear-gradient(to bottom, var(--grid-line) 1px, transparent 1px)",
            backgroundSize: `${step}px ${step}px`,
            backgroundPosition: `${offsetX - 0.5}px ${offsetY - 0.5}px`,
          }
        : {};

  return (
    <div ref={ref} className={`canvas-surface ${panReady ? "pan-ready" : ""}`} style={background}>
      {scene && (
        <div
          className={`world ${moving ? "moving" : ""}`}
          style={{ transform: `translate(${offsetX}px, ${offsetY}px) scale(${zoom})` }}
        >
          {containers.map((item) => (
            <ItemCard
              key={item.id}
              item={item}
              summary={summaries.get(item.id)}
              frame={frames?.get(item.id)}
              editing={item.id === editingId}
            />
          ))}
          <ConnectionsLayer connections={scene.connections} zoom={zoom} area={area} frames={frames} selected={selectedLink} />
          {items.map((item) => (
            <ItemCard
              key={item.id}
              item={item}
              frame={frames?.get(item.id)}
              blocks={scene.notes[item.id]}
              editing={item.id === editingId}
            />
          ))}
          {/* `--edge` : largeur du bord qui attrape un surligneur, constante à l'écran */}
          <div style={{ "--edge": `${10 / zoom}px` } as React.CSSProperties}>
            {highlights.map((item) => (
              <ItemCard key={item.id} item={item} frame={frames?.get(item.id)} />
            ))}
          </div>
          <SelectionLayer />
        </div>
      )}
      {marquee && (
        <div
          className="marquee"
          style={{ transform: `translate(${marquee.x}px, ${marquee.y}px)`, width: marquee.width, height: marquee.height }}
        />
      )}
    </div>
  );
}
