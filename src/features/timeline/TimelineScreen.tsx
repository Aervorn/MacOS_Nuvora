import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Eye, ExternalLink, LayoutGrid, MapPin, Rows3 } from "lucide-react";
import { showsInPage, useThumbnail } from "../canvas/media/MediaCards";
import { extensionOf } from "../canvas/media/mediaActions";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { MarkdownBlock } from "../../bindings/MarkdownBlock";
import type { TimelineCard } from "../../bindings/TimelineCard";
import { useAppStore } from "../../app/store";
import { ipc } from "../../lib/ipc";
import { KIND_ICONS, tint } from "../canvas/ItemCard";
import { kindLabel } from "../canvas/labels";
import { MarkdownView } from "../canvas/markdown/MarkdownView";
import { TagPills } from "../canvas/tags/TagPills";
import { CanvasIcon } from "../library/canvasIcons";
import { dayKey, filterCards, groupByDay, tagCounts, type Period, type TimelineFilter } from "./timeline";
import { errorText } from "../../app/errors";

// Vue chronologique (⌘Y) : toutes les cartes de la bibliothèque, par jour de création. Deux présentations :
// miniatures (grille), ou liste (colonne des cartes à gauche, aperçu complet de la carte choisie à droite ;
// ↑ ↓ pour passer d'une carte à l'autre, ↩ pour l'ouvrir dans son canvas). Filtres : canvas, période, étiquette.

const PERIODS: Period[] = ["all", "week", "month", "year"];
type Mode = "grid" | "list";
const MODE_KEY = "nuvora.timelineMode";

function periodLabel(t: TFunction, period: Period): string {
  const labels: Record<Period, string> = { all: t("Tout"), week: t("7 jours"), month: t("30 jours"), year: t("12 mois") };
  return labels[period];
}

function dayLabel(t: TFunction, language: string, day: string): string {
  const today = new Date();
  // Par le calendrier : un jour de changement d'heure n'a pas 24 heures
  const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
  if (day === dayKey(today)) return t("Aujourd'hui");
  if (day === dayKey(yesterday)) return t("Hier");
  const [y, m, d] = day.split("-").map(Number);
  return new Intl.DateTimeFormat(language, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: y === today.getFullYear() ? undefined : "numeric",
  }).format(new Date(y, m - 1, d));
}

const timeOf = (card: { createdAt: string }, language: string) =>
  new Date(card.createdAt).toLocaleTimeString(language, { hour: "2-digit", minute: "2-digit" });

const cardKey = (card: TimelineCard) => `${card.canvasID}-${card.id}`;

function readMode(): Mode {
  try {
    return localStorage.getItem(MODE_KEY) === "list" ? "list" : "grid";
  } catch {
    return "grid";
  }
}

