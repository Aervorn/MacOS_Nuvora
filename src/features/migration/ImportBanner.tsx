import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { Download } from "lucide-react";
import { useAppStore } from "../../app/store";

/**
 * Propose de copier la bibliothèque de l'app publiée (`Nuvora/`) dans le dossier de développement
 * (`Nuvora-dev/`). Le dossier `Nuvora/` n'est jamais modifié. Seulement en développement : l'app publiée
 * travaille directement dans `Nuvora/` (Rust ne lui signale alors aucune bibliothèque à importer).
 */
export function ImportBanner() {
  const { t } = useTranslation();
  const info = useAppStore((s) => s.info);
  const index = useAppStore((s) => s.index);
  const importSwift = useAppStore((s) => s.importSwift);
  const [busy, setBusy] = useState(false);
  const [hidden, setHidden] = useState(false);

  const swift = info?.swift;
  if (!info || !swift?.exists || swift.error || !index || hidden) return null;
  // Proposé seulement tant que le dossier de travail ne contient que le canvas d'accueil : après un import
  // (ou dès qu'on y travaille), le bandeau ne revient plus. Pour réimporter : mettre Nuvora-dev à la corbeille.
  const onlyWelcome = index.canvases.length <= 1 && index.folders.length === 0;
  if (!onlyWelcome || swift.canvasCount === 0) return null;

  const run = async () => {
    const hasData = index.canvases.length > 0 || index.folders.length > 0;
    if (hasData) {
      const ok = await ask(
        t("Le contenu actuel de {{dir}} ira à la corbeille, puis ta bibliothèque Swift y sera copiée. La version Swift n'est pas modifiée.", {
          dir: info.dataDir,
        }),
        { title: t("Importer depuis Nuvora (Swift) ?"), kind: "warning", okLabel: t("Importer"), cancelLabel: t("Annuler") },
      );
      if (!ok) return;
    }
    setBusy(true);
    await importSwift(hasData);
    setBusy(false);
    setHidden(true);
  };

  return (
    <div className="banner import-banner">
      <Download size={16} />
      <span>
        {t("Bibliothèque Swift trouvée : {{canvases}} canvas, {{folders}} dossiers. Copie-la ici pour tester la version Tauri sur tes vraies données (l'original n'est pas touché).", {
          canvases: swift.canvasCount,
          folders: swift.folderCount,
        })}
      </span>
      <button className="button" disabled={busy} onClick={() => void run()}>
        {busy ? t("Import…") : t("Importer")}
      </button>
      <button className="button plain" onClick={() => setHidden(true)}>
        {t("Plus tard")}
      </button>
    </div>
  );
}
