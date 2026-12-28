import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { UpdateNotes } from "aervorn-ui";
import { useAppStore } from "../../app/store";
import { installUpdate, setUpdateDialogOpen, updateOffered, useUpdater } from "../../app/updater";

// Fenêtre « Mise à jour disponible », comme dans les autres apps (règles de design d'`aervorn-ui`) : ouverte par la
// ligne de la barre latérale, le menu Nuvora ou les réglages, jamais toute seule au lancement.

export function UpdateDialog() {
  const { t, i18n } = useTranslation();
  const info = useAppStore((s) => s.info);
  const { status, version, notes, progress, error, dialogOpen } = useUpdater();
  const open = useUpdater(updateOffered) && dialogOpen;
  const primary = useRef<HTMLButtonElement>(null);
  const close = () => setUpdateDialogOpen(false);

  useEffect(() => {
    if (!open) return;
    primary.current?.focus();
    // Sur toute la page : le bouton qui a le clavier disparaît pendant le téléchargement
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      setUpdateDialogOpen(false);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [open]);

  if (!open) return null;
  const busy = status === "downloading" || status === "installing";

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="dialog update-dialog" role="dialog" aria-modal="true" aria-label={t("Mise à jour disponible")} tabIndex={-1}>
        <h3>{t("Mise à jour disponible")}</h3>
        <p className="update-message">
          {t("Nuvora {{version}} est disponible — tu as la {{current}}.", { version, current: info?.version ?? "?" })}
        </p>
        <UpdateNotes notes={notes} lang={i18n.language} title={t("Nouveautés")} />
        {busy && (
          <>
            <p className="update-state muted">
              {status === "installing"
                ? t("Installation, puis Nuvora va se relancer…")
                : progress != null
                  ? t("Téléchargement… {{percent}} %", { percent: Math.round(progress * 100) })
                  : t("Téléchargement…")}
            </p>
            {progress != null && (
              <div className="update-progress">
                <div style={{ width: `${progress * 100}%` }} />
              </div>
            )}
          </>
        )}
        {status === "error" && <p className="dialog-error">{t("L'installation a échoué : {{error}}", { error })}</p>}
        <div className="dialog-buttons">
          {busy ? (
            <button type="button" onClick={close}>
              {t("Continuer en arrière-plan")}
            </button>
          ) : (
            <>
              <button type="button" onClick={close}>
                {t("Plus tard")}
              </button>
              <button ref={primary} type="button" className="primary" onClick={() => void installUpdate()}>
                {t("Installer et relancer")}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
