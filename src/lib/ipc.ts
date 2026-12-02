import { invoke } from "@tauri-apps/api/core";
import type { CanvasEntry } from "../bindings/CanvasEntry";
import type { CanvasEdit } from "../bindings/CanvasEdit";
import type { CanvasScene } from "../bindings/CanvasScene";
import type { ContainerRef } from "../bindings/ContainerRef";
import type { Edit as MarkdownEdit } from "../bindings/Edit";
import type { EditOutcome } from "../bindings/EditOutcome";
import type { HistoryState } from "../bindings/HistoryState";
import type { Id } from "../bindings/Id";
import type { ImportReport } from "../bindings/ImportReport";
import type { InspectTarget } from "../bindings/InspectTarget";
import type { Inspection } from "../bindings/Inspection";
import type { ItemColor } from "../bindings/ItemColor";
import type { Language } from "../bindings/Language";
import type { LibraryFolder } from "../bindings/LibraryFolder";
import type { LibraryIndex } from "../bindings/LibraryIndex";
import type { MarkdownBlock } from "../bindings/MarkdownBlock";
import type { LoadReport } from "../bindings/LoadReport";
import type { LoadedSettings } from "../bindings/LoadedSettings";
import type { Settings } from "../bindings/Settings";
import type { OpenedSession } from "../bindings/OpenedSession";
import type { SavedCanvas } from "../bindings/SavedCanvas";
import type { SourceStatus } from "../bindings/SourceStatus";
import type { TextRange } from "../bindings/TextRange";
import type { Viewport } from "../bindings/Viewport";

// Tous les appels au Rust passent par ici (comme `src/lib/ipc.ts` d'Octopus) : une fonction par commande
// Tauri (`src-tauri/src/commands.rs`). Les types viennent de `src/bindings/`, générés depuis le Rust par
// `cargo test` : ne pas les recopier à la main.

export interface LibraryLoaded {
  version: string;
  coreVersion: string;
  /** Dossier où la version Tauri écrit ses données (`Nuvora-dev` pendant la migration) */
  dataDir: string;
  index: LibraryIndex;
  report: LoadReport;
  /** Bibliothèque de la version Swift, lue sans rien modifier */
  swift: SourceStatus;
}

/** App qui montre les fichiers (`file_manager_info`) */
export interface FileManagerInfo {
  /** App utilisée avec les réglages actuels (« Finder », « Path Finder »…) */
  name: string;
  /** Remplaçant du Finder déclaré dans macOS (`null` : aucun) */
  detected: string | null;
}

export interface SwiftImported {
  report: ImportReport;
  library: LibraryLoaded;
}

/** Résultat d'une modification, d'une annulation ou d'un rétablissement */
export interface Edited {
  scene: CanvasScene;
  outcome: EditOutcome;
  history: HistoryState;
  /** Modification annulée ou rétablie */
  undone: string | null;
}

/** Import de fichiers : la nouvelle scène, et les fichiers qui n'ont pas pu être copiés */
export interface Imported extends Edited {
  failed: string[];
}

