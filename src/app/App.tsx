import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { useAppStore } from "./store";
import { Sidebar } from "../features/sidebar/Sidebar";
import { CanvasOverview } from "../features/library/CanvasOverview";
import { ImportBanner } from "../features/migration/ImportBanner";

/** Coque de l'app : barre latérale + zone principale (le canvas à partir de l'étape 3). */
export function App() {
  const { t } = useTranslation();
  const load = useAppStore((s) => s.load);
  const error = useAppStore((s) => s.error);
  const notice = useAppStore((s) => s.notice);
  const dismiss = useAppStore((s) => s.dismiss);
  const info = useAppStore((s) => s.info);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <div className="shell">
      <Sidebar />
      <main className="main">
        <div className="titlebar-space" data-tauri-drag-region />
        <ImportBanner />
        {(error || notice) && (
          <div className={`banner ${error ? "error" : ""}`}>
            <span>{error ?? notice}</span>
            <button className="icon-button" title={t("Fermer")} onClick={dismiss}>
              <X size={14} />
            </button>
          </div>
        )}
        <CanvasOverview />
        {info && (
          <footer className="version-footer muted">
            Nuvora {info.version} · nuvora-core {info.coreVersion} · <span className="mono">{info.dataDir}</span>
          </footer>
        )}
      </main>
    </div>
  );
}
