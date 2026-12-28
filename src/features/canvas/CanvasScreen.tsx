import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Download, Hand, Highlighter, Link2, Mic, Moon, MousePointer2, PanelRight, Paperclip, Plus, Redo2, Scan, Smile, SquareDashed, StickyNote, Sun, Type, Undo2, ZoomIn, ZoomOut } from "lucide-react";
import { useAppStore } from "../../app/store";
import { ContextMenu, type MenuEntry } from "../../ui/ContextMenu";
import { AUTOSAVE_CHOICES, useCanvasStore, zoomLabel } from "./canvasStore";
import { autosaveLabel } from "./labels";
import { CanvasSurface } from "./CanvasSurface";
import { Minimap } from "./Minimap";
import { updateSettings, useSettings } from "../../app/settings";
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
import { EmojiPicker } from "./emoji/EmojiPicker";
import { showEmojiPicker } from "./emoji/emojiActions";
import { TagFilter } from "./tags/TagFilter";
import { NewTagDialog } from "./tags/TagEditor";
import { ExportStage } from "./export/ExportStage";
import { exportEntries } from "./export/exportActions";
import { allowTextDrop, dropText, useFileDrop } from "./media/useFileDrop";

// Un canvas ouvert (`CanvasScreen.swift`) : en-tête, surface, miniature et barre flottante.
// En-tête (DA de décembre 2026) : nom, compteurs et état de l'enregistrement à gauche ; annuler / rétablir,
// « Nouvelle note » et le bouton du panneau de détails à droite.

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
        <span className="canvas-meta" data-tauri-drag-region>
          {counts}
        </span>
        <SaveIndicator />
        <span className="header-spacer" data-tauri-drag-region />
        <TagFilter />
        <HistoryButtons />
        <ExportButton />
        <button
          className="header-button"
          title={t("Nouvelle note, dans l'éditeur complet")}
          onClick={() => void useCanvasStore.getState().addNote(undefined, "full")}
        >
          <Plus size={14} /> {t("Nouvelle note")}
        </button>
        <AppearanceButton />
        <button
          className={`icon-button header-icon ${showInspector ? "active" : ""}`}
          title={t("Afficher ou masquer les détails")}
          onClick={() => useCanvasStore.getState().toggleInspector()}
        >
          <PanelRight size={16} strokeWidth={1.75} />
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
          <EmojiPicker />
          <VoiceRecorder />
          <NewTagDialog />
          <MediaViewer />
          <ExportStage />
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

/** Bascule clair / sombre : l'inverse de ce qui est affiché (en « Système », l'apparence de macOS). Le
    réglage devient alors « Clair » ou « Sombre » ; « Système » se choisit de nouveau dans les réglages. */
function AppearanceButton() {
  const { t } = useTranslation();
  const appearance = useSettings((s) => s.appearance);
  const [systemDark, setSystemDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const query = matchMedia("(prefers-color-scheme: dark)");
    const update = () => setSystemDark(query.matches);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  const dark = appearance === "dark" || (appearance === "system" && systemDark);
  return (
    <button
      className="icon-button header-icon"
      title={dark ? t("Passer en mode clair") : t("Passer en mode sombre")}
      onClick={() => updateSettings({ appearance: dark ? "light" : "dark" })}
    >
      {dark ? <Sun size={16} strokeWidth={1.75} /> : <Moon size={16} strokeWidth={1.75} />}
    </button>
  );
}

/** Export en PNG ou PDF : tout le canvas, ou la sélection */
function ExportButton() {
  const { t } = useTranslation();
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const selection = useCanvasStore((s) => s.selection);
  const items: MenuEntry[] = [
    { header: t("Tout le canvas") },
    ...exportEntries(t),
    ...(selection.size ? ["separator" as const, { header: t("La sélection") }, ...exportEntries(t, [...selection])] : []),
  ];
  return (
    <>
      <button
        className="icon-button header-icon"
        title={t("Exporter en PNG ou PDF")}
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.left, y: r.bottom + 6 });
        }}
      >
        <Download size={16} strokeWidth={1.75} />
      </button>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={items} onClose={() => setMenu(null)} />}
    </>
  );
}