export const ipc = {
  libraryLoad: (language: Language) => invoke<LibraryLoaded>("library_load", { language }),
  libraryGet: () => invoke<LibraryIndex>("library_get"),
  librarySetLanguage: (language: Language) => invoke<void>("library_set_language", { language }),
  librarySearch: (query: string) => invoke<CanvasEntry[]>("library_search", { query }),
  libraryContainers: (selected: Id | null) => invoke<ContainerRef[]>("library_containers", { selected }),
  libraryCanvasesSharing: (sharedId: Id) => invoke<CanvasEntry[]>("library_canvases_sharing", { sharedId }),

  canvasCreate: (name: string | null, folderId: Id | null) => invoke<CanvasEntry>("canvas_create", { name, folderId }),
  canvasRename: (id: Id, name: string) => invoke<void>("canvas_rename", { id, name }),
  canvasMove: (id: Id, folderId: Id | null) => invoke<void>("canvas_move", { id, folderId }),
  /** Le canvas ouvert est enregistré d'abord, côté Rust */
  canvasDuplicate: (id: Id) => invoke<CanvasEntry>("canvas_duplicate", { id }),
  canvasDelete: (id: Id) => invoke<void>("canvas_delete", { id }),
  canvasSetIcon: (id: Id, icon: string | null) => invoke<void>("canvas_set_icon", { id, icon }),
  canvasSetColor: (id: Id, color: ItemColor | null) => invoke<void>("canvas_set_color", { id, color }),
  /** Image choisie comme icône : copiée dans le dossier des icônes et donnée au canvas ; renvoie son nom */
  canvasImportIcon: (id: Id, path: string) => invoke<string>("canvas_import_icon", { id, path }),
  /** Contenu d'une image d'icône (`file:<nom>`) */
  libraryIcon: (name: string) => invoke<ArrayBuffer>("library_icon", { name }),
  /** Le canvas devient le canvas ouvert : son document reste dans Rust (enregistrer la vue du précédent avant) */
  canvasOpen: (id: Id) => invoke<OpenedSession>("canvas_open", { id }),
  canvasScene: (id: Id) => invoke<CanvasScene>("canvas_scene", { id }),
  /** Enregistre le canvas ouvert avec cette position de la vue (le contenu seulement s'il a changé) */
  canvasSave: (id: Id, viewport: Viewport) => invoke<SavedCanvas>("canvas_save", { id, viewport }),
  /** Modification du canvas ouvert : renvoie la nouvelle scène. Même `group` : une seule entrée d'historique */
  canvasEdit: (id: Id, edit: CanvasEdit, group?: string) => invoke<Edited>("canvas_edit", { id, edit, group: group ?? null }),
  canvasUndo: (id: Id) => invoke<Edited>("canvas_undo", { id }),
  canvasRedo: (id: Id) => invoke<Edited>("canvas_redo", { id }),
  /** Fin d'un geste continu (la suite fera une nouvelle entrée d'historique) */
  canvasEndGroup: (id: Id) => invoke<void>("canvas_end_group", { id }),
  canvasClose: () => invoke<void>("canvas_close"),
  /** Panneau de détails : un élément ou un lien du canvas ouvert (`null` : il n'existe plus) */
  canvasInspect: (id: Id, target: InspectTarget) => invoke<Inspection | null>("canvas_inspect", { id, target }),
  /** Rendu Markdown d'un texte (aperçu de l'éditeur complet) */
  markdownBlocks: (text: string) => invoke<MarkdownBlock[]>("markdown_blocks", { text }),
  /** Mise en forme de la barre Markdown : nouveau texte et sélection (unités UTF-16) */
  markdownApply: (edit: MarkdownEdit, text: string, selection: TextRange, placeholder: string) =>
    invoke<{ text: string; selection: TextRange }>("markdown_apply", { edit, text, selection, placeholder }),

  folderCreate: (name: string | null, parentId: Id | null) => invoke<LibraryFolder>("folder_create", { name, parentId }),
  folderRename: (id: Id, name: string) => invoke<void>("folder_rename", { id, name }),
  folderMove: (id: Id, parentId: Id | null) => invoke<void>("folder_move", { id, parentId }),
  folderSetExpanded: (id: Id, expanded: boolean) => invoke<void>("folder_set_expanded", { id, expanded }),
  /** Étiquettes posées pour la première fois : inscrites dans la bibliothèque, avec leur couleur d'office */
  libraryRegisterTags: (names: string[]) => invoke<void>("library_register_tags", { names }),
  librarySetTagColor: (name: string, color: ItemColor) => invoke<void>("library_set_tag_color", { name, color }),
  folderCanvasCount: (id: Id) => invoke<number>("folder_canvas_count", { id }),
  folderDelete: (id: Id) => invoke<void>("folder_delete", { id }),

  /** Ajoute au canvas ouvert (`target`) un conteneur d'un autre canvas, centré sur ce point : synchronisé ou copie
      indépendante. Les deux canvas sont enregistrés d'abord, côté Rust ; renvoie la nouvelle scène */
  containerInsert: (sourceCanvas: Id, container: Id, target: Id, linked: boolean, center: { x: number; y: number }) =>
    invoke<Edited>("container_insert", { sourceCanvas, container, target, linked, centerX: center.x, centerY: center.y }),

  /** Copie des fichiers dans le canvas ouvert et les y pose, à partir de ce point (canvas) */
  canvasImportFiles: (id: Id, paths: string[], center: { x: number; y: number }) =>
    invoke<Imported>("canvas_import_files", { id, paths, centerX: center.x, centerY: center.y }),
  // (`canvas_import_data` reçoit des octets bruts : voir `importBlobs` dans `media/mediaActions.ts`)
  /** Aperçu d'un lien web lu par Rust ; `null` si le canvas a été fermé entre-temps */
  canvasLinkPreview: (id: Id, item: Id, url: string) => invoke<Edited | null>("canvas_link_preview", { id, item, url }),
  // (`canvas_add_recording` reçoit l'audio en octets bruts : voir `voice/VoiceRecorder.tsx`)
  /** Transcrit une note vocale ; rejet : un code (`denied`…) ou le message de macOS ; `null` si le canvas a été fermé */
  canvasTranscribe: (id: Id, item: Id) => invoke<Edited | null>("canvas_transcribe", { id, item }),
  /** Fichier du canvas ouvert, en octets (audio à décoder pour la forme d'onde) */
  canvasAssetBytes: (id: Id, asset: string) => invoke<ArrayBuffer>("canvas_asset_bytes", { id, asset }),
  /** Réglages Système : autorisation du micro ou de la reconnaissance vocale */
  openPrivacySettings: (pane: "microphone" | "speech") => invoke<void>("open_privacy_settings", { pane }),
  /** Texte du presse-papiers, lu par Rust (sans la bulle « Coller » de WebKit) */
  clipboardText: () => invoke<string>("clipboard_text"),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  /** Aperçu rapide de macOS, pour les documents que la page ne sait pas montrer */
  quickLook: (path: string) => invoke<void>("quick_look", { path }),
  exportFile: (from: string, to: string) => invoke<void>("export_file", { from, to }),
  /** Miniature Quick Look d'un document (chemin d'une image PNG), `null` s'il n'y en a pas */
  mediaThumbnail: (path: string, size: number) => invoke<string | null>("media_thumbnail", { path, size }),

  /** Réglages (`settings.json`) ; au premier lancement, ceux de la version Swift */
  settingsLoad: () => invoke<LoadedSettings>("settings_load"),
  settingsSave: (settings: Settings) => invoke<void>("settings_save", { settings }),
  /** Familles de polices installées sur le Mac */
  fontFamilies: () => invoke<string[]>("font_families"),
  fileManagerInfo: () => invoke<FileManagerInfo>("file_manager_info"),
  /** Montre un fichier ou un dossier dans le Finder, ou dans l'app choisie pour le remplacer */
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),

  swiftImport: (replace: boolean, language: Language) => invoke<SwiftImported>("swift_import", { replace, language }),

  /** Développement seulement : canvas d'environ `count` éléments pour tester la fluidité */
  devCreateStressCanvas: (count: number) => invoke<CanvasEntry>("dev_create_stress_canvas", { count }),
};
