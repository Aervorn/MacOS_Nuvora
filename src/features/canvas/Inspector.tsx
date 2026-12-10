import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { Check, Copy, CopyPlus, Crosshair, Download, ExternalLink, Eye, FolderOpen, Globe, Pause, Pencil, Play, RefreshCw, Smile, SquareDashed, Trash2, AudioLines } from "lucide-react";
import { showReplaceEmoji } from "./emoji/emojiActions";
import type { CanvasItem } from "../../bindings/CanvasItem";
import type { Inspection } from "../../bindings/Inspection";
import type { ItemInspection } from "../../bindings/ItemInspection";
import type { ItemRef } from "../../bindings/ItemRef";
import type { LinkInspection } from "../../bindings/LinkInspection";
import type { Relation } from "../../bindings/Relation";
import { ipc } from "../../lib/ipc";
import { useAppStore } from "../../app/store";
import { useCanvasStore } from "./canvasStore";
import { box } from "./geometry";
import { tint } from "./ItemCard";
import { LinkSample } from "./LinkOptions";
import { HIGHLIGHT_COLORS, ITEM_COLORS, LINK_DIRECTIONS, LINK_STYLES, TEXT_SIZES, colorLabel, directionLabel, fileSize, formatDuration, kindLabel, styleLabel, textSizeLabel } from "./labels";
import { parseInline, plainText } from "./markdown/inline";
import { exportFile, openWithDefaultApp, preview, revealFile, revealLabel } from "./media/mediaActions";
import { openLink, refreshPreview, showEditAddress } from "./links/linkActions";
import { togglePlayback, usePlayback } from "./voice/playback";
import { transcribe, useVoiceStore } from "./voice/voiceActions";
import { TagEditor } from "./tags/TagEditor";

// Panneau de détails, à droite du canvas (`InspectorView.swift`) : l'élément ou le lien sélectionné, ses
// actions, ses tâches, les canvas où il apparaît, ses fils, parents et frères, et la zone de danger.
// Ce qui dépend du document entier (liens vers des éléments masqués, contenu d'un conteneur…) vient de Rust
// (`canvas_inspect`), relu à chaque changement de la sélection ou de la scène.

export function Inspector() {
  const { t } = useTranslation();
  const id = useCanvasStore((s) => s.id);
  const scene = useCanvasStore((s) => s.scene);
  const selection = useCanvasStore((s) => s.selection);
  const selectedLink = useCanvasStore((s) => s.selectedLink);
  const [inspection, setInspection] = useState<Inspection | null>(null);

  const single = selection.size === 1 ? [...selection][0] : null;
  useEffect(() => {
    if (!id || (!single && !selectedLink)) {
      setInspection(null);
      return;
    }
    let cancelled = false;
    const target = selectedLink ? ({ type: "link", id: selectedLink } as const) : ({ type: "item", id: single! } as const);
    void ipc
      .canvasInspect(id, target)
      .then((result) => !cancelled && setInspection(result))
      .catch(() => !cancelled && setInspection(null));
    return () => {
      cancelled = true;
    };
  }, [id, scene, single, selectedLink]);

  const s = useCanvasStore.getState;
  let content: React.ReactNode;
  if (selectedLink && inspection?.type === "link") content = <LinkDetails t={t} details={inspection} />;
  else if (single && inspection?.type === "item") content = <ItemDetails t={t} details={inspection} />;
  else if (selection.size > 1)
    content = (
      <>
        <h3 className="inspector-title">{t("{{count}} éléments sélectionnés", { count: selection.size })}</h3>
        <div className="inspector-buttons">
          <button className="outline" onClick={() => s().group()}>
            <SquareDashed size={13} /> {t("Grouper")}
          </button>
          <button className="quiet" onClick={() => s().duplicate()}>
            <CopyPlus size={13} /> {t("Dupliquer")}
          </button>
        </div>
        <Section title={t("Zone de danger")}>
          <button className="quiet danger" onClick={() => s().deleteSelection()}>
            <Trash2 size={13} /> {t("Supprimer la sélection")}
          </button>
        </Section>
      </>
    );
  else
    content = (
      <>
        <h3 className="inspector-title">{t("Rien n'est sélectionné")}</h3>
        <p className="muted inspector-text">{t("Clique sur un élément ou un lien pour voir ses détails, ses tâches et ses liens.")}</p>
      </>
    );

  return (
    <aside className="inspector">
      <SectionTitle title={t("Détails")} />
      {content}
    </aside>
  );
}

function SectionTitle({ title, trailing }: { title: string; trailing?: string | number }) {
  return (
    <div className="inspector-section-title">
      <span>{title}</span>
      {trailing !== undefined && <span>{trailing}</span>}
    </div>
  );
}

