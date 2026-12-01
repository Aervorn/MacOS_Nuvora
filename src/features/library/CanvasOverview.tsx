import { useTranslation } from "react-i18next";
import { FileWarning } from "lucide-react";
import { useAppStore } from "../../app/store";

/** Zone principale sans canvas affiché : canvas illisible, ouverture en cours, ou aucun canvas. */
export function CanvasOverview() {
  const { t } = useTranslation();
  const openError = useAppStore((s) => s.openError);
  const selectedId = useAppStore((s) => s.selectedId);

  if (openError)
    return (
      <div className="overview">
        <FileWarning size={36} strokeWidth={1.5} className="error-text" />
        <h1>{t("Ce canvas ne peut pas être ouvert")}</h1>
        <p className="muted">{t("Son fichier n'est pas modifié. Tu peux le retrouver dans le dossier des données.")}</p>
        <pre className="error-detail">{openError}</pre>
      </div>
    );

  return (
    <div className="overview">
      <p className="muted">{selectedId ? t("Ouverture…") : t("Aucun canvas")}</p>
    </div>
  );
}
