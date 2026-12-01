// Champ de texte de la note en cours de modification (dans la carte ou dans l'éditeur complet) : la barre
// Markdown agit sur sa sélection (`MarkdownFormat.editingTextView` en Swift).

let active: HTMLTextAreaElement | null = null;

/** Le champ devient celui de la barre Markdown ; la fonction rendue l'en retire */
export function registerTextField(el: HTMLTextAreaElement): () => void {
  active = el;
  return () => {
    if (active === el) active = null;
  };
}

export const activeTextField = () => (active?.isConnected ? active : null);
