import { useMemo } from "react";
import { createPortal } from "react-dom";
import { ConnectionsLayer } from "../ConnectionsLayer";
import { ItemCard } from "../ItemCard";
import { Exporting } from "./exportContext";
import { useExportStore } from "./exportActions";

// Copie du canvas préparée pour l'export : tout ce qui est à exporter (sans le tri de ce qui est à l'écran),
// sans sélection ni outils, sur un fond uni, dans le coin haut gauche de la page.

export function ExportStage() {
  const plan = useExportStore((s) => s.plan);
  const summaries = useMemo(() => new Map(plan?.scene.collapsed.map((c) => [c.containerID, c])), [plan]);
  if (!plan) return null;
  const { scene, area, scale, width, height } = plan;
  const cards = scene.items.filter((i) => i.kind !== "highlight");
  const highlights = scene.items.filter((i) => i.kind === "highlight");

  return createPortal(
    <Exporting.Provider value={true}>
      <div className="export-stage" style={{ width, height }}>
        <div className="world" style={{ transform: `scale(${scale}) translate(${-area.x}px, ${-area.y}px)` }}>
          {scene.containers.map((item) => (
            <ItemCard key={item.id} item={item} summary={summaries.get(item.id)} />
          ))}
          <ConnectionsLayer connections={scene.connections} zoom={1} area={area} frames={null} selected={null} />
          {cards.map((item) => (
            <ItemCard key={item.id} item={item} blocks={scene.notes[item.id]} />
          ))}
          {highlights.map((item) => (
            <ItemCard key={item.id} item={item} />
          ))}
        </div>
      </div>
    </Exporting.Provider>,
    document.body,
  );
}
