import { invoke } from "@tauri-apps/api/core";
import type { CanvasEntry } from "../bindings/CanvasEntry";
import type { CanvasFile } from "../bindings/CanvasFile";
import type { ContainerInsert } from "../bindings/ContainerInsert";
import type { ContainerRef } from "../bindings/ContainerRef";
import type { Id } from "../bindings/Id";
import type { ImportReport } from "../bindings/ImportReport";
import type { ItemColor } from "../bindings/ItemColor";
import type { Language } from "../bindings/Language";
import type { LibraryFolder } from "../bindings/LibraryFolder";
import type { LibraryIndex } from "../bindings/LibraryIndex";
import type { LoadReport } from "../bindings/LoadReport";
import type { OpenedCanvas } from "../bindings/OpenedCanvas";
import type { SavedCanvas } from "../bindings/SavedCanvas";
import type { SourceStatus } from "../bindings/SourceStatus";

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

export interface SwiftImported {
  report: ImportReport;
  library: LibraryLoaded;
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
  /** Enregistrer d'abord le canvas s'il est ouvert */
  canvasDuplicate: (id: Id) => invoke<CanvasEntry>("canvas_duplicate", { id }),
  canvasDelete: (id: Id) => invoke<void>("canvas_delete", { id }),
  canvasSetIcon: (id: Id, icon: string | null) => invoke<void>("canvas_set_icon", { id, icon }),
  canvasSetColor: (id: Id, color: ItemColor | null) => invoke<void>("canvas_set_color", { id, color }),
  canvasOpen: (id: Id) => invoke<OpenedCanvas>("canvas_open", { id }),
  canvasSave: (id: Id, file: CanvasFile, contentChanged: boolean) =>
    invoke<SavedCanvas>("canvas_save", { id, file, contentChanged }),

  folderCreate: (name: string | null, parentId: Id | null) => invoke<LibraryFolder>("folder_create", { name, parentId }),
  folderRename: (id: Id, name: string) => invoke<void>("folder_rename", { id, name }),
  folderMove: (id: Id, parentId: Id | null) => invoke<void>("folder_move", { id, parentId }),
  folderSetExpanded: (id: Id, expanded: boolean) => invoke<void>("folder_set_expanded", { id, expanded }),
  folderCanvasCount: (id: Id) => invoke<number>("folder_canvas_count", { id }),
  folderDelete: (id: Id) => invoke<void>("folder_delete", { id }),

  /** Enregistrer d'abord les deux canvas */
  containerPrepareInsert: (sourceCanvas: Id, container: Id, target: Id, linked: boolean) =>
    invoke<ContainerInsert>("container_prepare_insert", { sourceCanvas, container, target, linked }),

  swiftImport: (replace: boolean, language: Language) => invoke<SwiftImported>("swift_import", { replace, language }),
};
