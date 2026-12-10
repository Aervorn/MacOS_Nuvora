import { memo, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, File, Film, Highlighter, Image, Link, ListChecks, Maximize2, Mic, Pencil, RefreshCw, Smile, SquareDashed, StickyNote, Type } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { CollapsedSummary } from "../../bindings/CollapsedSummary";
import type { ItemColor } from "../../bindings/ItemColor";
import type { ItemKind } from "../../bindings/ItemKind";
import type { MarkdownBlock } from "../../bindings/MarkdownBlock";
import { TEXT_SIZE_POINTS, useCanvasStore } from "./canvasStore";
import { indexScene } from "./sceneIndex";
import { box, type Box } from "./geometry";
import { MarkdownView, taskProgress } from "./markdown/MarkdownView";
import { registerTextField } from "./markdown/textField";
import { DocumentCard, ImageCard, VideoCard } from "./media/MediaCards";
import { LinkCard } from "./links/LinkCard";
import { VoiceCard } from "./voice/VoiceCard";
import { TagPills } from "./tags/TagPills";
import { sameTag, useTagStore } from "./tags/tags";

// Cartes du canvas. Les notes sont complètes (rendu Markdown, cases à cocher, saisie dans la carte,
// hauteur à la mesure du texte) ; images, vidéos et documents : `media/MediaCards.tsx` (étape 6a) ; liens web :
// `links/LinkCard.tsx` (étape 6b) ; notes vocales : `voice/VoiceCard.tsx` (étape 7). Textes libres et émojis
// (décembre 2026) : posés sur le canvas sans carte ; la couleur d'un texte libre teinte ses caractères.
// Les cartes sont dessinées à leur taille dans le canvas ; c'est le calque entier qui suit le zoom.
// Surligneur : un voile de couleur que les clics traversent ; on l'attrape par son bord (`.highlight-edge`).
// Ce qui est cliquable dans une carte porte `data-interactive` : un clic dessus ne la déplace pas.

export const KIND_ICONS: Record<ItemKind, LucideIcon> = {
  note: StickyNote,
  voice: Mic,
  image: Image,
  video: Film,
  document: File,
  link: Link,
  container: SquareDashed,
  text: Type,
  emoji: Smile,
  highlight: Highlighter,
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
  // Filtre par étiquette : les cartes qui ne l'ont pas sont estompées (jamais les conteneurs)
  const dimmed = useTagStore((s) => s.filter !== null && item.kind !== "container" && !item.tags?.some((t) => sameTag(t, s.filter!)));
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

  if (item.kind === "highlight")
    return (
      <div className="canvas-item highlight" style={{ ...style, "--tint": color ?? "var(--item-yellow)" } as React.CSSProperties} data-item-id={item.id}>
        <div className="highlight-fill" />
        {["top", "bottom", "left", "right"].map((side) => (
          <div key={side} className={`highlight-edge ${side}`} />
        ))}
      </div>
    );

  if (item.kind === "text")
    return (
      <div
        className={`canvas-item bare kind-text ${color ? "tinted" : ""} ${editing ? "editing" : ""} ${dimmed ? "dimmed" : ""}`}
        style={{ ...style, "--md-size": `${TEXT_SIZE_POINTS[item.textSize ?? "medium"]}px` } as React.CSSProperties}
        data-item-id={item.id}
      >
        {editing ? <TextEditor id={item.id} /> : <TextBody item={item} blocks={blocks} />}
      </div>
    );

  if (item.kind === "emoji")
    return (
      <div
        className={`canvas-item bare kind-emoji ${dimmed ? "dimmed" : ""}`}
        style={{ ...style, fontSize: frame.height * 0.82 }}
        data-item-id={item.id}
      >
        {item.text}
      </div>
    );

  if (item.kind === "note")
    return (
      <div
        className={`canvas-item card kind-note ${color ? "tinted" : ""} ${editing ? "editing" : ""} ${dimmed ? "dimmed" : ""}`}
        style={style}
        data-item-id={item.id}
      >
        {editing ? <NoteEditor /> : <NoteBody item={item} blocks={blocks} height={frame.height} />}
      </div>
    );

  return (
    <div className={`canvas-item card kind-${item.kind} ${color ? "tinted" : ""} ${dimmed ? "dimmed" : ""}`} style={style} data-item-id={item.id}>
      {item.kind === "image" ? (
        <>
          <ImageCard item={item} />
          <TagPills tags={item.tags} overlay />
        </>
      ) : item.kind === "video" ? (
        <>
          <VideoCard item={item} />
          <TagPills tags={item.tags} overlay />
        </>
      ) : item.kind === "document" ? (
        <>
          <DocumentCard item={item} width={frame.width} />
          <TagPills tags={item.tags} overlay />
        </>
      ) : item.kind === "link" ? (
        <LinkCard item={item} height={frame.height} />
      ) : item.kind === "voice" ? (
        <VoiceCard item={item} />
      ) : (
        <CardContent item={item} />
      )}
    </div>
  );
});

