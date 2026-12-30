import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { Toaster, UpdateDialog, showToast } from "aervorn-ui";
import { useAppStore } from "./store";
import { Sidebar } from "../features/sidebar/Sidebar";
import { CanvasOverview } from "../features/library/CanvasOverview";
import { CanvasScreen } from "../features/canvas/CanvasScreen";
import { ImportBanner } from "../features/migration/ImportBanner";
import { CommandPalette } from "../features/palette/CommandPalette";
import { IconPicker } from "../features/library/IconPicker";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { TimelineScreen } from "../features/timeline/TimelineScreen";
import { updater } from "./updater";
import { AboutDialog } from "../features/about/AboutDialog";

/** Coque de l'app : barre latérale + zone principale (le canvas ouvert, ou un état vide / illisible). */
export function App() {
  const { t } = useTranslation();
  const load = useAppStore((s) => s.load);
  const error = useAppStore((s) => s.error);
  const notice = useAppStore((s) => s.notice);
  const dismiss = useAppStore((s) => s.dismiss);
  const info = useAppStore((s) => s.info);
  const opened = useAppStore((s) => s.opened);
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  const timelineOpen = useAppStore((s) => s.timelineOpen);

  // Une confirmation (import terminé, export…) s'affiche en toast ; un problème reste en bandeau jusqu'à sa fermeture.
  useEffect(() => {
    if (!notice) return;
    showToast(notice);
    useAppStore.setState({ notice: null });
  }, [notice]);

  useEffect(() => {
    void load();
  }, [load]);

  // Fenêtre principale seulement, et les réglages sont déjà lus (`main.tsx`) : l'ancien choix peut être repris
  useEffect(() => updater.start(), []);

  // Raccourcis de l'app (menus « Fichier » et « Présentation » de la version Swift), valables partout, même
  // pendant une saisie : ⌘K palette, ⌘N nouveau canvas, ⇧⌘N nouveau dossier, ⌘, réglages
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
      // Raccourci en cours d'enregistrement dans les réglages : il est pour le champ
      if (document.activeElement?.hasAttribute("data-recording")) return;
      const letter = e.key.length === 1 ? e.key.toLowerCase() : "";
      const app = useAppStore.getState();
      if (letter === "k" && !e.shiftKey) app.setPalette(!app.paletteOpen);
      else if (e.key === "," && !e.shiftKey) {
        app.setPalette(false);
        app.setSettingsOpen(!app.settingsOpen);
      }
      else if (letter === "n" && !app.paletteOpen) {
        if (e.shiftKey) void app.newFolder(null);
        else void app.newCanvas();
      } else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);

  return (
    <div className="shell">
      <Sidebar />
      <main className="main">
        {/* Par-dessus le canvas, sous son en-tête */}
        <div className="banner-stack">
          <ImportBanner />
          {error && (
            <div className="banner error">
              <span>{error}</span>
              <button className="icon-button" title={t("Fermer")} onClick={dismiss}>
                <X size={14} />
              </button>
            </div>
          )}
        </div>
        {settingsOpen ? (
          <SettingsScreen />
        ) : timelineOpen ? (
          <TimelineScreen />
        ) : opened ? (
          <CanvasScreen />
        ) : (
          <div className="titlebar-space" data-tauri-drag-region />
        )}
        {!opened && !settingsOpen && !timelineOpen && <CanvasOverview />}
        {info && !opened && !settingsOpen && !timelineOpen && (
          <footer className="version-footer muted">
            Nuvora {info.version} · nuvora-core {info.coreVersion} · <span className="mono">{info.dataDir}</span>
          </footer>
        )}
      </main>
      <CommandPalette />
      <IconPicker />
      <AboutDialog />
      <UpdateDialog updater={updater} />
      <Toaster />
    </div>
  );
}
