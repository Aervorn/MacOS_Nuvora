import { invoke } from "@tauri-apps/api/core";

// Tous les appels au Rust passent par ici (comme `src/lib/ipc.ts` d'Octopus) : un type par réponse,
// une fonction par commande Tauri. À l'étape 2, ces types seront générés depuis le Rust (specta).

export interface CanvasSummary {
  id: string;
  name: string;
  folderPath: string[];
  cardCount: number | null;
  modifiedAt: string;
}

export interface LibrarySummary {
  /** Dossier lu (lecture seule) */
  source: string;
  folderCount: number;
  canvases: CanvasSummary[];
}

export interface AppInfo {
  version: string;
  coreVersion: string;
  /** Dossier où la version Tauri écrira ses données (`Nuvora-dev` pendant la migration) */
  dataDir: string;
  /** Bibliothèque de la version Swift, lue sans rien modifier (absente si introuvable ou illisible) */
  swiftLibrary: LibrarySummary | null;
  swiftLibraryError: string | null;
}

export const appInfo = () => invoke<AppInfo>("app_info");
