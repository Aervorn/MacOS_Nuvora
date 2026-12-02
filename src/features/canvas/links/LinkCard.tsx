import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ExternalLink, Globe, LoaderCircle } from "lucide-react";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import { assetUrl } from "../media/mediaActions";
import { openLink, useLinkStore } from "./linkActions";
import { displayHost } from "./webAddress";
import { TagPills } from "../tags/TagPills";

// Carte d'un lien web (`LinkContent` en Swift) : l'image de la page en haut s'il y en a une, puis l'icône du site,
// son nom, un bouton pour l'ouvrir, et le titre (personnalisé, sinon celui de la page, sinon l'adresse).

/** Hauteur de la partie texte : l'image prend le reste de la carte (Swift : 86) */
const TEXT_HEIGHT = 86;

export function LinkCard({ item, height }: { item: CanvasItem; height: number }) {
  const { t } = useTranslation();
  const fetching = useLinkStore((s) => s.fetching.has(item.id));
  const image = useLoadable(assetUrl(item.preview?.imageAsset));
  const icon = useLoadable(assetUrl(item.preview?.iconAsset));
  // Les étiquettes prennent une ligne de plus sous le titre
  const imageHeight = Math.max(0, height - TEXT_HEIGHT - (item.tags?.length ? 24 : 0));

  const title =
    item.text || item.preview?.title || (fetching ? t("Chargement de l'aperçu…") : (item.url ?? t("Lien web")));

  return (
    <div className="link-card">
      {image.src ? (
        <img className="link-image" style={{ height: imageHeight }} src={image.src} alt="" draggable={false} onError={image.failed} />
      ) : fetching && height > 150 ? (
        <div className="link-image link-loading" style={{ height: imageHeight }}>
          <LoaderCircle size={16} className="spinning" />
        </div>
      ) : null}
      <div className="link-text">
        <div className="link-host muted">
          {icon.src ? (
            <img className="link-icon" src={icon.src} alt="" draggable={false} onError={icon.failed} />
          ) : (
            <Globe size={11} />
          )}
          <span className="link-host-name">{displayHost(item.url)}</span>
          <button
            className="link-open"
            data-interactive
            title={t("Ouvrir dans le navigateur")}
            onClick={() => openLink(item.id)}
          >
            <ExternalLink size={13} />
          </button>
        </div>
        <strong className="link-title clamp-2">{title}</strong>
        <TagPills tags={item.tags} />
      </div>
    </div>
  );
}

/** Image à montrer tant qu'elle se charge bien (une image illisible fait place à l'icône par défaut) */
function useLoadable(src: string | null) {
  const [broken, setBroken] = useState<string | null>(null);
  useEffect(() => setBroken(null), [src]);
  return { src: src && src !== broken ? src : null, failed: () => setBroken(src) };
}