export function TimelineScreen() {
  const { t, i18n } = useTranslation();
  const index = useAppStore((s) => s.index);
  const dataDir = useAppStore((s) => s.info?.dataDir);
  const [cards, setCards] = useState<TimelineCard[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<TimelineFilter>({ canvas: null, period: "all", tag: null });
  const [mode, setModeState] = useState<Mode>(readMode);
  const [selected, setSelected] = useState<string | null>(null);

  const setMode = (next: Mode) => {
    setModeState(next);
    try {
      localStorage.setItem(MODE_KEY, next);
    } catch {
      // Préférence gardée pour cette fois seulement
    }
  };

  useEffect(() => {
    void ipc
      .libraryTimeline()
      .then(setCards)
      .catch((e) => setError(errorText(e)));
    // Relue quand la bibliothèque change (capture rapide, MCP)
  }, [index]);

  const canvases = useMemo(() => new Map(index?.canvases.map((c) => [c.id, c]) ?? []), [index]);
  const shown = useMemo(() => (cards ? filterCards(cards, filter) : []), [cards, filter]);
  const groups = useMemo(() => groupByDay(shown), [shown]);
  const tags = useMemo(() => tagCounts(cards ? filterCards(cards, { ...filter, tag: null }) : []), [cards, filter]);
  const current = shown.find((c) => cardKey(c) === selected) ?? (mode === "list" ? shown[0] : undefined);

  // Clavier : Échap ferme ; en liste, ↑ ↓ changent de carte, ↩ l'ouvre
  const state = useRef({ shown, current, mode });
  state.current = { shown, current, mode };
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const { shown, current, mode } = state.current;
      if (e.key === "Escape") useAppStore.getState().setTimelineOpen(false);
      else if (mode === "list" && (e.key === "ArrowDown" || e.key === "ArrowUp") && shown.length) {
        e.preventDefault();
        const at = current ? shown.indexOf(current) : -1;
        const next = shown[Math.max(0, Math.min(shown.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))];
        setSelected(cardKey(next));
        document.querySelector(`[data-card="${cardKey(next)}"]`)?.scrollIntoView({ block: "nearest" });
      } else if (mode === "list" && e.key === "Enter" && current) {
        void useAppStore.getState().revealCard(current.canvasID, current.id);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const image = (canvasID: string, asset: string | null | undefined) =>
    asset && dataDir ? convertFileSrc(`${dataDir}/Canvases/${canvasID}/assets/${asset}`) : null;
  const open = (card: TimelineCard) => void useAppStore.getState().revealCard(card.canvasID, card.id);

  return (
    <div className="settings-screen timeline-screen">
      <header className="titlebar-space settings-header" data-tauri-drag-region>
        <h2 data-tauri-drag-region>{t("Chronologie")}</h2>
        <span className="canvas-meta" data-tauri-drag-region>
          {shown.length === 1 ? t("1 carte") : t("{{count}} cartes", { count: shown.length })}
        </span>
        <span className="header-spacer" data-tauri-drag-region />
        <div className="segmented icons" role="group">
          <button className={mode === "grid" ? "selected" : ""} title={t("Miniatures")} onClick={() => setMode("grid")}>
            <LayoutGrid size={13} />
          </button>
          <button className={mode === "list" ? "selected" : ""} title={t("Liste et aperçu")} onClick={() => setMode("list")}>
            <Rows3 size={13} />
          </button>
        </div>
        <button className="button" onClick={() => useAppStore.getState().setTimelineOpen(false)}>
          {t("Terminé")}
        </button>
      </header>

      <div className="timeline-filters">
        <select value={filter.canvas ?? ""} onChange={(e) => setFilter({ ...filter, canvas: e.target.value || null })}>
          <option value="">{t("Tous les canvas")}</option>
          {[...canvases.values()]
            .sort((a, b) => a.name.localeCompare(b.name))
            .map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
        </select>
        <div className="segmented text" role="group">
          {PERIODS.map((p) => (
            <button key={p} className={filter.period === p ? "selected" : ""} onClick={() => setFilter({ ...filter, period: p })}>
              {periodLabel(t, p)}
            </button>
          ))}
        </div>
        <div className="timeline-tags">
          {tags.slice(0, 12).map((tag) => (
            <button
              key={tag.name}
              className={`tag-chip ${filter.tag?.toLocaleLowerCase() === tag.name.toLocaleLowerCase() ? "selected" : ""}`}
              onClick={() => setFilter({ ...filter, tag: filter.tag === tag.name ? null : tag.name })}
            >
              #{tag.name} <span className="muted">{tag.count}</span>
            </button>
          ))}
        </div>
      </div>

      {error && <p className="error-text timeline-empty">{error}</p>}
      {!cards && !error && <p className="muted timeline-empty">{t("Chargement…")}</p>}
      {cards && groups.length === 0 && <p className="muted timeline-empty">{t("Aucune carte pour ces filtres")}</p>}

      {groups.length > 0 && mode === "grid" && (
        <div className="settings-body timeline-body">
          {groups.map((group) => (
            <section key={group.day} className="timeline-day">
              <h3>
                {dayLabel(t, i18n.language, group.day)} <span className="muted">{group.cards.length}</span>
              </h3>
              <div className="timeline-cards">
                {group.cards.map((card) => {
                  const Icon = KIND_ICONS[card.kind];
                  const canvas = canvases.get(card.canvasID);
                  const src = image(card.canvasID, card.image);
                  return (
                    <button
                      key={cardKey(card)}
                      className={`timeline-card kind-${card.kind}`}
                      style={{ "--tint": tint(card.color) ?? undefined } as React.CSSProperties}
                      title={t("Ouvrir dans « {{name}} »", { name: canvas?.name ?? "" })}
                      onClick={() => open(card)}
                    >
                      <span className="timeline-time">{timeOf(card, i18n.language)}</span>
                      {src && <img src={src} alt="" loading="lazy" />}
                      {card.kind === "emoji" ? (
                        <span className="timeline-emoji">{card.title}</span>
                      ) : (
                        <span className="timeline-card-title">
                          <Icon size={12} className="muted" /> {card.title ?? kindLabel(t, card.kind)}
                        </span>
                      )}
                      {card.excerpt && <span className="timeline-card-excerpt">{card.excerpt}</span>}
                      <span className="timeline-card-footer">
                        <CanvasIcon icon={canvas?.icon} color={canvas?.color} size={11} />
                        <span>{canvas?.name}</span>
                      </span>
                    </button>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}

      {groups.length > 0 && mode === "list" && (
        <div className="timeline-split">
          <div className="timeline-list" data-scrollable>
            {groups.map((group) => (
              <section key={group.day}>
                <h3 className="timeline-list-day">
                  {dayLabel(t, i18n.language, group.day)} <span className="muted">{group.cards.length}</span>
                </h3>
                {group.cards.map((card) => {
                  const Icon = KIND_ICONS[card.kind];
                  const canvas = canvases.get(card.canvasID);
                  const active = current && cardKey(current) === cardKey(card);
                  return (
                    <button
                      key={cardKey(card)}
                      data-card={cardKey(card)}
                      className={`timeline-row ${active ? "selected" : ""}`}
                      style={{ "--tint": tint(card.color) ?? undefined } as React.CSSProperties}
                      onClick={() => setSelected(cardKey(card))}
                      onDoubleClick={() => open(card)}
                    >
                      <span className="timeline-row-time">{timeOf(card, i18n.language)}</span>
                      <span className="timeline-row-text">
                        <span className="timeline-row-title">
                          {card.kind === "emoji" ? card.title : (card.title ?? kindLabel(t, card.kind))}
                        </span>
                        <span className="timeline-row-detail">
                          <Icon size={11} /> {canvas?.name}
                        </span>
                      </span>
                    </button>
                  );
                })}
              </section>
            ))}
          </div>
          <div className="timeline-preview" data-scrollable>
            {current && <CardPreview key={cardKey(current)} card={current} image={image} open={() => open(current)} />}
          </div>
        </div>
      )}
    </div>
  );
}

/** Aperçu complet d'une carte (lue dans son canvas) */
function CardPreview({
  card,
  image,
  open,
}: {
  card: TimelineCard;
  image: (canvasID: string, asset: string | null | undefined) => string | null;
  open: () => void;
}) {
  const { t, i18n } = useTranslation();
  const canvas = useAppStore((s) => s.index?.canvases.find((c) => c.id === card.canvasID));
  const [detail, setDetail] = useState<{ item: CanvasItem; blocks: MarkdownBlock[] } | null | undefined>(undefined);

  useEffect(() => {
    let live = true;
    void ipc
      .libraryCard(card.canvasID, card.id)
      .then((d) => live && setDetail(d))
      .catch(() => live && setDetail(null));
    return () => {
      live = false;
    };
  }, [card.canvasID, card.id]);

  const item = detail?.item;
  const Icon = KIND_ICONS[card.kind];
  const date = new Date(card.createdAt);
  const dataDir = useAppStore((s) => s.info?.dataDir);
  // Fichier de la carte (image, vidéo, son, document) et son adresse pour la page
  const path = item?.asset && dataDir ? `${dataDir}/Canvases/${card.canvasID}/assets/${item.asset}` : null;
  const fileUrl = item?.asset ? image(card.canvasID, item.asset) : null;
  const pdf = item?.kind === "document" && extensionOf(item.asset) === "pdf";
  // Image que la page ne sait pas lire (HEIC…), document autre que PDF : miniature de Quick Look
  const needsThumbnail = !!item && ((item.kind === "image" && !showsInPage(item.asset)) || (item.kind === "document" && !pdf));
  const thumbnail = useThumbnail(needsThumbnail ? path : null, 1600);
  const picture = !item
    ? null
    : item.kind === "image"
      ? showsInPage(item.asset)
        ? fileUrl
        : thumbnail
      : item.kind === "document"
        ? null
        : image(card.canvasID, item.preview?.imageAsset);

  return (
    <article className="timeline-preview-card" style={{ "--tint": tint(card.color) ?? undefined } as React.CSSProperties}>
      <header>
        <div className="timeline-preview-when">
          <span className="timeline-preview-time">{timeOf(card, i18n.language)}</span>
          <span className="muted">{date.toLocaleDateString(i18n.language, { weekday: "long", day: "numeric", month: "long", year: "numeric" })}</span>
        </div>
        <div className="timeline-preview-kind muted">
          <Icon size={13} /> {kindLabel(t, card.kind)}
          <span>·</span>
          <CanvasIcon icon={canvas?.icon} color={canvas?.color} size={12} /> {canvas?.name}
        </div>
        {card.kind !== "emoji" && <h2>{card.title ?? kindLabel(t, card.kind)}</h2>}
        <TagPills tags={card.tags} />
      </header>

      {detail === undefined && <p className="muted">{t("Chargement…")}</p>}
      {detail === null && <p className="muted">{t("Cette carte n'existe plus.")}</p>}
      {item && (
        <div className="timeline-preview-body">
          {picture && <img src={picture} alt="" />}
          {item.kind === "video" && fileUrl && <video className="timeline-preview-video" src={fileUrl} controls playsInline />}
          {item.kind === "voice" && fileUrl && <audio className="timeline-preview-audio" src={fileUrl} controls />}
          {pdf && fileUrl && <iframe className="timeline-preview-pdf" src={fileUrl} title={item.originalName ?? "PDF"} />}
          {item.kind === "document" && !pdf && thumbnail && <img src={thumbnail} alt="" />}
          {item.kind === "document" && path && (
            <div className="timeline-preview-actions">
              <button className="button" onClick={() => void ipc.quickLook(path)}>
                <Eye size={13} /> {t("Coup d'œil")}
              </button>
              <button className="button" onClick={() => void ipc.openPath(path)}>
                <ExternalLink size={13} /> {t("Ouvrir avec l'app par défaut")}
              </button>
            </div>
          )}
          {item.kind === "emoji" && <div className="timeline-preview-emoji">{item.text}</div>}
          {(item.kind === "note" || item.kind === "text") && detail && detail.blocks.length > 0 && (
            <MarkdownView blocks={detail.blocks} baseSize={14} />
          )}
          {item.kind === "link" && item.url && (
            <button className="link-button" onClick={() => void openUrl(item.url!).catch(() => undefined)}>
              <ExternalLink size={13} /> {item.url}
            </button>
          )}
          {item.transcript && <p className="timeline-preview-transcript">{item.transcript}</p>}
          {item.originalName && item.kind !== "image" && <p className="muted">{item.originalName}</p>}
        </div>
      )}

      <footer>
        <button className="button primary" onClick={open}>
          <MapPin size={13} /> {t("Ouvrir dans le canvas")}
        </button>
      </footer>
    </article>
  );
}
