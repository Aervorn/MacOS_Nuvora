import { create } from "zustand";
import { appInfo, type AppInfo } from "../lib/ipc";

// État global de l'app (zustand, comme Octopus).
// Rappel du piège noté pour Octopus : un sélecteur ne doit jamais renvoyer un nouveau tableau ou objet
// à chaque appel (`useStore((s) => s.x ?? [])`), sinon la page boucle et la fenêtre reste noire.

interface AppState {
  info: AppInfo | null;
  error: string | null;
  loadInfo: () => Promise<void>;
}

export const useAppStore = create<AppState>((set) => ({
  info: null,
  error: null,
  loadInfo: async () => {
    try {
      set({ info: await appInfo(), error: null });
    } catch (e) {
      set({ error: String(e) });
    }
  },
}));
