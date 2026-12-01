import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Hand, Link2, Mic, MousePointer2, PanelRight, Paperclip, Plus, Scan, SquareDashed, StickyNote, ZoomIn, ZoomOut } from "lucide-react";
import { useAppStore } from "../../app/store";
import { ContextMenu, type MenuEntry } from "../../ui/ContextMenu";
import { AUTOSAVE_CHOICES, useCanvasStore, zoomLabel } from "./canvasStore";
import { autosaveLabel } from "./labels";
import { CanvasSurface } from "./CanvasSurface";
import { Minimap } from "./Minimap";
import { useSettings } from "../../app/settings";
import { CanvasMenus } from "./CanvasMenus";
import { LinkOptions } from "./LinkOptions";
import { FullNoteEditor } from "./markdown/FullNoteEditor";
import { Inspector } from "./Inspector";
import { MarkdownToolbar } from "./markdown/MarkdownToolbar";
import { box, toScreen } from "./geometry";
import { indexScene } from "./sceneIndex";
import { chooseFiles } from "./media/mediaActions";
import { MediaViewer, RenameFileDialog } from "./media/MediaViewer";
import { LinkAddressDialog } from "./links/LinkAddressDialog";
import { showAddLink } from "./links/linkActions";
import { VoiceRecorder } from "./voice/VoiceRecorder";
import { openRecorder } from "./voice/voiceActions";
import { allowTextDrop, dropText, useFileDrop } from "./media/useFileDrop";

// Un canvas ouvert (`CanvasScreen.swift`) : en-tête, surface, miniature et barre flottante.
// L'en-tête porte aussi « Nouvelle note » et le bouton du panneau de détails (inspecteur, à droite).

export function CanvasScreen() {
  const { t } = useTranslation();
  const scene = useCanvasStore((s) => s.scene);
  const id = useCanvasStore((s) => s.id);
  const viewWidth = useCanvasStore((s) => s.viewSize.width);
  const showInspector = useCanvasStore((s) => s.showInspector);
  const showMinimap = useSettings((s) => s.showMinimap);
  const name = useAppStore((s) => s.index?.canvases.find((c) => c.id === id)?.name ?? "");
  // Fichiers glissés depuis le Finder au-dessus du canvas
  const dropping = useFileDrop();

  // Fermeture de la fenêtre : enregistré tout de suite ; passage en arrière-plan : seulement si
  // l'enregistrement automatique est activé (`saveIfAutosaving`)
  useEffect(() => {
    const onVisibility = () => {
      if (document.visibilityState === "hidden") void useCanvasStore.getState().flushIfAutosaving();
    };
    document.addEventListener("visibilitychange", onVisibility);
    const unlisten = getCurrentWindow()
      .onCloseRequested(async () => {
        const s = useCanvasStore.getState();
        await s.endEditing();
        await s.flush();
      })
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
        <span className="header-spacer" data-tauri-drag-region />
        <SaveIndicator />
        <button
          className="header-button"
          title={t("Nouvelle note")}
          onClick={() => void useCanvasStore.getState().addNote(undefined, "full")}
        >
          <Plus size={14} /> {t("Nouvelle note")}
        </button>
        <button
          className={`icon-button ${showInspector ? "active" : ""}`}
          title={t("Afficher ou masquer les détails")}
          onClick={() => useCanvasStore.getState().toggleInspector()}
        >
          <PanelRight size={16} />
        </button>
      </header>
      <div className="canvas-body">
        <div className={`canvas-area ${dropping ? "dropping" : ""}`} onDragOver={allowTextDrop} onDrop={dropText}>
          <CanvasSurface />
          {/* Dans le coin, au niveau de la barre flottante ; remontée quand la place manque */}
          <NoteToolbar />
          <FullNoteEditor />
          {showMinimap && <Minimap raised={viewWidth <= 1180} />}
          <FloatingToolbar />
          <CanvasMenus />
          <RenameFileDialog />
          <LinkAddressDialog />
          <VoiceRecorder />
          <MediaViewer />
        </div>
        {showInspector && <Inspector />}
      </div>
    </div>
  );
}

/** Barre Markdown au-dessus de la note qu'on écrit dans sa carte, à l'écran (pas agrandie par le zoom) */
function NoteToolbar() {
  const editing = useCanvasStore((s) => s.editing);
  const scene = useCanvasStore((s) => s.scene);
  const viewport = useCanvasStore((s) => s.viewport);
  if (editing?.mode !== "card" || !scene) return null;
  const item = indexScene(scene).byId.get(editing.id);
  if (!item) return null;
  const top = toScreen(viewport, box(item.frame));
  return (
    <div className="note-toolbar" style={{ transform: `translate(${Math.max(4, top.x)}px, ${Math.max(4, top.y - 40)}px)` }}>
      <MarkdownToolbar onDone={() => void useCanvasStore.getState().endEditing()} />
    </div>
  );
}

/** Voyant d'enregistrement (`saveColor` / `saveStatus` en Swift) : vert enregistré, orange modifications
    en attente, rouge échec. Un clic ouvre un menu : enregistrer maintenant, et le mode d'enregistrement
    automatique (le même choix que dans les réglages). */
function SaveIndicator() {
  const { t } = useTranslation();
  const unsaved = useCanvasStore((s) => s.unsaved);
  const saveError = useCanvasStore((s) => s.saveError);
  const lastSaved = useCanvasStore((s) => s.lastSaved);
  const autosave = useCanvasStore((s) => s.autosave);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);

  const state = saveError ? "failed" : unsaved ? "unsaved" : "saved";
  const status = saveError
    ? t("Échec de l'enregistrement")
    : unsaved
      ? t("Modifications non enregistrées")
      : lastSaved
        ? t("Enregistré à {{time}}", { time: new Date(lastSaved).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) })
        : t("Enregistré");

  const items: MenuEntry[] = [
    { label: t("Enregistrer maintenant"), shortcut: "⌘S", action: () => void useCanvasStore.getState().flush() },
    "separator",
    { label: t("Enregistrement automatique"), disabled: true, action: () => undefined },
    ...AUTOSAVE_CHOICES.map((mode) => ({
      label: autosaveLabel(t, mode),
      checked: mode === autosave,
      action: () => useCanvasStore.getState().setAutosave(mode),
    })),
  ];

  return (
    <>
      <button
        className={`save-indicator ${state}`}
        title={saveError ? `${status}\n${saveError}` : status}
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.right - 220, y: r.bottom + 6 });
        }}
      >
        <span className="save-dot" />
      </button>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={items} onClose={() => setMenu(null)} />}
    </>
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
      <ToolButton title={t("Nouvelle note (⌥⌘1, ou double-clic sur le fond)")} onClick={() => void s().addNote()}>
        <StickyNote size={16} />
      </ToolButton>
      <ToolButton title={t("Enregistrer une note vocale (⌥⌘2)")} onClick={openRecorder}>
        <Mic size={16} />
      </ToolButton>
      <ToolButton title={t("Importer des fichiers (⌥⌘3, ou glisser depuis le Finder)")} onClick={() => void chooseFiles()}>
        <Paperclip size={16} />
      </ToolButton>
      <ToolButton title={t("Ajouter un lien web (⌥⌘4)")} onClick={() => showAddLink()}>
        <Link2 size={16} />
      </ToolButton>
      <ToolButton title={t("Nouveau conteneur, ou grouper la sélection (⌥⌘5)")} onClick={() => void s().addContainer()}>
        <SquareDashed size={16} />
      </ToolButton>
      <span className="toolbar-divider" />
      <LinkOptions />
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
