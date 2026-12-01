import { memo } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, File, Film, Globe, Image, Link, Mic, Play, RefreshCw, SquareDashed, StickyNote } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { CollapsedSummary } from "../../bindings/CollapsedSummary";
import type { ItemColor } from "../../bindings/ItemColor";
import type { ItemKind } from "../../bindings/ItemKind";
import { box, type Box } from "./geometry";

// Cartes du canvas, en version simple pour l'étape 3a : chaque type a sa forme et son titre ; le vrai
// contenu (Markdown complet, images, lecteurs audio et vidéo, aperçus de liens) arrive aux étapes 4 et 6.
// Les cartes sont dessinées à leur taille dans le canvas ; c'est le calque entier qui suit le zoom.

export const KIND_ICONS: Record<ItemKind, LucideIcon> = {
  note: StickyNote,
  voice: Mic,
  image: Image,
  video: Film,
  document: File,
  link: Link,
  container: SquareDashed,
};

/** Variable CSS de la teinte (`null` : neutre) */
export const tint = (color: ItemColor): string | null => (color === "plain" ? null : `var(--item-${color})`);

interface Props {
  item: CanvasItem;
  /** Résumé affiché dans l'en-tête d'un conteneur réduit */
  summary?: CollapsedSummary;
  /** Cadre provisoire pendant un déplacement ou un redimensionnement */
  frame?: Box;
}

/** Un élément posé sur le canvas, à sa position dans le canvas */
export const ItemCard = memo(function ItemCard({ item, summary, frame: moving }: Props) {
  const frame = moving ?? box(item.frame);
  const color = tint(item.color);
  const style = {
    transform: `translate(${frame.x}px, ${frame.y}px)`,
    width: frame.width,
    height: frame.height,
    "--tint": color ?? undefined,
  } as React.CSSProperties;

  if (item.kind === "container")
    return (
      <div
        className={`canvas-item container ${item.collapsed ? "collapsed" : ""} ${color ? "tinted" : ""}`}
        style={style}
        data-item-id={item.id}
      >
        <ContainerHeader item={item} summary={summary} />
      </div>
    );

  return (
    <div className={`canvas-item card kind-${item.kind} ${color ? "tinted" : ""}`} style={style} data-item-id={item.id}>
      <CardContent item={item} />
    </div>
  );
});

function ContainerHeader({ item, summary }: Props) {
  const { t } = useTranslation();
  return (
    <div className="container-header">
      <span className="container-chevron" data-collapse={item.id} title={item.collapsed ? t("Développer") : t("Réduire")}>
        <ChevronRight size={11} strokeWidth={3} />
      </span>
      <span className="container-title">{item.text || t("Sans titre")}</span>
      {item.sharedID && (
        <span title={t("Conteneur synchronisé avec d'autres canvas")}>
          <RefreshCw size={11} strokeWidth={2.5} className="muted" />
        </span>
      )}
      {item.collapsed && summary && (
        <span className="container-summary">
          {summary.kinds.map((kind) => {
            const Icon = KIND_ICONS[kind];
            return <Icon key={kind} size={11} />;
          })}
          <span>{summary.count === 1 ? t("1 élément") : t("{{count}} éléments", { count: summary.count })}</span>
        </span>
      )}
    </div>
  );
}

function CardContent({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  switch (item.kind) {
    case "note":
      return item.text ? <NotePreview text={item.text} /> : <p className="card-placeholder">{t("Double-clique pour écrire")}</p>;
    case "voice":
      return (
        <div className="card-row">
          <span className="round-button">
            <Play size={14} fill="currentColor" />
          </span>
          <div className="card-lines">
            <strong>{item.originalName ?? t("Note vocale")}</strong>
            <span className="muted">{item.media?.duration != null ? formatDuration(item.media.duration) : ""}</span>
          </div>
        </div>
      );
    case "link": {
      const title = item.text || item.preview?.title || host(item.url) || t("Lien web");
      return (
        <div className="card-lines">
          <strong className="clamp-2">{title}</strong>
          <span className="muted card-host">
            <Globe size={11} /> {host(item.url)}
          </span>
        </div>
      );
    }
    default: {
      const Icon = KIND_ICONS[item.kind];
      return (
        <div className="card-file">
          <Icon size={28} strokeWidth={1.4} className="muted" />
          <span className="clamp-2">{item.originalName ?? ""}</span>
        </div>
      );
    }
  }
}

/** Aperçu d'une note : titres, listes, tâches et citations, ligne par ligne (le vrai rendu : étape 4) */
function NotePreview({ text }: { text: string }) {
  const lines = text.split("\n");
  return (
    <div className="note-preview">
      {lines.map((line, i) => {
        const heading = /^(#{1,6})\s+(.*)$/.exec(line);
        if (heading) return <p key={i} className={`note-h${Math.min(heading[1].length, 3)}`}>{inline(heading[2])}</p>;
        const task = /^\s*[-*•]\s+\[([ xX])\]\s?(.*)$/.exec(line);
        if (task)
          return (
            <p key={i} className={`note-task ${task[1] !== " " ? "done" : ""}`}>
              <span className="note-checkbox" />
              {inline(task[2])}
            </p>
          );
        const bullet = /^\s*[-*•]\s+(.*)$/.exec(line);
        if (bullet) return <p key={i} className="note-bullet">{inline(bullet[1])}</p>;
        const quote = /^>\s?(.*)$/.exec(line);
        if (quote) return <p key={i} className="note-quote">{inline(quote[1])}</p>;
        return <p key={i}>{line ? inline(line) : " "}</p>;
      })}
    </div>
  );
}

/** Retire les marques de mise en forme en ligne (`**`, `` ` ``) en attendant le vrai rendu */
const inline = (s: string) => s.replaceAll("**", "").replaceAll("`", "");

function host(url: string | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** « 1:05 », « 1:02:03 » (comme `helpers::format_duration`) */
export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const total = Math.round(seconds);
  const [h, m, s] = [Math.floor(total / 3600), Math.floor((total % 3600) / 60), total % 60];
  const two = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}