function Section({ title, trailing, children }: { title: string; trailing?: string | number; children: React.ReactNode }) {
  return (
    <section className="inspector-section">
      <SectionTitle title={title} trailing={trailing} />
      {children}
    </section>
  );
}

/** Titre d'un élément cité (`None` de Rust : nom du type, ou « Sans titre » pour un conteneur) */
const refTitle = (t: TFunction, ref: { kind: ItemRef["kind"]; title: string | null }) =>
  ref.title ?? (ref.kind === "container" ? t("Sans titre") : kindLabel(t, ref.kind));

function ColorDots({ current, choose, colors = ITEM_COLORS }: { current: CanvasItem["color"] | null; choose: (c: CanvasItem["color"]) => void; colors?: CanvasItem["color"][] }) {
  const { t } = useTranslation();
  return (
    <div className="inspector-colors">
      {colors.map((color) => (
        <button
          key={color}
          className={`color-dot small ${color === current ? "selected" : ""}`}
          style={{ background: tint(color) ?? "var(--text-secondary)" }}
          title={colorLabel(t, color)}
          onClick={() => choose(color)}
        />
      ))}
    </div>
  );
}

function ItemDetails({ t, details }: { t: TFunction; details: { type: "item" } & ItemInspection }) {
  const { i18n } = useTranslation();
  const { item } = details;
  const s = useCanvasStore.getState;
  const currentCanvas = useCanvasStore((st) => st.id);
  const created = new Date(item.createdAt).toLocaleString(i18n.language, {
    dateStyle: "long",
    timeStyle: "short",
  });
  const done = details.tasks.filter((task) => task.done).length;
  const playing = usePlayback((p) => p.currentId === item.id && p.playing);
  const transcribing = useVoiceStore((v) => v.transcribing.has(item.id));
  const transcriptionError = useVoiceStore((v) => v.errors.get(item.id));

  // Action principale : modifier une note, renommer un conteneur, aperçu d'un fichier, ouvrir un lien, lire une
  // note vocale
  const primary =
    item.kind === "voice"
      ? {
          label: playing ? t("Pause") : t("Lire"),
          icon: playing ? <Pause size={13} /> : <Play size={13} />,
          run: () => togglePlayback(item.id),
        }
      : item.kind === "image" || item.kind === "video" || item.kind === "document"
      ? { label: t("Aperçu rapide"), icon: <Eye size={13} />, run: () => preview(item.id) }
      : item.kind === "note"
      ? {
          label: t("Modifier"),
          icon: <Pencil size={13} />,
          run: () => s().beginEditing(item.id, "full"),
        }
      : item.kind === "text"
      ? {
          label: t("Modifier"),
          icon: <Pencil size={13} />,
          run: () => s().beginEditing(item.id, "card"),
        }
      : item.kind === "emoji"
      ? {
          label: t("Changer l'émoji…"),
          icon: <Smile size={13} />,
          run: () => showReplaceEmoji(item.id),
        }
      : item.kind === "container"
        ? {
            label: t("Renommer"),
            icon: <Pencil size={13} />,
            run: () => s().beginEditing(item.id, "title"),
          }
        : item.kind === "link" && item.url
          ? {
              label: t("Ouvrir"),
              icon: <Globe size={13} />,
              run: () => openLink(item.id),
            }
          : null;

  return (
    <>
      <div className="inspector-heading">
        <div className="inspector-kind">
          <span className="inspector-dot" style={{ background: tint(item.color) ?? "var(--text-secondary)" }} />
          {kindLabel(t, item.kind)}
        </div>
        <h3 className="inspector-title small">{refTitle(t, { kind: item.kind, title: details.title })}</h3>
        <span className="muted inspector-small">{t("Créé le {{date}}", { date: created })}</span>
      </div>

      <div className="inspector-buttons">
        {primary && (
          <button className="outline" onClick={primary.run}>
            {primary.icon} {primary.label}
          </button>
        )}
        <button className="quiet" onClick={() => s().duplicate([item.id])}>
          <CopyPlus size={13} /> {t("Dupliquer")}
        </button>
        {(item.kind === "note" || item.kind === "text") && (
          <button className="quiet" title={t("Copier le Markdown")} onClick={() => void navigator.clipboard.writeText(item.text)}>
            <Copy size={13} /> {t("Copier MD")}
          </button>
        )}
      </div>

      {item.kind === "text" && (
        <Section title={t("Taille du texte")}>
          <div className="segmented wide">
            {TEXT_SIZES.map((size) => (
              <button
                key={size}
                className={size === (item.textSize ?? "medium") ? "selected" : ""}
                onClick={() => s().setTextSize([item.id], size)}
              >
                {textSizeLabel(t, size)}
              </button>
            ))}
          </div>
        </Section>
      )}

      {item.kind !== "emoji" && (
        <Section title={t("Couleur")}>
          <ColorDots current={item.color} choose={(color) => s().setColor([item.id], color)} colors={item.kind === "highlight" ? HIGHLIGHT_COLORS : ITEM_COLORS} />
        </Section>
      )}

      {item.kind !== "container" && item.kind !== "highlight" && (
        <Section title={t("Étiquettes")}>
          <TagEditor item={item} />
        </Section>
      )}

      {details.tasks.length > 0 && (
        <Section title={t("Tâches")} trailing={`${done}/${details.tasks.length}`}>
          {details.tasks.map((task) => (
            <button
              key={task.line}
              className={`inspector-task ${task.done ? "done" : ""}`}
              onClick={() => s().toggleTask(item.id, task.line)}
            >
              <span className="md-checkbox" />
              <span>{plainText(parseInline(task.text))}</span>
            </button>
          ))}
        </Section>
      )}

      {item.kind === "container" && (
        <Section title={t("Contenu")} trailing={details.contentCount}>
          <div className="inspector-buttons">
            <button className="quiet" onClick={() => void s().edit({ type: "toggleCollapse", id: item.id })}>
              {item.collapsed ? t("Développer") : t("Réduire")}
            </button>
            {item.sharedID && (
              <button className="quiet" onClick={() => s().detachShared(item.id)}>
                {t("Ne plus synchroniser")}
              </button>
            )}
          </div>
        </Section>
      )}

      {item.kind === "link" && (
        <Section title={t("Adresse")}>
          <p className="inspector-text selectable">{item.url}</p>
          <div className="inspector-buttons">
            <button className="quiet" onClick={() => showEditAddress(item.id)}>
              <Pencil size={13} /> {t("Modifier l'adresse…")}
            </button>
            <button className="quiet" onClick={() => refreshPreview(item.id)}>
              <RefreshCw size={13} /> {t("Actualiser l'aperçu")}
            </button>
          </div>
        </Section>
      )}

      {["image", "video", "document", "voice"].includes(item.kind) && item.asset && (
        <Section title={t("Fichier")}>
          {fileFacts(t, item) && <p className="muted inspector-text">{fileFacts(t, item)}</p>}
          <div className="inspector-buttons">
            <button className="quiet" onClick={() => revealFile(item.id)}>
              <FolderOpen size={13} /> {revealLabel(t)}
            </button>
            {item.kind !== "voice" && (
              <button className="quiet" onClick={() => openWithDefaultApp(item.id)}>
                <ExternalLink size={13} /> {t("Ouvrir")}
              </button>
            )}
            <button className="quiet" onClick={() => s().setRenamingFile(item.id)}>
              <Pencil size={13} /> {t("Renommer")}
            </button>
            <button className="quiet" onClick={() => void exportFile(item.id)}>
              <Download size={13} /> {t("Enregistrer une copie…")}
            </button>
          </div>
        </Section>
      )}

      {item.kind === "voice" && (
        <Section title={t("Transcription")}>
          {item.transcript ? (
            <p className="inspector-text selectable">{item.transcript}</p>
          ) : transcriptionError ? (
            <p className="muted inspector-text">{transcriptionError}</p>
          ) : null}
          <div className="inspector-buttons">
            <button className="quiet" disabled={transcribing} onClick={() => transcribe(item.id)}>
              <AudioLines size={13} />{" "}
              {transcribing ? t("Transcription…") : item.transcript ? t("Transcrire à nouveau") : t("Transcrire")}
            </button>
          </div>
        </Section>
      )}

      <Section title={t("Sur les canvas")} trailing={details.canvases.length}>
        {details.canvases.map((canvas) => (
          <Row
            key={canvas.id}
            title={canvas.name}
            icon={canvas.id === currentCanvas ? <Check size={12} /> : <ExternalLink size={12} />}
            onClick={() => canvas.id !== currentCanvas && void useAppStore.getState().select(canvas.id)}
          />
        ))}
      </Section>

      {item.kind !== "highlight" && (
        <>
          <Relations t={t} title={t("Fils")} relations={details.children} empty={t("Aucune flèche ne part de cet élément.")} />
          <Relations t={t} title={t("Parents")} relations={details.parents} empty={t("Aucune flèche n'arrive sur cet élément.")} />
          <Relations t={t} title={t("Frères")} relations={details.siblings} empty={t("Aucun lien sans flèche.")} />
        </>
      )}

      <Section title={t("Zone de danger")}>
        <div className="inspector-buttons column">
          <button className="outline" onClick={() => void navigator.clipboard.writeText(item.id)}>
            <Copy size={13} /> {t("Copier l'identifiant")}
          </button>
          <button className="quiet danger" onClick={() => void s().edit({ type: "delete", ids: [item.id] })}>
            <Trash2 size={13} /> {t("Supprimer")}
          </button>
        </div>
      </Section>
    </>
  );
}

