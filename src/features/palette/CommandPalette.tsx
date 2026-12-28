import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { FolderPlus, Settings, Hand, HardDrive, Highlighter, MousePointer2, PanelRight, RefreshCw, Scan, Search, Smile, SquareDashed, SquarePlus, StickyNote, FilePlus, Type, FolderInput, FileDown, CalendarDays, Inbox } from "lucide-react";
import { useAppStore } from "../../app/store";
import { ipc } from "../../lib/ipc";
import type { CanvasEntry } from "../../bindings/CanvasEntry";
import { useCanvasStore } from "../canvas/canvasStore";
import { CanvasIcon } from "../library/canvasIcons";
import { exportCanvas } from "../canvas/export/exportActions";
import { useSettings } from "../../app/settings";
import { displayShortcut } from "../capture/shortcut";
import { showEmojiPicker } from "../canvas/emoji/emojiActions";
import { folderPath } from "../library/libraryTree";
import { standardContains } from "./search";

interface Entry {
  id: string;
  title: string;
  subtitle?: string;
  icon: ReactNode;
  shortcut?: string;
  run: () => void;
}

/** Canvas proposés sans recherche : les plus récemment modifiés */
const RECENT_COUNT = 8;
/** Attente après la dernière frappe avant de chercher dans le contenu des canvas (ms) */
const SEARCH_DELAY = 120;

const ICON = { size: 16, strokeWidth: 1.75 };

/** Palette flottante (⌘K, `CommandPalette.swift`) : cherche dans les canvas (nom et contenu) et les conteneurs,
 *  et lance les commandes. ↑ ↓ pour choisir, ↩ pour ouvrir, Échap pour fermer. */
export function CommandPalette() {
  const open = useAppStore((s) => s.paletteOpen);
  return open ? <Palette /> : null;
}

