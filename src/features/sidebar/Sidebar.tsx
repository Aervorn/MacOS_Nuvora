import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { CalendarDays, Inbox, ChevronDown, ChevronRight, FilePlus, FlaskConical, Folder, FolderOpen, FolderPlus, MoreHorizontal, PanelLeft, Plus, RefreshCw, Search, Settings, SquareDashed } from "lucide-react";
import { useAppStore } from "../../app/store";
import { checkForUpdates, updatesEnabled, useUpdater } from "../../app/updater";
import { updateSettings, useSettings } from "../../app/settings";
import { ipc } from "../../lib/ipc";
import { ContextMenu, type MenuEntry } from "../../ui/ContextMenu";
import { InlineRename } from "../../ui/InlineRename";
import { Keys } from "aervorn-ui";
import type { CanvasEntry } from "../../bindings/CanvasEntry";
import type { ContainerRef } from "../../bindings/ContainerRef";
import type { Id } from "../../bindings/Id";
import type { LibraryFolder } from "../../bindings/LibraryFolder";
import type { LibraryIndex } from "../../bindings/LibraryIndex";
import { useCanvasStore } from "../canvas/canvasStore";
import { CanvasIcon } from "../library/canvasIcons";
import { consumeDragClick, pressToDrag, useDragStore } from "../library/libraryDrag";
import { byName, canvasCountInTree, moveDestinations, parentOf, type LibraryTarget } from "../library/libraryTree";

type Menu = { x: number; y: number; items: MenuEntry[] } | null;

/** Barre latérale (`LibrarySidebar.swift`) : recherche (palette ⌘K), dossiers imbriqués et canvas, conteneurs.
 *  Glisser un canvas ou un dossier sur un dossier l'y range ; glisser un conteneur sur le canvas l'y ajoute.
 *
 *  DA de décembre 2026 : les canvas hors dossier forment la section « Sans dossier », chaque dossier du premier
 *  niveau une section (titre en capitales, nombre de canvas, menu « ⋯ ») ; les sous-dossiers restent des lignes.
 *  En bas : réglages, version, et un résumé de la bibliothèque. */
