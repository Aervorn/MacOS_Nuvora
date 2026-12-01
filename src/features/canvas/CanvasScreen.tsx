import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Hand, MousePointer2, Scan, ZoomIn, ZoomOut } from "lucide-react";
import { useAppStore } from "../../app/store";
import { useCanvasStore, zoomLabel } from "./canvasStore";
import { CanvasSurface } from "./CanvasSurface";
import { Minimap } from "./Minimap";

// Un canvas ouvert (`CanvasScreen.swift`) : en-tête, surface, miniature et barre flottante.
// Étape 3a : affichage et navigation. Les outils d'ajout, l'inspecteur et l'état de l'enregistrement
// arrivent avec l'édition (étapes 3b et 4).

export function CanvasScreen() {
  const { t } = useTranslation();
  const scene = useCanvasStore((s) => s.scene);
  const id = useCanvasStore((s) => s.id);
  const viewWidth = useCanvasStore((s) => s.viewSize.width);
  const name = useAppStore((s) => s.index?.canvases.find((c) => c.id === id)?.name ?? "");

  // Fermeture de la fenêtre ou passage en arrière-plan : la vue est enregistrée tout de suite
  useEffect(() => {
    const flush = () => void useCanvasStore.getState().flush();
    const onVisibility = () => document.visibilityState === "hidden" && flush();
    document.addEventListener("visibilitychange", onVisibility);
    const unlisten = getCurrentWindow()
      .onCloseRequested(() => useCanvasStore.getState().flush())
      .catch(() => () => undefined);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      void unlisten.then((f) => f());
    };
  }, []);

  if (!scene) return null;

  const counts = [
    scene.cardCount === 1 ? t("1 carte") : t("{{count}} cartes", { count: scene.cardCount }),
    scene.containerCount === 1 ? t("1 conteneur") : t("{{count}} conteneurs", { count: scene.containerCount }),
  ].join(" · ");

  return (
    <div className="canvas-screen">
      <header className="canvas-header" data-tauri-drag-region>
        <span className="canvas-name" data-tauri-drag-region>
          {name}
        </span>
        <span className="muted" data-tauri-drag-region>
          {counts}
        </span>
      </header>
      <div className="canvas-area">
        <CanvasSurface />
        {/* Dans le coin, au niveau de la barre flottante ; remontée quand la place manque */}
        <Minimap raised={viewWidth <= 1180} />
        <FloatingToolbar />
      </div>
    </div>
  );
}

/** Barre flottante en bas : mode (flèche ou main) et zoom (`CanvasToolbar.swift`, partie navigation) */
function FloatingToolbar() {
  const { t } = useTranslation();
  const handMode = useCanvasStore((s) => s.handMode);
  const zoom = useCanvasStore((s) => s.viewport.zoom);
  const s = useCanvasStore.getState;

  return (
    <div className="floating-toolbar">
      <ToolButton title={t("Sélectionner et déplacer (V)")} selected={!handMode} onClick={() => s().setHandMode(false)}>
        <MousePointer2 size={16} />
      </ToolButton>
      <ToolButton title={t("Main : glisser pour faire défiler le canvas (H)")} selected={handMode} onClick={() => s().setHandMode(true)}>
        <Hand size={16} />
      </ToolButton>
      <span className="toolbar-divider" />
      <ToolButton title={t("Zoom arrière (⌘−)")} onClick={() => s().zoomOut()}>
        <ZoomOut size={16} />
      </ToolButton>
      <button className="zoom-label" title={t("Revenir à 100 % (⌘0)")} onClick={() => s().zoomToActualSize()}>
        {zoomLabel(zoom)}
      </button>
      <ToolButton title={t("Zoom avant (⌘+)")} onClick={() => s().zoomIn()}>
        <ZoomIn size={16} />
      </ToolButton>
      <ToolButton title={t("Tout afficher (⌘1)")} onClick={() => s().fitAll()}>
        <Scan size={16} />
      </ToolButton>
    </div>
  );
}

function ToolButton({
  title,
  selected,
  onClick,
  children,
}: {
  title: string;
  selected?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button className={`tool-button ${selected ? "selected" : ""}`} title={title} onClick={onClick}>
      {children}
    </button>
  );
}