function Relations({ t, title, relations, empty }: { t: TFunction; title: string; relations: Relation[]; empty: string }) {
  const s = useCanvasStore.getState;
  return (
    <Section title={title} trailing={relations.length}>
      {relations.length === 0 && <p className="inspector-hint">{empty}</p>}
      {relations.map((r) => (
        <Row
          key={`${r.linkID}-${r.other.id}`}
          title={refTitle(t, r.other)}
          subtitle={r.label}
          icon={<Crosshair size={12} />}
          onClick={() => s().reveal(r.other.id, box(r.other.frame))}
        />
      ))}
    </Section>
  );
}

function Row({ title, subtitle, icon, onClick }: { title: string; subtitle?: string; icon: React.ReactNode; onClick: () => void }) {
  return (
    <button className="inspector-row" onClick={onClick}>
      <span className="inspector-row-text">
        <span className="inspector-row-title">{title}</span>
        {subtitle && <span className="inspector-row-subtitle">{subtitle}</span>}
      </span>
      <span className="inspector-row-icon">{icon}</span>
    </button>
  );
}

function LinkDetails({ t, details }: { t: TFunction; details: { type: "link" } & LinkInspection }) {
  const { link } = details;
  const s = useCanvasStore.getState;
  const arrows = { none: "—", forward: "→", backward: "←", both: "↔" } as const;
  const from = details.from ? refTitle(t, details.from) : "";
  const to = details.to ? refTitle(t, details.to) : "";
  return (
    <>
      <div className="inspector-heading">
        <div className="inspector-kind" style={{ color: tint(link.color) ?? undefined }}>
          {t("Lien")}
        </div>
        <h3 className="inspector-title">{link.label || t("Sans libellé")}</h3>
        <span className="muted inspector-text">
          {from} {arrows[link.direction]} {to}
        </span>
      </div>
      <Section title={t("Sens")}>
        <div className="segmented wide">
          {LINK_DIRECTIONS.map((direction) => (
            <button
              key={direction}
              className={direction === link.direction ? "selected" : ""}
              title={directionLabel(t, direction)}
              onClick={() => s().updateLink(link.id, { direction })}
            >
              <LinkSample direction={direction} style="solid" color="plain" small />
            </button>
          ))}
        </div>
      </Section>
      <Section title={t("Trait")}>
        <div className="segmented wide">
          {LINK_STYLES.map((style) => (
            <button key={style} className={style === link.style ? "selected" : ""} onClick={() => s().updateLink(link.id, { style })}>
              {styleLabel(t, style)}
            </button>
          ))}
        </div>
      </Section>
      <Section title={t("Couleur")}>
        <ColorDots current={link.color} choose={(color) => s().updateLink(link.id, { color })} />
      </Section>
      <div className="inspector-buttons">
        <button className="outline" onClick={() => s().editLinkLabel(link.id)}>
          {link.label ? t("Modifier le libellé…") : t("Ajouter un libellé…")}
        </button>
        {(link.fromSide || link.toSide) && (
          <button className="quiet" onClick={() => s().autoAnchor(link.id)}>
            {t("Ancrage automatique")}
          </button>
        )}
        <button className="quiet danger" onClick={() => void s().edit({ type: "deleteConnection", id: link.id })}>
          {t("Supprimer")}
        </button>
      </div>
    </>
  );
}

/** « PNG · 1800 × 1200 · 120 Ko » (`fileFacts`) */
function fileFacts(t: TFunction, item: CanvasItem): string {
  const parts: string[] = [];
  const ext = item.asset?.split(".").pop();
  if (ext && ext !== item.asset) parts.push(ext.toUpperCase());
  const m = item.media;
  if (m?.pixelWidth && m.pixelHeight) parts.push(`${Math.round(m.pixelWidth)} × ${Math.round(m.pixelHeight)}`);
  if (m?.duration != null) parts.push(formatDuration(m.duration));
  if (m?.pageCount) parts.push(m.pageCount === 1 ? t("1 page") : t("{{count}} pages", { count: m.pageCount }));
  if (m?.fileSize != null) parts.push(fileSize(t, m.fileSize));
  return parts.join(" · ");
}
