import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ipc } from "../../../lib/ipc";
import { useCanvasStore } from "../canvasStore";
import { indexScene } from "../sceneIndex";
import { addLink, closeLinkDialog, setAddress, useLinkStore } from "./linkActions";
import { parseWebAddress } from "./webAddress";

// Fenêtres « Ajouter un lien web » (`AddLinkSheet` en Swift : l'adresse du presse-papiers est proposée) et
// « Modifier l'adresse » (alerte en Swift). L'adresse est vérifiée pendant la saisie.

export function LinkAddressDialog() {
  const { t } = useTranslation();
  const dialog = useLinkStore((s) => s.dialog);
  const editedUrl = useCanvasStore((s) =>
    dialog?.mode === "edit" && s.scene ? indexScene(s.scene).byId.get(dialog.id)?.url : undefined,
  );
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!dialog) return;
    let live = true;
    const ready = (value: string) => {
      if (!live) return;
      setText(value);
      // Après le relâchement du clic ou du raccourci qui a ouvert la fenêtre
      setTimeout(() => {
        input.current?.focus();
        input.current?.select();
      }, 60);
    };
    if (dialog.mode === "edit") ready(editedUrl ?? "");
    else {
      setText("");
      void ipc
        .clipboardText()
        .then((clip) => ready(parseWebAddress(clip) ? clip.trim() : ""))
        .catch(() => ready(""));
    }
    return () => {
      live = false;
    };
    // Seulement à l'ouverture
  }, [dialog]);

  if (!dialog || (dialog.mode === "edit" && editedUrl === undefined)) return null;
  const address = parseWebAddress(text);
  const invalid = text.trim() !== "" && !address;

  const save = () => {
    if (!address) return;
    if (dialog.mode === "add") void addLink(address.href, dialog.at);
    else void setAddress(dialog.id, address.href);
    closeLinkDialog();
  };

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && closeLinkDialog()}>
      <form
        className="dialog link-dialog"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            closeLinkDialog();
          }
        }}
      >
        <h3>{dialog.mode === "add" ? t("Ajouter un lien web") : t("Modifier l'adresse")}</h3>
        <input
          ref={input}
          value={text}
          placeholder="https://example.com"
          spellCheck={false}
          autoCorrect="off"
          autoCapitalize="off"
          onChange={(e) => setText(e.target.value)}
        />
        {invalid && <p className="dialog-error">{t("Ce n'est pas une adresse web valide.")}</p>}
        <div className="dialog-buttons">
          <button type="button" onClick={closeLinkDialog}>
            {t("Annuler")}
          </button>
          <button type="submit" className="primary" disabled={!address}>
            {dialog.mode === "add" ? t("Ajouter") : t("Valider")}
          </button>
        </div>
      </form>
    </div>
  );
}
