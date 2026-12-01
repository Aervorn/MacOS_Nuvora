import { memo, type ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { MarkdownBlock } from "../../../bindings/MarkdownBlock";
import { parseInline, type Inline } from "./inline";

// Affichage d'une note (`MarkdownText` en Swift) : titres, listes, tâches à cocher, citations, blocs de
// code. Les blocs viennent de Rust (`CanvasScene.notes`, ou `markdown_blocks` pour l'aperçu de l'éditeur
// complet) ; la mise en forme dans une ligne est lue ici (`inline.ts`).
// Les éléments cliquables (cases, liens) portent `data-interactive` : un clic dessus ne déplace pas la carte.

interface Props {
  blocks: MarkdownBlock[];
  /** Taille du texte (13 sur le canvas, comme en Swift) */
  baseSize?: number;
  /** Clic sur une case : numéro de ligne de la tâche dans le texte de la note */
  onToggle?: (line: number) => void;
}

export const MarkdownView = memo(function MarkdownView({ blocks, baseSize = 13, onToggle }: Props) {
  return (
    <div className="markdown" style={{ "--md-size": `${baseSize}px` } as React.CSSProperties}>
      {blocks.map((block, i) => (
        <Block key={i} block={block} onToggle={onToggle} />
      ))}
    </div>
  );
});

function Block({ block, onToggle }: { block: MarkdownBlock; onToggle?: (line: number) => void }) {
  switch (block.type) {
    case "heading":
      return <p className={`md-heading md-h${Math.min(block.level, 3)}`}>{inline(block.text)}</p>;
    case "paragraph":
      return <p>{inline(block.text)}</p>;
    case "bullet":
      return (
        <p className="md-bullet">
          <span className="md-bullet-mark">•</span>
          <span>{inline(block.text)}</span>
        </p>
      );
    case "task":
      return (
        <p className={`md-task ${block.done ? "done" : ""}`}>
          <button
            className="md-checkbox"
            data-interactive
            disabled={!onToggle}
            aria-checked={block.done}
            role="checkbox"
            onClick={() => onToggle?.(block.line)}
          />
          <span>{inline(block.text)}</span>
        </p>
      );
    case "quote":
      return <p className="md-quote">{inline(block.text)}</p>;
    case "code":
      return <pre className="md-code">{block.text}</pre>;
  }
}

function inline(text: string): ReactNode {
  return render(parseInline(text));
}

function render(nodes: Inline[]): ReactNode[] {
  return nodes.map((node, i) => {
    switch (node.type) {
      case "text":
        return node.text;
      case "code":
        return (
          <code key={i} className="md-inline-code">
            {node.text}
          </code>
        );
      case "strong":
        return <strong key={i}>{render(node.children)}</strong>;
      case "em":
        return <em key={i}>{render(node.children)}</em>;
      case "strike":
        return <s key={i}>{render(node.children)}</s>;
      case "link":
        return (
          <a
            key={i}
            href={node.href}
            data-interactive
            title={node.href}
            onClick={(e) => {
              // Ouvert dans le navigateur, jamais dans la fenêtre de l'app
              e.preventDefault();
              void openUrl(node.href).catch(() => undefined);
            }}
          >
            {render(node.children)}
          </a>
        );
    }
  });
}

/** Avancement des tâches : « 2/5 » (`null` sans tâche) */
export function taskProgress(blocks: MarkdownBlock[] | undefined): string | null {
  const tasks = blocks?.filter((b) => b.type === "task") ?? [];
  if (!tasks.length) return null;
  return `${tasks.filter((t) => t.type === "task" && t.done).length}/${tasks.length}`;
}
