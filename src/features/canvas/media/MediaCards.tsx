import { useContext, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  File, FileArchive, FileAudio, FileCode, FileImage, FileSpreadsheet, FileText, FileVideo, Image as ImageIcon, Play, Presentation,
  type LucideIcon,
} from "lucide-react";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import { ipc } from "../../../lib/ipc";
import { fileSize, formatDuration } from "../labels";
import { Exporting } from "../export/exportContext";
import { assetPath, assetUrl, extensionOf, mediaRead, preview } from "./mediaActions";

// Cartes des images, vidéos et documents (`ImageContent`, `VideoContent`, `DocumentContent` en Swift).
// Les cartes sont dessinées à leur taille dans le canvas ; le calque entier suit le zoom.

/** Au-delà de ce côté (pixels), une image s'affiche par sa miniature (une grande photo n'est pas décodée en entier) */
const THUMBNAIL_ABOVE = 2400;

/** Formats d'image que WebKit affiche lui-même ; les autres (ICNS, PSD, photos RAW…) passent par Quick Look */
const WEB_IMAGES = new Set(["png", "jpg", "jpeg", "jpe", "gif", "webp", "heic", "heif", "avif", "bmp", "ico", "svg", "tif", "tiff", "jxl"]);

/** L'image s'affiche-t-elle telle quelle dans la page ? */
export const showsInPage = (asset: string | undefined | null) => WEB_IMAGES.has(extensionOf(asset));

/** Miniatures Quick Look déjà demandées (chemin du fichier et taille → adresse de l'image) */
const thumbnails = new Map<string, Promise<string | null>>();

/** Miniatures demandées, pour que l'export attende celles qui arrivent */
export const pendingThumbnails = () => [...thumbnails.values()];

export function useThumbnail(path: string | null, size: number): string | null {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    setUrl(null);
    if (!path) return;
    const key = `${path}|${size}`;
    let request = thumbnails.get(key);
    if (!request) {
      request = ipc
        .mediaThumbnail(path, size)
        .then((png) => (png ? convertFileSrc(png) : null))
        .catch(() => null);
      thumbnails.set(key, request);
    }
    let live = true;
    void request.then((u) => live && setUrl(u));
    return () => {
      live = false;
    };
  }, [path, size]);
  return url;
}

/** Nom d'une image ou d'une vidéo, posé dans son coin (`MediaName`) */
function MediaName({ name }: { name?: string }) {
  return name ? <span className="media-name">{name}</span> : null;
}

export function ImageCard({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  const longest = Math.max(item.media?.pixelWidth ?? 0, item.media?.pixelHeight ?? 0);
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [item.asset]);
  // Miniature Quick Look : grande photo, format que WebKit ne lit pas, ou image que WebKit n'a pas su afficher
  const viaThumbnail = longest > THUMBNAIL_ABOVE || !showsInPage(item.asset) || failed;
  const thumbnail = useThumbnail(viaThumbnail ? assetPath(item.asset) : null, 1400);
  const src = viaThumbnail ? thumbnail : assetUrl(item.asset);
  const [broken, setBroken] = useState(false);
  useEffect(() => setBroken(false), [src]);
  return (
    <div className="media-card">
      {src && !broken ? (
        <img src={src} alt="" draggable={false} decoding="async" onError={() => (viaThumbnail ? setBroken(true) : setFailed(true))} />
      ) : (
        <div className="media-placeholder" title={broken ? t("Image illisible") : undefined}>
          <ImageIcon size={28} strokeWidth={1.4} />
        </div>
      )}
      <MediaName name={item.originalName} />
    </div>
  );
}

export function VideoCard({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  const url = assetUrl(item.asset);
  const duration = item.media?.duration;
  // Export : WebKit ne dessine pas une vidéo dans un PDF, sa miniature prend la place
  const exporting = useContext(Exporting);
  const still = useThumbnail(exporting ? assetPath(item.asset) : null, 1400);
  return (
    <div className="media-card video">
      {still && <img src={still} alt="" />}
      {url && !exporting && (
        // Image prise à une seconde (`#t=1`), comme la version Swift ; la durée et la taille sont lues ici
        <video src={`${url}#t=1`} preload="metadata" muted playsInline onLoadedMetadata={(e) => mediaRead(item, e.currentTarget)} />
      )}
      <button className="media-play" data-interactive title={t("Lire")} onClick={() => preview(item.id)}>
        <Play size={20} fill="currentColor" />
      </button>
      {duration != null && <span className="media-duration">{formatDuration(duration)}</span>}
      <MediaName name={item.originalName} />
    </div>
  );
}

/** Icône d'un document selon son extension (l'icône du Finder n'est pas accessible à la page) */
export function documentIcon(ext: string): LucideIcon {
  if (["pdf", "txt", "rtf", "md", "doc", "docx", "pages", "odt"].includes(ext)) return FileText;
  if (["xls", "xlsx", "csv", "numbers", "ods", "tsv"].includes(ext)) return FileSpreadsheet;
  if (["ppt", "pptx", "key", "odp"].includes(ext)) return Presentation;
  if (["zip", "rar", "7z", "tar", "gz", "dmg"].includes(ext)) return FileArchive;
  if (["js", "ts", "json", "html", "css", "swift", "rs", "py", "sh", "xml", "yml", "yaml"].includes(ext)) return FileCode;
  if (["png", "jpg", "jpeg", "gif", "svg"].includes(ext)) return FileImage;
  if (["mp4", "mov"].includes(ext)) return FileVideo;
  if (["mp3", "m4a", "wav"].includes(ext)) return FileAudio;
  return File;
}

export function DocumentCard({ item, width }: { item: CanvasItem; width: number }) {
  const { t } = useTranslation();
  const ext = extensionOf(item.asset);
  const Icon = documentIcon(ext);
  // Taille de la miniature : de quoi rester nette sur un écran Retina, par paliers (moins de miniatures)
  const size = Math.min(2048, Math.ceil((Math.max(160, width) * 2) / 400) * 400);
  const thumbnail = useThumbnail(assetPath(item.asset), size);
  const details = [
    ext.toUpperCase(),
    item.media?.pageCount ? (item.media.pageCount === 1 ? t("1 page") : t("{{count}} pages", { count: item.media.pageCount })) : "",
    item.media?.fileSize != null ? fileSize(t, item.media.fileSize) : "",
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <div className="document-card">
      <div className="document-preview">
        {thumbnail ? <img src={thumbnail} alt="" draggable={false} /> : <Icon size={56} strokeWidth={1.1} className="muted" />}
      </div>
      <div className="document-footer">
        <Icon size={20} strokeWidth={1.5} className="muted" />
        <span className="document-text">
          <strong>{item.originalName || item.asset}</strong>
          <span className="muted">{details}</span>
        </span>
      </div>
    </div>
  );
}
