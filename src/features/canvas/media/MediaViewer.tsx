import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, ExternalLink, FolderOpen, X } from "lucide-react";
import type { TFunction } from "i18next";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import { useCanvasStore } from "../canvasStore";
import { indexScene } from "../sceneIndex";
import { assetPath, assetUrl, exportFile, extensionOf, openWithDefaultApp, revealFile, revealLabel } from "./mediaActions";
import { showsInPage, useThumbnail } from "./MediaCards";

// Aperçu en grand d'une image, d'une vidéo ou d'un PDF (`quickLookPreview` en Swift), dans la fenêtre, par-dessus
// le canvas. Échap, un clic à côté ou la croix le ferment. Les autres documents passent par Quick Look (macOS).

export function MediaViewer() {
  const { t } = useTranslation();
  const id = useCanvasStore((s) => s.viewing);
  const item = useCanvasStore((s) => (s.viewing && s.scene ? indexScene(s.scene).byId.get(s.viewing) : undefined));
  const close = () => useCanvasStore.getState().setViewing(null);

  useEffect(() => {
    if (!id) return;
    const key = (e: KeyboardEvent) => {
      // Échap, ou espace comme dans Quick Look (sauf pendant la lecture d'une vidéo, où l'espace la met en pause)
      if (e.code === "Escape" || (e.code === "Space" && !(e.target instanceof HTMLVideoElement))) {
        e.preventDefault();
        e.stopPropagation();
        useCanvasStore.getState().setViewing(null);
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [id]);

  // L'élément a disparu (supprimé, autre canvas) : l'aperçu se ferme
  useEffect(() => {
    if (id && !item) useCanvasStore.getState().setViewing(null);
  }, [id, item]);

  return id && item ? <Viewer item={item} close={close} t={t} /> : null;
}

function Viewer({ item, close, t }: { item: CanvasItem; close: () => void; t: TFunction }) {
  // Image que WebKit ne lit pas (ICNS, PSD…) : sa miniature Quick Look, en grand
  const thumbnail = useThumbnail(item.kind === "image" && !showsInPage(item.asset) ? assetPath(item.asset) : null, 2048);
  const url = assetUrl(item.asset);
  if (!url) return null;
  const name = item.originalName || item.asset || "";
  const pdf = item.kind === "document" && extensionOf(item.asset) === "pdf";

  return (
    <div className="viewer-backdrop" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div className="viewer-bar">
        <span className="viewer-name">{name}</span>
        <button className="icon-button" title={t("Ouvrir avec l'app par défaut")} onClick={() => openWithDefaultApp(item.id)}>
          <ExternalLink size={15} />
        </button>
        <button className="icon-button" title={revealLabel(t)} onClick={() => revealFile(item.id)}>
          <FolderOpen size={15} />
        </button>
        <button className="icon-button" title={t("Enregistrer une copie…")} onClick={() => void exportFile(item.id)}>
          <Download size={15} />
        </button>
        <button className="icon-button" title={t("Fermer (Échap)")} onClick={close}>
          <X size={16} />
        </button>
      </div>
      {item.kind === "image" && (showsInPage(item.asset) || thumbnail) && (
        <img className="viewer-media" src={showsInPage(item.asset) ? url : thumbnail!} alt={name} />
      )}
      {item.kind === "video" && <video className="viewer-media" src={url} controls autoPlay playsInline />}
      {pdf && <iframe className="viewer-pdf" src={url} title={name} />}
    </div>
  );
}

/** Fenêtre « Renommer » d'un fichier (image, vidéo, document, note vocale) ou d'un lien web : le nom affiché sur la
 *  carte. Un lien sans nom reprend le titre de la page. */
export function RenameFileDialog() {
  const { t } = useTranslation();
  const id = useCanvasStore((s) => s.renamingFile);
  const target = useCanvasStore((s) => (s.renamingFile && s.scene ? indexScene(s.scene).byId.get(s.renamingFile) : undefined));
  const isLink = target?.kind === "link";
  const current = (isLink ? target?.text : target?.originalName) ?? "";
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!id) return;
    setText(current);
    const timer = setTimeout(() => {
      input.current?.focus();
      // Le nom sans l'extension est sélectionné, comme dans le Finder (un lien : tout)
      const dot = isLink ? -1 : current.lastIndexOf(".");
      input.current?.setSelectionRange(0, dot > 0 ? dot : current.length);
    }, 60);
    return () => clearTimeout(timer);
    // Seulement à l'ouverture
  }, [id]);

  if (!id) return null;
  const s = useCanvasStore.getState();
  const close = () => s.setRenamingFile(null);
  const save = () => {
    const name = text.trim();
    if (name !== current) void s.edit({ type: "rename", id, name });
    close();
  };

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <form
        className="dialog"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            close();
          }
        }}
      >
        <h3>{t("Renommer")}</h3>
        <input
          ref={input}
          value={text}
          placeholder={isLink ? (target?.preview?.title ?? t("Titre de la page")) : t("Nom")}
          onChange={(e) => setText(e.target.value)}
        />
        <div className="dialog-buttons">
          <button type="button" onClick={close}>
            {t("Annuler")}
          </button>
          <button type="submit" className="primary">
            {t("Renommer")}
          </button>
        </div>
      </form>
    </div>
  );
}