function ContainerHeader({ item, summary, editing }: { item: CanvasItem; summary?: CollapsedSummary; editing: boolean }) {
  const { t } = useTranslation();
  // Éléments rangés directement dedans (badge à droite, quand le conteneur est développé)
  const count = useCanvasStore((s) => (s.scene ? (indexScene(s.scene).children.get(item.id)?.length ?? 0) : 0));
  return (
    <div className="container-header">
      <span className="container-chevron" data-collapse={item.id} title={item.collapsed ? t("Développer") : t("Réduire")}>
        <ChevronRight size={11} strokeWidth={3} />
      </span>
      <span className="container-dot" />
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
      {!item.collapsed && count > 0 && <span className="container-count">{count}</span>}
    </div>
  );
}

/** Note affichée : rendu Markdown à sa hauteur naturelle, mesurée pour agrandir la carte au besoin */
function NoteBody({ item, blocks, height }: { item: CanvasItem; blocks?: MarkdownBlock[]; height: number }) {
  const { t } = useTranslation();
  const content = useRef<HTMLDivElement>(null);
  const progress = taskProgress(blocks);

  // Hauteur dont la note a besoin : texte + marges + ligne des tâches (24), comme en Swift
  useEffect(() => {
    const el = content.current;
    if (!el || !blocks) return;
    // Marges de la carte : 12 + 12 (DA de décembre 2026 ; 14 + 14 en Swift)
    const measure = () => useCanvasStore.getState().noteMeasured(item.id, el.offsetHeight + 24 + (progress ? 24 : 0));
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [item.id, blocks, progress, height]);

  const s = useCanvasStore.getState;
  return (
    <>
      {blocks ? (
        <div ref={content} className="note-content">
          <MarkdownView blocks={blocks} baseSize={12} onToggle={(line) => s().toggleTask(item.id, line)} />
          <TagPills tags={item.tags} />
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

/** Texte libre affiché : rendu Markdown sans carte, sa hauteur suit le texte (dans les deux sens) */
function TextBody({ item, blocks }: { item: CanvasItem; blocks?: MarkdownBlock[] }) {
  const { t } = useTranslation();
  const content = useRef<HTMLDivElement>(null);
  const size = TEXT_SIZE_POINTS[item.textSize ?? "medium"];

  useEffect(() => {
    const el = content.current;
    if (!el) return;
    const measure = () => useCanvasStore.getState().noteMeasured(item.id, el.offsetHeight);
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [item.id, blocks, size]);

  return (
    <div ref={content} className="text-content">
      {blocks ? (
        <MarkdownView blocks={blocks} baseSize={size} onToggle={(line) => useCanvasStore.getState().toggleTask(item.id, line)} />
      ) : (
        <p className="card-placeholder">{t("Texte")}</p>
      )}
      <TagPills tags={item.tags} />
    </div>
  );
}

/** Saisie d'un texte libre : le champ grandit avec le texte, et le texte libre avec lui */
function TextEditor({ id }: { id: CanvasItem["id"] }) {
  const { t } = useTranslation();
  const draft = useCanvasStore((s) => s.draft);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
    return registerTextField(el);
  }, []);
  // Hauteur du texte saisi
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0px";
    const height = el.scrollHeight;
    el.style.height = `${height}px`;
    useCanvasStore.getState().noteMeasured(id, height);
  }, [draft, id]);
  return (
    <textarea
      ref={ref}
      className="text-editor"
      data-interactive
      rows={1}
      value={draft}
      placeholder={t("Texte")}
      spellCheck
      onChange={(e) => useCanvasStore.getState().setDraft(e.target.value)}
      onKeyDown={(e) => {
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

/** Carte de secours (un type que la page ne dessine pas encore) : icône du type et nom */
function CardContent({ item }: { item: CanvasItem }) {
  const Icon = KIND_ICONS[item.kind];
  return (
    <div className="card-file">
      <Icon size={28} strokeWidth={1.4} className="muted" />
      <span className="clamp-2">{item.originalName ?? ""}</span>
    </div>
  );
}
