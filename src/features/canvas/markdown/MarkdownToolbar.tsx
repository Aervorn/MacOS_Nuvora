import { useTranslation } from "react-i18next";
import { Bold, Check, Code, Heading, Italic, Link, List, ListChecks, Quote } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { Edit } from "../../../bindings/Edit";
import { ipc } from "../../../lib/ipc";
import { useCanvasStore } from "../canvasStore";
import { activeTextField } from "./textField";

// Barre de mise en forme Markdown (`MarkdownToolbar` + `MarkdownFormat` en Swift) : agit sur la sélection
// du champ de la note en cours de modification. Le calcul (marques, préfixes de ligne, lien) est fait par
// Rust (`NoteMarkdown::apply`), avec des positions en unités UTF-16 comme celles d'un champ HTML.

interface Format {
  icon: LucideIcon;
  label: string;
  edit: Edit;
}

export function MarkdownToolbar({ onDone }: { onDone?: () => void }) {
  const { t } = useTranslation();
  const formats: Format[] = [
    { icon: Bold, label: t("Gras"), edit: { type: "wrap", marker: "**" } },
    { icon: Italic, label: t("Italique"), edit: { type: "wrap", marker: "*" } },
    { icon: Code, label: t("Code"), edit: { type: "wrap", marker: "`" } },
    { icon: Heading, label: t("Titre"), edit: { type: "linePrefix", marker: "## " } },
    { icon: List, label: t("Liste à puces"), edit: { type: "linePrefix", marker: "- " } },
    { icon: ListChecks, label: t("Tâche à cocher"), edit: { type: "linePrefix", marker: "- [ ] " } },
    { icon: Quote, label: t("Citation"), edit: { type: "linePrefix", marker: "> " } },
    { icon: Link, label: t("Lien"), edit: { type: "link" } },
  ];

  const apply = async (edit: Edit) => {
    const field = activeTextField();
    if (!field) return;
    const { selectionStart, selectionEnd, value } = field;
    const result = await ipc.markdownApply(
      edit,
      value,
      { location: selectionStart, length: selectionEnd - selectionStart },
      t("texte"),
    );
    if (result.text === value) return;
    useCanvasStore.getState().setDraft(result.text);
    // Après la mise à jour du champ par React
    requestAnimationFrame(() => {
      field.focus();
      field.setSelectionRange(result.selection.location, result.selection.location + result.selection.length);
    });
  };

  return (
    <div
      className="markdown-toolbar"
      data-interactive
      // Le champ garde le clavier et sa sélection
      onMouseDown={(e) => e.preventDefault()}
    >
      {formats.map(({ icon: Icon, label, edit }) => (
        <button key={label} title={label} onClick={() => void apply(edit)}>
          <Icon size={13} strokeWidth={2.2} />
        </button>
      ))}
      {onDone && (
        <>
          <span className="toolbar-divider small" />
          <button className="done" title={t("Terminer (⌘↩)")} onClick={onDone}>
            <Check size={14} strokeWidth={2.6} />
          </button>
        </>
      )}
    </div>
  );
}
