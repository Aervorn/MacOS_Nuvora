import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { FileText, Folder, Sparkles } from "lucide-react";
import { useAppStore } from "./store";

/** Coque de l'app : barre latérale + zone principale. Le canvas la remplacera à l'étape 3. */
export function App() {
  const { t } = useTranslation();
  const info = useAppStore((s) => s.info);
  const error = useAppStore((s) => s.error);
  const loadInfo = useAppStore((s) => s.loadInfo);

  useEffect(() => {
    void loadInfo();
  }, [loadInfo]);

  const library = info?.swiftLibrary ?? null;

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="sidebar-title">{t("Bibliothèque")}</div>
        <nav className="sidebar-list">
          {library?.canvases.map((c) => (
            <div key={c.id} className="sidebar-row" title={[...c.folderPath, c.name].join(" › ")}>
              <FileText size={15} strokeWidth={1.75} />
              <span className="sidebar-row-name">{c.name}</span>
              {c.cardCount != null && <span className="sidebar-row-count">{c.cardCount}</span>}
            </div>
          ))}
          {info && !library && <div className="sidebar-empty">{t("Aucune bibliothèque trouvée pour l'instant")}</div>}
        </nav>
      </aside>

      <main className="main">
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="welcome">
          <Sparkles size={36} strokeWidth={1.5} className="welcome-icon" />
          <h1>{t("Nuvora passe à Tauri")}</h1>
          <p className="muted">
            {t("Cette fenêtre est le socle de la nouvelle version. Le canvas arrive à l'étape 3 du plan de migration.")}
          </p>

          {error && <div className="banner error">{t("Le cœur Rust ne répond pas")} : {error}</div>}

          {info && (
            <dl className="facts">
              <dt>{t("Cœur Rust")}</dt>
              <dd>
                nuvora-core {info.coreVersion} · app {info.version}
              </dd>
              <dt>{t("Dossier des données")}</dt>
              <dd className="mono">{info.dataDir}</dd>
              {library && (
                <>
                  <dt>{t("Canvas")}</dt>
                  <dd>
                    {library.canvases.length} · <Folder size={13} className="inline-icon" /> {library.folderCount}{" "}
                    {t("Dossiers").toLowerCase()} — <span className="mono">{library.source}</span>
                  </dd>
                </>
              )}
              {info.swiftLibraryError && (
                <>
                  <dt>library.json</dt>
                  <dd className="error-text">{info.swiftLibraryError}</dd>
                </>
              )}
            </dl>
          )}
        </div>
      </main>
    </div>
  );
}
