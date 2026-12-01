import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Code2, Copy, Eye, ListChecks, Trash2, X } from "lucide-react";
import type { MarkdownBlock } from "../../../bindings/MarkdownBlock";
import { ipc } from "../../../lib/ipc";
import { useCanvasStore } from "../canvasStore";
import { indexScene } from "../sceneIndex";
import { tint } from "../ItemCard";
import { MarkdownToolbar } from "./MarkdownToolbar";
import { MarkdownView, taskProgress } from "./MarkdownView";
import { registerTextField } from "./textField";

// Éditeur complet d'une note (`FullNoteEditor.swift`) : une fenêtre flottante sur le canvas, déplaçable
// par son en-tête, avec le Markdown d'un côté et son rendu de l'autre (onglets). Échap la ferme.

const WIDTH = 460;

export function FullNoteEditor() {
  const { t, i18n } = useTranslation();
  const editing = useCanvasStore((s) => s.editing);
  const draft = useCanvasStore((s) => s.draft);
  const scene = useCanvasStore((s) => s.scene);
  const viewSize = useCanvasStore((s) => s.viewSize);
  const [preview, setPreview] = useState(false);
  const [blocks, setBlocks] = useState<MarkdownBlock[]>([]);
  const [origin, setOrigin] = useState<{ x: number; y: number } | null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const drag = useRef<{ x: number; y: number; ox: number; oy: number } | null>(null);

  const open = editing?.mode === "full";
  const item = open && scene ? indexScene(scene).byId.get(editing.id) : undefined;

  // Rendu de l'aperçu (et du compteur de tâches) peu après la saisie
  useEffect(() => {
    if (!open) return;
    const timer = setTimeout(() => void ipc.markdownBlocks(draft).then(setBlocks), 120);
    return () => clearTimeout(timer);
  }, [open, draft]);

  // Le champ a le clavier à l'ouverture et en revenant du rendu
  useEffect(() => {
    const el = field.current;
    if (!open || preview || !el) return;
    el.focus();
    return registerTextField(el);
  }, [open, preview, editing?.id]);

  // Nouvelle note ouverte : la fenêtre revient à sa place par défaut
  useEffect(() => setOrigin(null), [editing?.id]);

  if (!open || !item) return null;

  const height = Math.max(320, Math.min(600, viewSize.height - 110));
  const fallback = { x: Math.max(12, viewSize.width - WIDTH - 16), y: 14 };
  const position = origin ?? fallback;
  const end = () => void useCanvasStore.getState().endEditing();
  const title = noteTitle(blocks) || t("Note sans titre");
  const progress = taskProgress(blocks);
  const created = new Date(item.createdAt).toLocaleDateString(i18n.language, { dateStyle: "long" });

  return (
    <div
      className="full-editor"
      data-interactive
      style={{ transform: `translate(${position.x}px, ${position.y}px)`, width: WIDTH, height }}
      onKeyDown={(e) => {
        if (e.key === "Escape" || (e.key === "Enter" && e.metaKey)) {
          e.preventDefault();
          e.stopPropagation();
          end();
        }
      }}
    >
      <header
        className="full-editor-header"
        // Glisser l'en-tête déplace la fenêtre, sans la laisser sortir du canvas
        onPointerDown={(e) => {
          if ((e.target as Element).closest("button")) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          drag.current = { x: e.clientX, y: e.clientY, ox: position.x, oy: position.y };
        }}
        onPointerMove={(e) => {
          const d = drag.current;
          if (!d) return;
          setOrigin({
            x: Math.min(Math.max(d.ox + e.clientX - d.x, 0), Math.max(0, viewSize.width - WIDTH)),
            y: Math.min(Math.max(d.oy + e.clientY - d.y, 0), Math.max(0, viewSize.height - 60)),
          });
        }}
        onPointerUp={() => (drag.current = null)}
      >
        <div className="full-editor-meta">
          <span className="full-editor-dot" style={{ background: tint(item.color) ?? "var(--text-secondary)" }} />
          <span>
            {t("Note")} · {created}
          </span>
          <span className="header-spacer" />
          <button className="icon-button" title={t("Fermer (Échap)")} onClick={end}>
            <X size={14} />
          </button>
        </div>
        <h2>{title}</h2>
      </header>

      <div className="full-editor-bar">
        <div className="segmented">
          <button className={preview ? "" : "selected"} onClick={() => setPreview(false)} title={t("Code Markdown")}>
            <Code2 size={13} />
          </button>
          <button className={preview ? "selected" : ""} onClick={() => setPreview(true)} title={t("Aperçu")}>
            <Eye size={13} />
          </button>
        </div>
        <span className="header-spacer" />
        {progress && (
          <span className="muted full-editor-progress">
            <ListChecks size={12} /> {progress}
          </span>
        )}
      </div>
      {!preview && <MarkdownToolbar />}

      <div className="full-editor-body">
        {preview ? (
          <div className="full-editor-preview">
            <MarkdownView blocks={blocks} onToggle={(line) => useCanvasStore.getState().toggleTask(item.id, line)} />
          </div>
        ) : (
          <textarea
            ref={field}
            className="full-editor-text"
            value={draft}
            spellCheck
            onChange={(e) => useCanvasStore.getState().setDraft(e.target.value)}
          />
        )}
      </div>

      <footer className="full-editor-footer">
        <button onClick={() => void navigator.clipboard.writeText(draft)}>
          <Copy size={13} /> {t("Copier le Markdown")}
        </button>
        <span className="header-spacer" />
        <button
          className="danger"
          onClick={() => {
            const s = useCanvasStore.getState();
            void s.endEditing().then(() => s.edit({ type: "delete", ids: [item.id] }));
          }}
        >
          <Trash2 size={13} /> {t("Supprimer")}
        </button>
      </footer>
    </div>
  );
}

/** Titre d'une note : sa première ligne lisible, sans les marques (`NoteMarkdown::title`) */
export function noteTitle(blocks: MarkdownBlock[]): string {
  for (const block of blocks) {
    if (block.type === "task") {
      if (block.text) return block.text;
      continue;
    }
    const plain = block.text.split("\n")[0].replaceAll("**", "").replaceAll("`", "");
    if (plain) return plain;
  }
  return "";
}
