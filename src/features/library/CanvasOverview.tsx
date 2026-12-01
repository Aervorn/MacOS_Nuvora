import { useTranslation } from "react-i18next";
import { Box, FileWarning, Link2, StickyNote } from "lucide-react";
import { useAppStore } from "../../app/store";
import type { ItemKind } from "../../bindings/ItemKind";

const KIND_LABELS: Record<ItemKind, string> = {
  note: "Notes",
  voice: "Notes vocales",
  image: "Images",
  video: "Vidéos",
  document: "Documents",
  link: "Liens web",
  container: "Conteneurs",
};

/** Résumé du canvas ouvert. Le vrai canvas le remplacera à l'étape 3. */
export function CanvasOverview() {
  const { t } = useTranslation();
  const opened = useAppStore((s) => s.opened);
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

  if (!opened)
    return (
      <div className="overview">
        <p className="muted">{selectedId ? t("Ouverture…") : t("Aucun canvas")}</p>
      </div>
    );

  const { document: doc, viewport } = opened.file;
  const counts = new Map<ItemKind, number>();
  for (const item of doc.items) counts.set(item.kind, (counts.get(item.kind) ?? 0) + 1);
  const shared = doc.items.filter((i) => i.sharedID).length;

  return (
    <div className="overview">
      <h1>{opened.entry.name}</h1>
      <p className="muted">{t("Le canvas interactif arrive à l'étape 3. En attendant, voici ce que contient ce canvas.")}</p>

      <div className="overview-grid">
        {[...counts.entries()].map(([kind, count]) => (
          <div key={kind} className="stat">
            <span className="stat-value">{count}</span>
            <span className="stat-label">{t(KIND_LABELS[kind])}</span>
          </div>
        ))}
        <div className="stat">
          <span className="stat-value">{doc.connections.length}</span>
          <span className="stat-label">{t("Liens entre éléments")}</span>
        </div>
      </div>

      <dl className="facts">
        <dt>{t("Modifié")}</dt>
        <dd>{new Date(opened.entry.modifiedAt).toLocaleString()}</dd>
        <dt>{t("Vue")}</dt>
        <dd>{viewport ? `${Math.round(viewport.zoom * 100)} %` : t("jamais ouvert (cadrage automatique)")}</dd>
        {shared > 0 && (
          <>
            <dt>
              <Link2 size={12} className="inline-icon" /> {t("Synchronisés")}
            </dt>
            <dd>{t("{{count}} conteneurs partagés avec d'autres canvas", { count: shared })}</dd>
          </>
        )}
        {opened.pulledShared > 0 && (
          <>
            <dt>{t("Mis à jour")}</dt>
            <dd>{t("{{count}} conteneurs ont reçu la dernière version d'un autre canvas", { count: opened.pulledShared })}</dd>
          </>
        )}
        {opened.prunedAssets.length > 0 && (
          <>
            <dt>{t("Nettoyage")}</dt>
            <dd>{t("{{count}} fichiers inutilisés supprimés", { count: opened.prunedAssets.length })}</dd>
          </>
        )}
      </dl>

      <ul className="item-list">
        {doc.items
          .filter((i) => i.kind === "note" || i.kind === "container")
          .slice(0, 12)
          .map((i) => (
            <li key={i.id}>
              {i.kind === "container" ? <Box size={13} /> : <StickyNote size={13} />}
              <span>{firstLine(i.text) || t("Sans titre")}</span>
            </li>
          ))}
      </ul>
    </div>
  );
}

/** Première ligne lisible d'une note (sans `#`, `**`, `-`), comme `NoteMarkdown.title` */
function firstLine(text: string): string {
  const line = text.split("\n").find((l) => l.trim()) ?? "";
  return line.replace(/^\s*(#{1,6}\s|[-*•]\s(\[[ xX]\]\s)?|>\s?)/, "").replaceAll("**", "").replaceAll("`", "").trim();
}
