import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Code2, LaptopMinimalCheck } from "lucide-react";
import { useAppStore } from "../../app/store";
import appIcon from "../../../src-tauri/icons/128x128@2x.png";

// Fenêtre « À propos de Nuvora » (`AboutView.swift`, même style que Flux et Octopus), ouverte par le menu de
// l'app. Une fenêtre dans la page, plutôt qu'une seconde fenêtre de macOS.

const REPOSITORY = "https://github.com/Aervorn/MacOS_Nuvora";

export function AboutDialog() {
  const { t } = useTranslation();
  const open = useAppStore((s) => s.aboutOpen);
  const info = useAppStore((s) => s.info);
  if (!open) return null;
  const close = () => useAppStore.getState().setAboutOpen(false);

  return (
    <div
      className="dialog-backdrop"
      onMouseDown={(e) => e.target === e.currentTarget && close()}
      onKeyDown={(e) => e.key === "Escape" && close()}
      tabIndex={-1}
      ref={(el) => el?.focus()}
    >
      <div className="dialog about-dialog">
        <img className="about-icon" src={appIcon} alt="" draggable={false} />
        <h2>Nuvora</h2>
        <p className="about-version selectable">{info ? t("Version {{version}}", { version: info.version }) : ""}</p>
        <p className="about-pitch">
          {t("Des canvas infinis pour tes idées : notes, notes vocales, images, vidéos, documents et liens, reliés entre eux.")}
        </p>
        <div className="about-local">
          <strong>
            <LaptopMinimalCheck size={14} /> {t("Tes données restent sur ton Mac")}
          </strong>
          <span>{t("Pas de compte, pas de télémétrie, pas de cloud. Tes canvas restent sur ton Mac.")}</span>
        </div>
        <div className="about-credits">
          <span>{t("Créé par Aervorn, avec l'aide de Claude.")}</span>
          <span>{t("Fait avec Tauri, Rust et React · Mises à jour : plugin updater de Tauri")}</span>
          <span>{t("Aperçus des documents : Quick Look · Transcription : reconnaissance vocale de macOS, sur le Mac.")}</span>
        </div>
        <button className="about-link" onClick={() => void openUrl(REPOSITORY).catch(() => undefined)}>
          <Code2 size={13} /> {t("Code source sur GitHub")}
        </button>
      </div>
    </div>
  );
}
