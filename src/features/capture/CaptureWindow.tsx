import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Inbox, TriangleAlert } from "lucide-react";
import { ipc, type CaptureShow } from "../../lib/ipc";
import { errorText, translateError } from "../../app/errors";

// Fenêtre de capture rapide (raccourci réglable, depuis n'importe quelle app) :
// - une idée en Markdown, ou une adresse web, qui part dans la boîte de réception (↩ valide, ⇧↩ va à la ligne,
//   Échap ferme) ;
// - ou le résultat de la capture d'un onglet : ajouté (la fenêtre se ferme seule), ou ce qui manque.

type TabResult = Extract<CaptureShow, { mode: "tab" }>;

function tabMessage(t: TFunction, r: TabResult): string {
  switch (r.status) {
    case "added":
      return r.title ? t("« {{title}} » ajouté à {{inbox}}", { title: r.title, inbox: r.inbox }) : t("Onglet ajouté à {{inbox}}", { inbox: r.inbox });
    case "notABrowser":
      return r.detail === "Nuvora"
        ? t("Nuvora était au premier plan : passe d'abord sur l'onglet du navigateur, puis refais le raccourci.")
        : t("L'app au premier plan n'est pas un navigateur pris en charge ({{app}}).", { app: r.detail ?? "?" });
    case "automation":
      return t(
        "macOS refuse que Nuvora pilote cette app. Autorise-le dans Réglages Système › Confidentialité et sécurité › Automatisation (pendant le développement, c'est ton Terminal qui apparaît).",
      );
    case "accessibility":
      return t(
        "Ce navigateur ne donne son onglet qu'à travers sa barre d'adresse, ce qui demande l'autorisation Accessibilité. Active-la pour Nuvora (en développement : pour ton Terminal), puis refais le raccourci.",
      );
    case "failed":
      return t("L'onglet n'a pas pu être lu.");
  }
}

export function CaptureWindow() {
  const { t } = useTranslation();
  const [view, setView] = useState<CaptureShow>({ mode: "idea" });
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const closeTimer = useRef<ReturnType<typeof setTimeout>>(undefined);

  useEffect(() => {
    const show = (payload: CaptureShow) => {
      clearTimeout(closeTimer.current);
      setView(payload);
      // Une idée commencée reste là si on rappelle la fenêtre après avoir cliqué ailleurs (Échap l'efface)
      setError(null);
      setBusy(false);
      setCopied(false);
      if (payload.mode === "idea") setTimeout(() => field.current?.focus(), 30);
      // Onglet ajouté : le message reste un instant, puis on revient à l'app d'où on vient
      else if (payload.status === "added") closeTimer.current = setTimeout(() => void ipc.captureCancel(), 1600);
    };
    // Fenêtre neuve : ce qu'elle doit montrer l'attend côté Rust
    void ipc.capturePending().then((p) => show(p ?? { mode: "idea" }));
    const unlisten = listen<CaptureShow>("capture-show", (e) => show(e.payload));
    // Fenêtre quittée sans rien valider : elle se ferme
    const onBlur = () => {
      if (!field.current?.value.trim()) void ipc.captureCancel();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setText("");
      void ipc.captureCancel();
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("keydown", onKey);
    return () => {
      void unlisten.then((f) => f());
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const submit = async () => {
    if (!text.trim() || busy) return;
    setBusy(true);
    try {
      await ipc.captureSubmit(text);
      setText("");
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  if (view.mode === "tab") {
    const ok = view.status === "added";
    return (
      <div className="capture-window" data-tauri-drag-region>
        <div className="capture-title" data-tauri-drag-region>
          <Inbox size={14} /> {t("Capture de l'onglet")}
          <span className="capture-hint" data-tauri-drag-region>
            {t("Échap fermer")}
          </span>
        </div>
        <div className={`capture-result ${ok ? "ok" : "problem"}`} data-tauri-drag-region>
          {ok ? <CheckCircle2 size={22} /> : <TriangleAlert size={22} />}
          <p>{tabMessage(t, view)}</p>
        </div>
        {!ok && view.detail && view.status !== "notABrowser" && <p className="muted capture-detail" title={translateError(view.detail)}>{translateError(view.detail)}</p>}
        {(view.status === "accessibility" || view.status === "automation") && (
          <div className="capture-actions">
            <button className="button primary" onClick={() => void ipc.openPrivacySettings(view.status === "accessibility" ? "accessibility" : "automation")}>
              {view.status === "accessibility" ? t("Ouvrir les réglages Accessibilité") : t("Ouvrir les réglages Automatisation")}
            </button>
          </div>
        )}
        {!ok && (
          <div className="capture-actions">
            <button
              className="button"
              onClick={() =>
                void ipc.captureLog().then((log) => {
                  void navigator.clipboard.writeText(`${tabMessage(t, view)}\n${view.detail ?? ""}\n\n${log}`);
                  setCopied(true);
                })
              }
            >
              {copied ? t("Copié") : t("Copier le journal")}
            </button>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="capture-window" data-tauri-drag-region>
      <div className="capture-title" data-tauri-drag-region>
        <Inbox size={14} /> {t("Capture rapide")}
        <span className="capture-hint" data-tauri-drag-region>
          {t("↩ ajouter à la boîte de réception · ⇧↩ à la ligne · Échap fermer")}
        </span>
      </div>
      <textarea
        ref={field}
        className="capture-field"
        value={text}
        placeholder={t("Une idée, une tâche, une adresse web…")}
        spellCheck
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            void submit();
          }
        }}
      />
      {error && <p className="error-text capture-error">{error}</p>}
    </div>
  );
}
