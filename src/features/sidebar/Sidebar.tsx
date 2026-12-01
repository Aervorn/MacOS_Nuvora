import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ChevronDown, ChevronRight, FilePlus, FileText, FlaskConical, Folder, FolderOpen, FolderPlus, HardDrive, RefreshCw, Search, SquareDashed } from "lucide-react";
import { useAppStore } from "../../app/store";
import { ipc } from "../../lib/ipc";
import { ContextMenu, type MenuEntry } from "../../ui/ContextMenu";
import { InlineRename } from "../../ui/InlineRename";
import type { CanvasEntry } from "../../bindings/CanvasEntry";
import type { Id } from "../../bindings/Id";
import type { LibraryFolder } from "../../bindings/LibraryFolder";
import type { LibraryIndex } from "../../bindings/LibraryIndex";

// Tri comme `localizedStandardCompare` (Finder) : sans casse ni accents, nombres par valeur
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const byName = <T extends { name: string }>(a: T, b: T) => collator.compare(a.name, b.name);

type Renaming = { kind: "canvas" | "folder"; id: Id } | null;
type Menu = { x: number; y: number; items: MenuEntry[] } | null;

/** Barre latérale : recherche, dossiers et canvas, liste des conteneurs. */
export function Sidebar() {
  const { t } = useTranslation();
  const index = useAppStore((s) => s.index);
  const info = useAppStore((s) => s.info);
  const query = useAppStore((s) => s.query);
  const results = useAppStore((s) => s.results);
  const containers = useAppStore((s) => s.containers);
  const selectedId = useAppStore((s) => s.selectedId);
  const select = useAppStore((s) => s.select);
  const setQuery = useAppStore((s) => s.setQuery);
  const run = useAppStore((s) => s.run);
  const [renaming, setRenaming] = useState<Renaming>(null);
  const [menu, setMenu] = useState<Menu>(null);
  const [showContainers, setShowContainers] = useState(true);

  if (!index) return <aside className="sidebar" />;

  /** Dossier où créer un nouveau canvas : celui du canvas affiché (comme la version Swift) */
  const currentFolder = index.canvases.find((c) => c.id === selectedId)?.folderID ?? null;

  const newCanvas = (folder: Id | null) =>
    run(async () => {
      const entry = await ipc.canvasCreate(null, folder);
      await select(entry.id);
      setRenaming({ kind: "canvas", id: entry.id });
    });

  const newFolder = (parent: Id | null) =>
    run(async () => {
      const folder = await ipc.folderCreate(null, parent);
      setRenaming({ kind: "folder", id: folder.id });
    });

  const deleteCanvas = async (entry: CanvasEntry) => {
    const ok = await ask(t("Le canvas « {{name}} » et ses fichiers iront à la corbeille. Tu pourras le récupérer depuis le Finder.", { name: entry.name }), {
      title: t("Supprimer le canvas ?"),
      kind: "warning",
      okLabel: t("Mettre à la corbeille"),
      cancelLabel: t("Annuler"),
    });
    if (!ok) return;
    await run(() => ipc.canvasDelete(entry.id));
    if (selectedId === entry.id) await select(useAppStore.getState().index?.canvases[0]?.id ?? null);
  };

  const deleteFolder = async (folder: LibraryFolder) => {
    const count = await ipc.folderCanvasCount(folder.id);
    const ok = await ask(
      count > 0
        ? t("Le dossier « {{name}} », ses sous-dossiers et leurs {{count}} canvas iront à la corbeille.", { name: folder.name, count })
        : t("Le dossier « {{name}} » sera supprimé.", { name: folder.name }),
      { title: t("Supprimer le dossier ?"), kind: "warning", okLabel: t("Supprimer"), cancelLabel: t("Annuler") },
    );
    if (!ok) return;
    await run(() => ipc.folderDelete(folder.id));
    const state = useAppStore.getState();
    if (state.selectedId && !state.index?.canvases.some((c) => c.id === state.selectedId))
      await select(state.index?.canvases[0]?.id ?? null);
  };

  const canvasMenu = (e: React.MouseEvent, entry: CanvasEntry) => {
    e.preventDefault();
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: t("Renommer"), action: () => setRenaming({ kind: "canvas", id: entry.id }) },
        { label: t("Dupliquer"), action: () => run(async () => select((await ipc.canvasDuplicate(entry.id)).id)) },
        ...(entry.folderID ? [{ label: t("Sortir du dossier"), action: () => run(() => ipc.canvasMove(entry.id, null)) }] : []),
        "separator",
        { label: t("Mettre à la corbeille"), danger: true, action: () => void deleteCanvas(entry) },
      ],
    });
  };

  const folderMenu = (e: React.MouseEvent, folder: LibraryFolder) => {
    e.preventDefault();
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: t("Nouveau canvas ici"), action: () => void newCanvas(folder.id) },
        { label: t("Nouveau dossier ici"), action: () => void newFolder(folder.id) },
        { label: t("Renommer"), action: () => setRenaming({ kind: "folder", id: folder.id }) },
        "separator",
        { label: t("Supprimer le dossier"), danger: true, action: () => void deleteFolder(folder) },
      ],
    });
  };

  const canvasRow = (entry: CanvasEntry, depth: number) => (
    <div
      key={entry.id}
      className={`sidebar-row${entry.id === selectedId ? " selected" : ""}`}
      style={{ paddingLeft: 8 + depth * 14 }}
      onClick={() => void select(entry.id)}
      onContextMenu={(e) => canvasMenu(e, entry)}
      onDoubleClick={() => setRenaming({ kind: "canvas", id: entry.id })}
    >
      <CanvasIcon entry={entry} />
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
        className="sidebar-row folder"
        style={{ paddingLeft: 8 + depth * 14 }}
        onClick={() => void run(() => ipc.folderSetExpanded(folder.id, !folder.isExpanded))}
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
      </div>
      {folder.isExpanded && tree(index, folder.id, depth + 1)}
    </div>
  );

  const tree = (idx: LibraryIndex, parent: Id | null, depth: number): React.ReactNode => (
    <>
      {idx.folders.filter((f) => (f.parentID ?? null) === parent).sort(byName).map((f) => folderBranch(f, depth))}
      {idx.canvases.filter((c) => (c.folderID ?? null) === parent).sort(byName).map((c) => canvasRow(c, depth))}
    </>
  );

  return (
    <aside className="sidebar">
      <div className="titlebar-space sidebar-toolbar" data-tauri-drag-region>
        <button className="icon-button" title={t("Nouveau canvas")} onClick={() => void newCanvas(currentFolder)}>
          <FilePlus size={16} strokeWidth={1.75} />
        </button>
        <button className="icon-button" title={t("Nouveau dossier")} onClick={() => void newFolder(null)}>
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
      </div>

      <label className="search-field">
        <Search size={13} />
        <input
          type="search"
          placeholder={t("Rechercher")}
          value={query}
          onChange={(e) => void setQuery(e.target.value)}
          onKeyDown={(e) => e.code === "Escape" && void setQuery("")}
        />
      </label>

      <nav className="sidebar-list">
        {results ? (
          results.length ? (
            results.map((c) => canvasRow(c, 0))
          ) : (
            <div className="sidebar-empty">{t("Aucun résultat")}</div>
          )
        ) : (
          <>
            <div className="sidebar-title">{t("Bibliothèque")}</div>
            {tree(index, null, 0)}

            <div className="sidebar-title clickable" onClick={() => setShowContainers(!showContainers)}>
              {showContainers ? <ChevronDown size={11} /> : <ChevronRight size={11} />} {t("Conteneurs")}
            </div>
            {showContainers &&
              (containers.length ? (
                containers.map((c) => (
                  // Comme `ContainerRow` en Swift : titre, puis son canvas (ou le nombre de canvas qui le partagent) ;
                  // le nombre à droite est celui des éléments qu'il contient
                  <div key={`${c.canvasID}-${c.id}`} className="sidebar-row two-lines" onClick={() => void select(c.canvasID)}>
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
                ))
              ) : (
                <div className="sidebar-empty">{t("Aucun conteneur")}</div>
              ))}
          </>
        )}
      </nav>

      {info && (
        <button className="sidebar-footer" title={info.dataDir} onClick={() => void revealItemInDir(info.dataDir)}>
          <HardDrive size={13} /> <span>{t("Afficher le dossier des données")}</span>
        </button>
      )}

      {menu && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
    </aside>
  );
}

/** Icône d'un canvas : emoji choisi, sinon icône de document teintée de sa couleur. Les symboles SF et images
 *  personnelles de la version Swift seront repris à l'étape 5. */
function CanvasIcon({ entry }: { entry: CanvasEntry }) {
  if (entry.icon?.startsWith("emoji:")) return <span className="canvas-emoji">{entry.icon.slice(6)}</span>;
  const color = entry.color && entry.color !== "plain" ? `var(--item-${entry.color})` : undefined;
  return <FileText size={15} strokeWidth={1.75} style={{ color }} />;
}