export function Sidebar() {
  const { t } = useTranslation();
  const index = useAppStore((s) => s.index);
  const info = useAppStore((s) => s.info);
  const containers = useAppStore((s) => s.containers);
  const selectedId = useAppStore((s) => s.selectedId);
  const renaming = useAppStore((s) => s.renaming);
  const app = useAppStore.getState;
  const hasCanvas = useCanvasStore((s) => s.id !== null);
  const dropTarget = useDragStore((s) => (s.target?.type === "folder" ? (s.target.id ?? "root") : null));
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  const timelineOpen = useAppStore((s) => s.timelineOpen);
  const alwaysShowInbox = useSettings((s) => s.alwaysShowInbox);
  const showContainers = useSettings((s) => s.showContainers);
  const collapsed = useSettings((s) => s.sidebarCollapsed);
  const [menu, setMenu] = useState<Menu>(null);

  if (!index) return <aside className="sidebar" />;
  if (collapsed) return <SidebarRail />;

  const run = app().run;
  const rootFolders = index.folders.filter((f) => (f.parentID ?? null) === null).sort(byName);
  // La boîte de réception (captures rapides) est épinglée en haut de la liste, hors de son dossier
  const inboxEntry = index.inboxID ? index.canvases.find((c) => c.id === index.inboxID) : undefined;
  // Vide, elle ne s'affiche que si le réglage « Toujours afficher la boîte de réception » est actif
  const inbox = inboxEntry && (alwaysShowInbox || (inboxEntry.cardCount ?? 0) > 0) ? inboxEntry : undefined;
  const rootCanvases = index.canvases.filter((c) => (c.folderID ?? null) === null && c.id !== inboxEntry?.id).sort(byName);
  const select = app().select;
  const setRenaming = app().setRenaming;

  const deleteCanvas = async (entry: CanvasEntry) => {
    const ok = await ask(t("Le canvas « {{name}} » et ses fichiers iront à la corbeille. Tu pourras le récupérer depuis le Finder.", { name: entry.name }), {
      title: t("Supprimer le canvas ?"),
      kind: "warning",
      okLabel: t("Mettre à la corbeille"),
      cancelLabel: t("Annuler"),
    });
    if (!ok) return;
    await run(() => ipc.canvasDelete(entry.id));
    if (selectedId === entry.id) await select(app().index?.canvases[0]?.id ?? null);
  };

  const deleteFolder = async (folder: LibraryFolder) => {
    const count = await ipc.folderCanvasCount(folder.id);
    const ok = await ask(
      count === 1
        ? t("Le dossier « {{name}} », ses sous-dossiers et leur canvas iront à la corbeille.", { name: folder.name })
        : count > 1
          ? t("Le dossier « {{name}} », ses sous-dossiers et leurs {{count}} canvas iront à la corbeille.", { name: folder.name, count })
          : t("Le dossier « {{name}} » sera supprimé.", { name: folder.name }),
      { title: t("Supprimer le dossier ?"), kind: "warning", okLabel: t("Supprimer"), cancelLabel: t("Annuler") },
    );
    if (!ok) return;
    await run(() => ipc.folderDelete(folder.id));
    const state = app();
    if (state.selectedId && !state.index?.canvases.some((c) => c.id === state.selectedId))
      await select(state.index?.canvases[0]?.id ?? null);
  };

  /** Sous-menu « Déplacer vers » : la racine et tous les dossiers possibles */
  const moveMenu = (target: LibraryTarget): MenuEntry => {
    const current = parentOf(index, target);
    const move = (folder: Id | null) => () =>
      void run(() => (target.kind === "canvas" ? ipc.canvasMove(target.id, folder) : ipc.folderMove(target.id, folder)));
    const destinations = moveDestinations(index, target);
    return {
      label: t("Déplacer vers"),
      disabled: !destinations.length && current === null,
      submenu: [
        { label: t("Bibliothèque (racine)"), disabled: current === null, action: move(null) },
        ...(destinations.length ? (["separator"] as MenuEntry[]) : []),
        ...destinations.map((d) => ({ label: d.title, disabled: d.id === current, action: move(d.id) })),
      ],
    };
  };

  const openMenu = (e: React.MouseEvent, items: MenuEntry[]) => {
    e.preventDefault();
    e.stopPropagation();
    setMenu({ x: e.clientX, y: e.clientY, items });
  };

  const canvasMenu = (e: React.MouseEvent, entry: CanvasEntry) =>
    openMenu(e, [
      { label: t("Renommer"), action: () => setRenaming({ kind: "canvas", id: entry.id }) },
      { label: t("Dupliquer"), action: () => void run(async () => select((await ipc.canvasDuplicate(entry.id)).id)) },
      { label: t("Choisir une icône…"), action: () => app().pickIcon(entry.id) },
      moveMenu({ kind: "canvas", id: entry.id }),
      { label: t("Exporter en Markdown…"), action: () => void app().exportMarkdown(entry.id) },
      "separator",
      { label: t("Mettre à la corbeille"), danger: true, action: () => void deleteCanvas(entry) },
    ]);

  const folderMenu = (e: React.MouseEvent, folder: LibraryFolder) =>
    openMenu(e, [
      { label: t("Nouveau canvas ici"), action: () => void app().newCanvas(folder.id) },
      { label: t("Nouveau sous-dossier"), action: () => void app().newFolder(folder.id) },
      { label: t("Importer un dossier Markdown…"), action: () => void app().importMarkdown(folder.id) },
      "separator",
      { label: t("Renommer"), action: () => setRenaming({ kind: "folder", id: folder.id }) },
      moveMenu({ kind: "folder", id: folder.id }),
      "separator",
      { label: t("Supprimer le dossier"), danger: true, action: () => void deleteFolder(folder) },
    ]);

  const containerMenu = (e: React.MouseEvent, c: ContainerRef) =>
    openMenu(e, [
      { label: t("Afficher"), action: () => void app().showContainer(c) },
      "separator",
      { label: t("Ajouter à ce canvas (synchronisé)"), disabled: !hasCanvas, action: () => void app().insertContainer(c, true) },
      { label: t("Ajouter une copie indépendante"), disabled: !hasCanvas, action: () => void app().insertContainer(c, false) },
    ]);

  const rootMenu = (e: React.MouseEvent) =>
    openMenu(e, [
      { label: t("Nouveau canvas"), action: () => void app().newCanvas(null) },
      { label: t("Nouveau dossier"), action: () => void app().newFolder(null) },
      { label: t("Importer un dossier Markdown…"), action: () => void app().importMarkdown(null) },
    ]);

  /** `icon` : à la place de l'icône du canvas (boîte de réception) */
  const canvasRow = (entry: CanvasEntry, depth: number, icon?: React.ReactNode) => (
    <div
      key={entry.id}
      className={`sidebar-row${entry.id === selectedId ? " selected" : ""}`}
      style={{ paddingLeft: 8 + depth * 14 }}
      onPointerDown={(e) => pressToDrag(e, { kind: "canvas", id: entry.id, label: entry.name })}
      onClick={() => !consumeDragClick() && void select(entry.id)}
      onContextMenu={(e) => canvasMenu(e, entry)}
      onDoubleClick={() => setRenaming({ kind: "canvas", id: entry.id })}
    >
      {icon ?? <CanvasIcon icon={entry.icon} color={entry.color} />}
      {renaming?.kind === "canvas" && renaming.id === entry.id ? (
        <InlineRename
          value={entry.name}
          onDone={(name) => {
            setRenaming(null);
            if (name) void run(() => ipc.canvasRename(entry.id, name));
          }}
        />
      ) : (
        <span className="sidebar-row-name">{entry.name}</span>
      )}
      {entry.cardCount != null && <span className="sidebar-row-count">{entry.cardCount}</span>}
    </div>
  );

  const folderBranch = (folder: LibraryFolder, depth: number): React.ReactNode => (
    <div key={folder.id}>
      <div
        className={`sidebar-row folder${dropTarget === folder.id ? " drop-target" : ""}`}
        style={{ paddingLeft: 8 + depth * 14 }}
        data-drop-folder={folder.id}
        onPointerDown={(e) => pressToDrag(e, { kind: "folder", id: folder.id, label: folder.name })}
        onClick={() => !consumeDragClick() && void run(() => ipc.folderSetExpanded(folder.id, !folder.isExpanded))}
        onContextMenu={(e) => folderMenu(e, folder)}
        onDoubleClick={(e) => {
          e.stopPropagation();
          setRenaming({ kind: "folder", id: folder.id });
        }}
      >
        {folder.isExpanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
        {folder.isExpanded ? <FolderOpen size={15} strokeWidth={1.75} /> : <Folder size={15} strokeWidth={1.75} />}
        {renaming?.kind === "folder" && renaming.id === folder.id ? (
          <InlineRename
            value={folder.name}
            onDone={(name) => {
              setRenaming(null);
              if (name) void run(() => ipc.folderRename(folder.id, name));
            }}
          />
        ) : (
          <span className="sidebar-row-name">{folder.name}</span>
        )}
        <span className="sidebar-row-count">{canvasCountInTree(index, folder.id)}</span>
        <button
          className="icon-button sidebar-row-add"
          title={t("Nouveau canvas dans ce dossier")}
          onClick={(e) => {
            e.stopPropagation();
            void app().newCanvas(folder.id);
          }}
        >
          <Plus size={12} />
        </button>
      </div>
      {folder.isExpanded && tree(index, folder.id, depth + 1)}
    </div>
  );

  /** Titre de section, avec le nombre et des boutons qui apparaissent au survol (« ⋯ » toujours visible) */
  const folderSection = (folder: LibraryFolder): React.ReactNode => (
    <div key={folder.id} className="sidebar-section" data-drop-folder={folder.id}>
      <div
        className={`sidebar-section-header${dropTarget === folder.id ? " drop-target" : ""}`}
        onPointerDown={(e) => pressToDrag(e, { kind: "folder", id: folder.id, label: folder.name })}
        onClick={() => !consumeDragClick() && void run(() => ipc.folderSetExpanded(folder.id, !folder.isExpanded))}
        onContextMenu={(e) => folderMenu(e, folder)}
        onDoubleClick={(e) => {
          e.stopPropagation();
          setRenaming({ kind: "folder", id: folder.id });
        }}
      >
        {folder.isExpanded ? <ChevronDown size={11} strokeWidth={2.5} /> : <ChevronRight size={11} strokeWidth={2.5} />}
        {renaming?.kind === "folder" && renaming.id === folder.id ? (
          <InlineRename
            value={folder.name}
            onDone={(name) => {
              setRenaming(null);
              if (name) void run(() => ipc.folderRename(folder.id, name));
            }}
          />
        ) : (
          <span className="sidebar-section-name">{folder.name}</span>
        )}
        <span className="sidebar-section-count">{canvasCountInTree(index, folder.id)}</span>
        <button
          className="icon-button sidebar-section-action hover-only"
          title={t("Nouveau canvas dans ce dossier")}
          onClick={(e) => {
            e.stopPropagation();
            void app().newCanvas(folder.id);
          }}
        >
          <Plus size={12} />
        </button>
        <button className="icon-button sidebar-section-action" title={t("Options du dossier")} onClick={(e) => folderMenu(e, folder)}>
          <MoreHorizontal size={13} />
        </button>
      </div>
      {folder.isExpanded && tree(index, folder.id, 0)}
    </div>
  );

  const tree = (idx: LibraryIndex, parent: Id | null, depth: number): React.ReactNode => (
    <>
      {idx.folders.filter((f) => (f.parentID ?? null) === parent).sort(byName).map((f) => folderBranch(f, depth))}
      {idx.canvases.filter((c) => (c.folderID ?? null) === parent).sort(byName).map((c) => canvasRow(c, depth))}
    </>
  );

  const containerRow = (c: ContainerRef) => (
    // Comme `ContainerRow` en Swift : titre, puis son canvas (ou le nombre de canvas qui le partagent) ;
    // le nombre à droite est celui des éléments qu'il contient. Un clic l'affiche ; glissé sur le canvas, il s'y ajoute.
    <div
      key={`${c.canvasID}-${c.id}`}
      className="sidebar-row two-lines"
      title={t("Clic : afficher. Glisser sur le canvas : l'y ajouter, synchronisé (⌥ : copie indépendante).")}
      onPointerDown={(e) => pressToDrag(e, { kind: "container", container: c, label: c.title || t("Sans titre") })}
      onClick={() => !consumeDragClick() && void app().showContainer(c)}
      onContextMenu={(e) => containerMenu(e, c)}
    >
      {c.sharedID ? <RefreshCw size={14} strokeWidth={1.75} className="muted" /> : <SquareDashed size={14} strokeWidth={1.75} className="muted" />}
      <span className="sidebar-row-text">
        <span className="sidebar-row-name">{c.title || t("Sans titre")}</span>
        <span className="sidebar-row-detail">
          {c.canvasCount > 1 ? t("Synchronisé dans {{count}} canvas", { count: c.canvasCount }) : c.canvasName}
        </span>
      </span>
      <span
        className="sidebar-row-count"
        title={c.count === 1 ? t("1 élément dans ce conteneur") : t("{{count}} éléments dans ce conteneur", { count: c.count })}
      >
        {c.count}
      </span>
    </div>
  );

  return (
    <aside className="sidebar">
      <div className="titlebar-space sidebar-toolbar" data-tauri-drag-region>
        <button className="icon-button" title={t("Nouveau canvas") + " (⌘N)"} onClick={() => void app().newCanvas()}>
          <FilePlus size={16} strokeWidth={1.75} />
        </button>
        <button className="icon-button" title={t("Nouveau dossier") + " (⇧⌘N)"} onClick={() => void app().newFolder(null)}>
          <FolderPlus size={16} strokeWidth={1.75} />
        </button>
        {import.meta.env.DEV && (
          // Développement seulement : mesurer la fluidité du canvas (objectif : 500 éléments)
          <button
            className="icon-button"
            title="Créer un canvas de test (500 éléments)"
            onClick={() => void run(async () => select((await ipc.devCreateStressCanvas(500)).id))}
          >
            <FlaskConical size={16} strokeWidth={1.75} />
          </button>
        )}
        <button className="icon-button" title={t("Réduire la barre latérale")} onClick={() => updateSettings({ sidebarCollapsed: true })}>
          <PanelLeft size={16} strokeWidth={1.75} />
        </button>
      </div>

      <div className="sidebar-heading">{t("Bibliothèque")}</div>

      {/* Ressemble à un champ de recherche ; un clic ouvre la palette (⌘K) */}
      <button className="search-field" title={t("Rechercher un canvas, un contenu ou une commande (⌘K)")} onClick={() => app().setPalette(true)}>
        <Search size={14} />
        <span className="search-field-placeholder">{t("Rechercher…")}</span>
        <Keys combo="⌘K" />
      </button>

      <nav className={`sidebar-list${dropTarget === "root" ? " drop-target" : ""}`} data-drop-folder="" onContextMenu={rootMenu}>
        {/* En haut : la boîte de réception (captures rapides) et la chronologie de toute la bibliothèque */}
        <div className="sidebar-inbox">
          {inbox && canvasRow(inbox, 0, <Inbox size={15} strokeWidth={1.75} className="sidebar-nav-icon" />)}
          <div
            className={`sidebar-row${timelineOpen ? " selected" : ""}`}
            style={{ paddingLeft: 8 }}
            title={t("Toutes les cartes, par jour de création") + " (⌘Y)"}
            onClick={() => app().setTimelineOpen(!timelineOpen)}
          >
            <CalendarDays size={15} strokeWidth={1.75} className="sidebar-nav-icon" />
            <span className="sidebar-row-name">{t("Chronologie")}</span>
          </div>
        </div>
        {/* Canvas hors dossier (la racine) : section « Sans dossier », qui reçoit aussi les dépôts à la racine */}
        {(rootCanvases.length > 0 || rootFolders.length === 0) && (
          <div className="sidebar-section">
            <div className={`sidebar-section-header root${dropTarget === "root" ? " drop-target" : ""}`}>
              <span className="sidebar-section-name">{t("Sans dossier")}</span>
              <span className="sidebar-section-count">{rootCanvases.length}</span>
              <button className="icon-button sidebar-section-action" title={t("Nouveau canvas") + " (⌘N)"} onClick={() => void app().newCanvas(null)}>
                <Plus size={13} />
              </button>
            </div>
            {rootCanvases.map((c) => canvasRow(c, 0))}
          </div>
        )}
        {rootFolders.map(folderSection)}

        {/* Les conteneurs ne reçoivent rien : un dépôt ici ne range pas à la racine */}
        <div className="sidebar-section" data-drop-none>
          <div className="sidebar-section-header" onClick={() => updateSettings({ showContainers: !showContainers })}>
            {showContainers ? <ChevronDown size={11} strokeWidth={2.5} /> : <ChevronRight size={11} strokeWidth={2.5} />}
            <span className="sidebar-section-name">{t("Conteneurs")}</span>
            <span className="sidebar-section-count">{containers.length}</span>
          </div>
          {showContainers &&
            (containers.length ? containers.map(containerRow) : <div className="sidebar-empty">{t("Aucun conteneur")}</div>)}
        </div>
      </nav>

      {/* Réglages, version (les mises à jour arrivent à l'étape 8), puis le résumé de la bibliothèque */}
      <div className="sidebar-footer">
        <button className={`sidebar-row footer-row${settingsOpen ? " selected" : ""}`} onClick={() => app().setSettingsOpen(!settingsOpen)}>
          <Settings size={15} strokeWidth={1.75} />
          <span className="sidebar-row-name">{t("Réglages")}</span>
          <Keys combo="⌘," />
        </button>
        <UpdateRow version={info?.version ?? ""} />
        <div className="sidebar-summary">
          <span className="sidebar-summary-badge">Nu</span>
          <span className="sidebar-row-text">
            <strong>Nuvora</strong>
            <span className="sidebar-row-detail">
              {summary(t, index)}
            </span>
          </span>
        </div>
      </div>

      <DragGhost />
      {menu && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
    </aside>
  );
}

/** Version, puis « Rechercher les mises à jour » (app publiée) ; une mise à jour trouvée s'annonce ici, et un
 *  clic ouvre le panneau « Mises à jour » des réglages pour l'installer */
function UpdateRow({ version }: { version: string }) {
  const { t } = useTranslation();
  const status = useUpdater((s) => s.status);
  const next = useUpdater((s) => s.version);
  const app = useAppStore.getState;
  if (!updatesEnabled)
    return (
      <div className="sidebar-row footer-row static">
        <RefreshCw size={15} strokeWidth={1.75} />
        <span className="sidebar-row-name">{t("Version")}</span>
        <span className="sidebar-row-count">{version}</span>
      </div>
    );
  const available = status === "available" || status === "downloading" || status === "installing";
  const label = available
    ? t("Mise à jour {{version}}", { version: next })
    : status === "checking"
      ? t("Recherche…")
      : status === "upToDate"
        ? t("Nuvora est à jour")
        : t("Mises à jour");
  return (
    <button
      className={`sidebar-row footer-row${available ? " update" : ""}`}
      title={t("Version {{version}}", { version })}
      onClick={() => {
        if (available) app().setSettingsOpen(true);
        else void checkForUpdates();
      }}
    >
      {available ? <span className="update-dot" /> : <RefreshCw size={15} strokeWidth={1.75} />}
      <span className="sidebar-row-name">{label}</span>
      <span className="sidebar-row-count">{version}</span>
    </button>
  );
}

/** « 3 canvas · 42 cartes » */
function summary(t: TFunction, index: LibraryIndex): string {
  // La boîte de réception est affichée à part : elle ne compte pas comme un canvas (ses cartes, si)
  const canvases = index.canvases.filter((c) => c.id !== index.inboxID).length;
  const cards = index.canvases.reduce((sum, c) => sum + (c.cardCount ?? 0), 0);
  return `${canvases === 1 ? t("1 canvas") : t("{{count}} canvas", { count: canvases })} · ${cards === 1 ? t("1 carte") : t("{{count}} cartes", { count: cards })}`;
}

/** Barre latérale réduite : une colonne d'icônes (`rail` en Swift) */
function SidebarRail() {
  const { t } = useTranslation();
  const app = useAppStore.getState;
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  return (
    <aside className="sidebar rail">
      <div className="titlebar-space" data-tauri-drag-region />
      <button className="icon-button" title={t("Afficher la barre latérale")} onClick={() => updateSettings({ sidebarCollapsed: false })}>
        <PanelLeft size={17} strokeWidth={1.75} />
      </button>
      <button className="icon-button" title={t("Rechercher un canvas, un contenu ou une commande (⌘K)")} onClick={() => app().setPalette(true)}>
        <Search size={17} strokeWidth={1.75} />
      </button>
      <button className="icon-button" title={t("Nouveau canvas") + " (⌘N)"} onClick={() => void app().newCanvas()}>
        <FilePlus size={17} strokeWidth={1.75} />
      </button>
      <span className="header-spacer" />
      <button
        className={`icon-button ${settingsOpen ? "active" : ""}`}
        title={t("Réglages") + " (⌘,)"}
        onClick={() => app().setSettingsOpen(!settingsOpen)}
      >
        <Settings size={17} strokeWidth={1.75} />
      </button>
    </aside>
  );
}

/** Ce qu'on glisse, sous le pointeur */
function DragGhost() {
  const { t } = useTranslation();
  const payload = useDragStore((s) => s.payload);
  const x = useDragStore((s) => s.x);
  const y = useDragStore((s) => s.y);
  const target = useDragStore((s) => s.target);
  const copy = useDragStore((s) => s.copy);
  if (!payload) return null;
  const hint =
    payload.kind === "container"
      ? target
        ? copy
          ? t("Ajouter une copie indépendante")
          : t("Ajouter ici (synchronisé) — ⌥ : copie")
        : null
      : null;
  return (
    <div className={`drag-ghost${target ? "" : " refused"}`} style={{ left: x + 12, top: y + 10 }}>
      <span className="drag-ghost-label">{payload.label}</span>
      {hint && <span className="drag-ghost-hint">{hint}</span>}
    </div>
  );
}