function Palette() {
  const { t } = useTranslation();
  const index = useAppStore((s) => s.index);
  const info = useAppStore((s) => s.info);
  const containers = useAppStore((s) => s.containers);
  const canvasId = useCanvasStore((s) => s.id);
  const handMode = useCanvasStore((s) => s.handMode);
  const captureShortcut = useSettings((s) => (s.globalCapture ? displayShortcut(s.captureIdeaShortcut) : ""));
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ query: string; canvases: CanvasEntry[] } | null>(null);
  const [highlighted, setHighlighted] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const close = () => useAppStore.getState().setPalette(false);
  const text = query.trim();

  // Recherche dans le nom et le contenu des canvas (Rust), un peu après la dernière frappe
  useEffect(() => {
    if (!text) return;
    let live = true;
    const timer = setTimeout(() => {
      ipc
        .librarySearch(text)
        .then((canvases) => live && setFound({ query: text, canvases }))
        .catch(() => live && setFound({ query: text, canvases: [] }));
    }, SEARCH_DELAY);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [text]);

  useEffect(() => setHighlighted(0), [text]);

  const entries = useMemo((): Entry[] => {
    const canvas = useCanvasStore.getState;
    const app = useAppStore.getState;
    const commands: Entry[] = [];
    /** Commande du canvas : réglages et chronologie lui laissent d'abord la place */
    const onCanvas = (action: () => void) => () => {
      app().showCanvas();
      action();
    };
    if (canvasId) {
      commands.push(
        { id: "note", title: t("Nouvelle note"), icon: <StickyNote {...ICON} />, shortcut: "⌥⌘1", run: onCanvas(() => void canvas().addNote()) },
        { id: "container", title: t("Nouveau conteneur"), icon: <SquarePlus {...ICON} />, shortcut: "⌥⌘5", run: onCanvas(() => void canvas().addContainer()) },
        { id: "text", title: t("Nouveau texte libre"), icon: <Type {...ICON} />, shortcut: "⌥⌘6", run: onCanvas(() => void canvas().addText()) },
        { id: "emoji", title: t("Ajouter un émoji"), icon: <Smile {...ICON} />, shortcut: "⌥⌘7", run: onCanvas(() => showEmojiPicker()) },
        { id: "highlight", title: t("Ajouter un surligneur"), icon: <Highlighter {...ICON} />, shortcut: "⌥⌘8", run: onCanvas(() => void canvas().addHighlight()) },
      );
    }
    commands.push(
      { id: "canvas", title: t("Nouveau canvas"), icon: <FilePlus {...ICON} />, shortcut: "⌘N", run: () => void app().newCanvas() },
      { id: "folder", title: t("Nouveau dossier"), icon: <FolderPlus {...ICON} />, shortcut: "⇧⌘N", run: () => void app().newFolder(null) },
      { id: "import-md", title: t("Importer un dossier Markdown…"), icon: <FolderInput {...ICON} />, run: () => void app().importMarkdown() },
      { id: "timeline", title: t("Chronologie"), icon: <CalendarDays {...ICON} />, shortcut: "⌘Y", run: () => app().setTimelineOpen(true) },
      { id: "capture", title: t("Capture rapide"), icon: <Inbox {...ICON} />, shortcut: captureShortcut || undefined, run: () => void ipc.captureOpen() },
    );
    if (canvasId) {
      commands.push(
        { id: "fit", title: t("Tout afficher"), icon: <Scan {...ICON} />, shortcut: "⌘1", run: onCanvas(() => canvas().fitAll()) },
        handMode
          ? { id: "hand", title: t("Mode sélection"), icon: <MousePointer2 {...ICON} />, shortcut: "V", run: onCanvas(() => canvas().setHandMode(false)) }
          : { id: "hand", title: t("Mode main"), icon: <Hand {...ICON} />, shortcut: "H", run: onCanvas(() => canvas().setHandMode(true)) },
        { id: "details", title: t("Afficher ou masquer les détails"), icon: <PanelRight {...ICON} />, run: onCanvas(() => canvas().toggleInspector()) },
        { id: "icon", title: t("Choisir l'icône de ce canvas…"), icon: <Smile {...ICON} />, run: () => app().pickIcon(canvasId) },
        { id: "export-png", title: t("Exporter ce canvas en PNG…"), icon: <FileDown {...ICON} />, run: onCanvas(() => void exportCanvas("png")) },
        { id: "export-pdf", title: t("Exporter ce canvas en PDF…"), icon: <FileDown {...ICON} />, run: onCanvas(() => void exportCanvas("pdf")) },
        { id: "export-md", title: t("Exporter ce canvas en Markdown…"), icon: <FileDown {...ICON} />, run: () => void app().exportMarkdown(canvasId) },
      );
    }
    if (info)
      commands.push({
        id: "data",
        title: t("Afficher le dossier des données"),
        icon: <HardDrive {...ICON} />,
        run: () => void ipc.revealPath(info.dataDir),
      });
    commands.push({ id: "settings", title: t("Réglages…"), icon: <Settings {...ICON} />, shortcut: "⌘,", run: () => app().setSettingsOpen(true) });

    const result = commands.filter((c) => !text || standardContains(c.title, text));
    if (!index) return result;

    const canvases = !text
      ? [...index.canvases].sort((a, b) => (a.modifiedAt < b.modifiedAt ? 1 : -1)).slice(0, RECENT_COUNT)
      : found?.query === text
        ? found.canvases
        : // En attendant Rust : les noms qui correspondent déjà
          index.canvases.filter((c) => standardContains(c.name, text));
    for (const c of canvases)
      result.push({
        id: `canvas-${c.id}`,
        title: c.name,
        subtitle: folderPath(index, c.folderID),
        icon: <CanvasIcon icon={c.icon} color={c.color} size={15} />,
        run: () => void app().select(c.id),
      });

    if (text)
      for (const c of containers)
        if (standardContains(c.title, text))
          result.push({
            id: `container-${c.canvasID}-${c.id}`,
            title: c.title,
            subtitle: c.canvasName,
            icon: c.sharedID ? <RefreshCw {...ICON} /> : <SquareDashed {...ICON} />,
            run: () => void app().showContainer(c),
          });
    return result;
  }, [t, text, found, index, info, containers, canvasId, handMode, captureShortcut]);

  const choose = (position: number) => {
    const entry = entries[position];
    if (!entry) return;
    close();
    entry.run();
  };

  // La ligne choisie reste visible
  useLayoutEffect(() => {
    list.current?.querySelector(".palette-row.highlighted")?.scrollIntoView({ block: "nearest" });
  }, [highlighted, entries]);

  const count = index?.canvases.filter((c) => c.id !== index.inboxID).length ?? 0;

  return (
    <div className="palette-backdrop" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div className="palette" role="dialog" aria-label={t("Rechercher")}>
        <div className="palette-search">
          <Search size={17} className="muted" />
          <input
            autoFocus
            value={query}
            placeholder={t("Rechercher un canvas, un contenu ou une commande…")}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.code === "ArrowDown") setHighlighted((h) => Math.min(h + 1, Math.max(entries.length - 1, 0)));
              else if (e.code === "ArrowUp") setHighlighted((h) => Math.max(h - 1, 0));
              else if (e.code === "Enter" || e.code === "NumpadEnter") {
                // Pas pendant la composition d'un caractère (accents, emoji)
                if (e.nativeEvent.isComposing) return;
                choose(highlighted);
              } else if (e.code === "Escape") close();
              else return;
              e.preventDefault();
              e.stopPropagation();
            }}
          />
          <kbd className="keycap">esc</kbd>
        </div>

        <div className="palette-list" ref={list}>
          {entries.length === 0 && <div className="palette-empty">{t("Aucun résultat.")}</div>}
          {entries.map((entry, position) => (
            <div
              key={entry.id}
              className={`palette-row${position === highlighted ? " highlighted" : ""}`}
              onPointerMove={() => position !== highlighted && setHighlighted(position)}
              onClick={() => choose(position)}
            >
              <span className="palette-row-icon">{entry.icon}</span>
              <span className="palette-row-title">{entry.title}</span>
              {entry.subtitle && <span className="palette-row-subtitle">{entry.subtitle}</span>}
              <span className="palette-row-spacer" />
              {entry.shortcut && <kbd className="keycap">{entry.shortcut}</kbd>}
            </div>
          ))}
        </div>

        <div className="palette-footer">
          <kbd className="keycap">↑</kbd>
          <kbd className="keycap">↓</kbd>
          <span>{t("naviguer")}</span>
          <kbd className="keycap spaced">↩</kbd>
          <span>{t("ouvrir")}</span>
          <span className="palette-row-spacer" />
          <span>{count === 1 ? t("1 canvas") : t("{{count}} canvas", { count })}</span>
        </div>
      </div>
    </div>
  );
}