/** Annuler / rétablir (⌘Z / ⇧⌘Z), grisés quand il n'y a rien à faire */
function HistoryButtons() {
  const { t } = useTranslation();
  const canUndo = useCanvasStore((s) => s.history.undo !== null);
  const canRedo = useCanvasStore((s) => s.history.redo !== null);
  return (
    <>
      <button className="icon-button header-icon" title={t("Annuler la dernière modification (⌘Z)")} disabled={!canUndo} onClick={() => void useCanvasStore.getState().undo()}>
        <Undo2 size={16} strokeWidth={1.75} />
      </button>
      <button className="icon-button header-icon" title={t("Rétablir (⇧⌘Z)")} disabled={!canRedo} onClick={() => void useCanvasStore.getState().redo()}>
        <Redo2 size={16} strokeWidth={1.75} />
      </button>
    </>
  );
}

/** État de l'enregistrement (`saveColor` / `saveStatus` en Swift) : pastille et mot, vert enregistré, orange
    modifications en attente, rouge échec. Un clic ouvre un menu : enregistrer maintenant, et le mode
    d'enregistrement automatique (le même choix que dans les réglages). */
function SaveIndicator() {
  const { t, i18n } = useTranslation();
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
        ? t("Enregistré à {{time}}", { time: new Date(lastSaved).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" }) })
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

  const word = saveError ? t("Échec") : unsaved ? t("Non enregistré") : t("Enregistré");

  return (
    <>
      <button
        className={`save-indicator ${state}`}
        title={saveError ? `${status}\n${saveError}` : status}
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setMenu({ x: r.left, y: r.bottom + 6 });
        }}
      >
        <span className="save-dot" />
        {word}
      </button>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={items} onClose={() => setMenu(null)} />}
    </>
  );
}

/** Barre flottante en bas : mode (flèche ou main) et zoom (`CanvasToolbar.swift`, partie navigation) */
function FloatingToolbar() {
  const { t, i18n } = useTranslation();
  const handMode = useCanvasStore((s) => s.handMode);
  const zoom = useCanvasStore((s) => s.viewport.zoom);
  const s = useCanvasStore.getState;

  return (
    <div className="floating-toolbar">
      <ToolButton title={t("Sélectionner et déplacer (V)")} selected={!handMode} onClick={() => s().setHandMode(false)}>
        <MousePointer2 size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Main : glisser pour faire défiler le canvas (H)")} selected={handMode} onClick={() => s().setHandMode(true)}>
        <Hand size={17} strokeWidth={1.75} />
      </ToolButton>
      <span className="toolbar-divider" />
      <ToolButton title={t("Nouvelle note (⌥⌘1, ou double-clic sur le fond)")} onClick={() => void s().addNote()}>
        <StickyNote size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Enregistrer une note vocale (⌥⌘2)")} onClick={openRecorder}>
        <Mic size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Importer des fichiers (⌥⌘3, ou glisser depuis le Finder)")} onClick={() => void chooseFiles()}>
        <Paperclip size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Ajouter un lien web (⌥⌘4)")} onClick={() => showAddLink()}>
        <Link2 size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Nouveau conteneur, ou grouper la sélection (⌥⌘5)")} onClick={() => void s().addContainer()}>
        <SquareDashed size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Texte libre (⌥⌘6)")} onClick={() => void s().addText()}>
        <Type size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Émoji (⌥⌘7)")} onClick={() => showEmojiPicker()}>
        <Smile size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Surligneur (⌥⌘8)")} onClick={() => void s().addHighlight()}>
        <Highlighter size={17} strokeWidth={1.75} />
      </ToolButton>
      <span className="toolbar-divider" />
      <LinkOptions />
      <span className="toolbar-divider" />
      <ToolButton title={t("Zoom arrière (⌘−)")} onClick={() => s().zoomOut()}>
        <ZoomOut size={17} strokeWidth={1.75} />
      </ToolButton>
      <button className="zoom-label" title={t("Revenir à 100 % (⌘0)")} onClick={() => s().zoomToActualSize()}>
        {zoomLabel(zoom, i18n.language)}
      </button>
      <ToolButton title={t("Zoom avant (⌘+)")} onClick={() => s().zoomIn()}>
        <ZoomIn size={17} strokeWidth={1.75} />
      </ToolButton>
      <ToolButton title={t("Tout afficher (⌘1)")} onClick={() => s().fitAll()}>
        <Scan size={17} strokeWidth={1.75} />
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
