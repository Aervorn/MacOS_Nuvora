import { memo, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, File, Film, Globe, Image, Link, ListChecks, Maximize2, Mic, Pencil, Play, RefreshCw, SquareDashed, StickyNote } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { CollapsedSummary } from "../../bindings/CollapsedSummary";
import type { ItemColor } from "../../bindings/ItemColor";
import type { ItemKind } from "../../bindings/ItemKind";
import type { MarkdownBlock } from "../../bindings/MarkdownBlock";
import { useCanvasStore } from "./canvasStore";
import { box, type Box } from "./geometry";
import { MarkdownView, taskProgress } from "./markdown/MarkdownView";
import { registerTextField } from "./markdown/textField";
import { formatDuration } from "./labels";
import { DocumentCard, ImageCard, VideoCard } from "./media/MediaCards";

// Cartes du canvas. Les notes sont complètes (rendu Markdown, cases à cocher, saisie dans la carte,
// hauteur à la mesure du texte) ; images, vidéos et documents : `media/MediaCards.tsx` (étape 6a). Les liens
// web et les notes vocales restent en version simple jusqu'aux étapes 6b et 7.
// Les cartes sont dessinées à leur taille dans le canvas ; c'est le calque entier qui suit le zoom.
// Ce qui est cliquable dans une carte porte `data-interactive` : un clic dessus ne la déplace pas.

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
  /** Rendu d'une note (blocs Markdown venus de Rust) */
  blocks?: MarkdownBlock[];
  /** Saisie en cours dans la carte (texte d'une note, titre d'un conteneur) */
  editing?: boolean;
}

/** Un élément posé sur le canvas, à sa position dans le canvas */
export const ItemCard = memo(function ItemCard({ item, summary, frame: moving, blocks, editing }: Props) {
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
        <ContainerHeader item={item} summary={summary} editing={!!editing} />
      </div>
    );

  if (item.kind === "note")
    return (
      <div
        className={`canvas-item card kind-note ${color ? "tinted" : ""} ${editing ? "editing" : ""}`}
        style={style}
        data-item-id={item.id}
      >
        {editing ? <NoteEditor /> : <NoteBody item={item} blocks={blocks} height={frame.height} />}
      </div>
    );

  return (
    <div className={`canvas-item card kind-${item.kind} ${color ? "tinted" : ""}`} style={style} data-item-id={item.id}>
      {item.kind === "image" ? (
        <ImageCard item={item} />
      ) : item.kind === "video" ? (
        <VideoCard item={item} />
      ) : item.kind === "document" ? (
        <DocumentCard item={item} width={frame.width} />
      ) : (
        <CardContent item={item} />
      )}
    </div>
  );
});

function ContainerHeader({ item, summary, editing }: { item: CanvasItem; summary?: CollapsedSummary; editing: boolean }) {
  const { t } = useTranslation();
  return (
    <div className="container-header">
      <span className="container-chevron" data-collapse={item.id} title={item.collapsed ? t("Développer") : t("Réduire")}>
        <ChevronRight size={11} strokeWidth={3} />
      </span>
      {editing ? <TitleEditor /> : <span className="container-title">{item.text || t("Sans titre")}</span>}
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

/** Note affichée : rendu Markdown à sa hauteur naturelle, mesurée pour agrandir la carte au besoin */
function NoteBody({ item, blocks, height }: { item: CanvasItem; blocks?: MarkdownBlock[]; height: number }) {
  const { t } = useTranslation();
  const content = useRef<HTMLDivElement>(null);
  const progress = taskProgress(blocks);

  // Hauteur dont la note a besoin : texte + marges (14 + 14) + ligne des tâches (24), comme en Swift
  useEffect(() => {
    const el = content.current;
    if (!el || !blocks) return;
    const measure = () => useCanvasStore.getState().noteMeasured(item.id, el.offsetHeight + 28 + (progress ? 24 : 0));
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [item.id, blocks, progress, height]);

  const s = useCanvasStore.getState;
  return (
    <>
      {blocks ? (
        <div ref={content} className="note-content">
          <MarkdownView blocks={blocks} onToggle={(line) => s().toggleTask(item.id, line)} />
        </div>
      ) : (
        <p className="card-placeholder">
          <Pencil size={12} /> {t("Double-clique pour écrire")}
        </p>
      )}
      {progress && (
        <span className="note-progress">
          <ListChecks size={11} /> {progress}
        </span>
      )}
      <div className="note-actions">
        <button data-interactive title={t("Modifier dans la carte")} onClick={() => s().beginEditing(item.id, "card")}>
          <Pencil size={11} />
        </button>
        <button data-interactive title={t("Ouvrir l'éditeur complet")} onClick={() => s().beginEditing(item.id, "full")}>
          <Maximize2 size={11} />
        </button>
      </div>
    </>
  );
}

/** Saisie du texte d'une note, dans la carte */
function NoteEditor() {
  const draft = useCanvasStore((s) => s.draft);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
    return registerTextField(el);
  }, []);
  return (
    <textarea
      ref={ref}
      className="note-editor"
      data-interactive
      data-scrollable
      value={draft}
      spellCheck
      onChange={(e) => useCanvasStore.getState().setDraft(e.target.value)}
      onKeyDown={(e) => {
        // Échap ou ⌘↩ : terminer (`endEditing`)
        if (e.key === "Escape" || (e.key === "Enter" && e.metaKey)) {
          e.preventDefault();
          e.stopPropagation();
          void useCanvasStore.getState().endEditing();
        }
      }}
    />
  );
}

/** Saisie du titre d'un conteneur, dans son en-tête */
function TitleEditor() {
  const { t } = useTranslation();
  const draft = useCanvasStore((s) => s.draft);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  const end = () => void useCanvasStore.getState().endEditing();
  return (
    <input
      ref={ref}
      className="container-title-editor"
      data-interactive
      value={draft}
      placeholder={t("Titre du conteneur")}
      onChange={(e) => useCanvasStore.getState().setDraft(e.target.value)}
      onBlur={end}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          end();
        }
      }}
    />
  );
}

function CardContent({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  switch (item.kind) {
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

function host(url: string | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}
