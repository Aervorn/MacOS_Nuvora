import { useEffect, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderSync, LayoutDashboard, Settings2, type LucideIcon } from "lucide-react";
import { useAppStore } from "../../app/store";
import { checkForUpdates, installUpdate, updatesEnabled, useUpdater } from "../../app/updater";
import { THEMES, THEME_ACCENTS, updateSettings, useSettings, useSettingsStore } from "../../app/settings";
import { ipc } from "../../lib/ipc";
import type { Theme } from "../../bindings/Theme";
import { AUTOSAVE_CHOICES } from "../canvas/canvasStore";
import { LINK_DIRECTIONS, autosaveLabel, directionLabel } from "../canvas/labels";

// Réglages de Nuvora (⌘,, `SettingsView.swift`) : affichés à la place du canvas. Chaque choix s'applique et
// s'enregistre tout de suite (`settings.json`).

export function themeLabel(t: (key: string) => string, theme: Theme): string {
  return {
    system: t("Couleur de macOS"),
    aurora: t("Aurore"),
    ocean: t("Océan"),
    forest: t("Forêt"),
    sunset: t("Crépuscule"),
    rose: t("Rose"),
    graphite: t("Graphite"),
  }[theme];
}

export function SettingsScreen() {
  const { t } = useTranslation();
  const close = () => useAppStore.getState().setSettingsOpen(false);

  // Échap ferme les réglages (sauf dans une liste déroulante ouverte)
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.code !== "Escape" || useAppStore.getState().paletteOpen) return;
      e.preventDefault();
      useAppStore.getState().setSettingsOpen(false);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  return (
    <div className="settings-screen">
      <header className="titlebar-space settings-header" data-tauri-drag-region>
        <h2 data-tauri-drag-region>{t("Réglages")}</h2>
        <span className="header-spacer" data-tauri-drag-region />
        <button className="button" onClick={close}>
          {t("Terminé")}
        </button>
      </header>
      <div className="settings-body">
        {/* Général et Canvas côte à côte quand la place le permet, sinon l'un sous l'autre */}
        <div className="settings-columns">
          <Panel title={t("Général")} icon={Settings2} tint="var(--settings-blue)">
            <GeneralSettings />
          </Panel>
          <Panel title={t("Canvas")} icon={LayoutDashboard} tint="var(--settings-purple)">
            <CanvasSettings />
          </Panel>
        </div>
        <Panel title={t("Mises à jour")} icon={FolderSync} tint="var(--settings-green)">
          <UpdateSettings />
        </Panel>
      </div>
    </div>
  );
}

/** Un groupe de réglages : un titre et un fond très légèrement coloré */
function Panel({ title, icon: Icon, tint, children }: { title: string; icon: LucideIcon; tint: string; children: ReactNode }) {
  return (
    <section className="settings-panel" style={{ "--tint": tint } as React.CSSProperties}>
      <h3>
        <Icon size={17} strokeWidth={1.9} /> {title}
      </h3>
      {children}
    </section>
  );
}

/** Sous-groupe d'un panneau : un petit titre, des réglages, une explication */
function Group({ title, footer, children }: { title?: string; footer?: ReactNode; children: ReactNode }) {
  return (
    <div className="settings-group">
      {title && <div className="settings-group-title">{title}</div>}
      {children}
      {footer && <p className="settings-footer">{footer}</p>}
    </div>
  );
}

/** Une ligne : libellé à gauche, réglage à droite */
function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="settings-row">
      <span className="settings-label">{label}</span>
      {children}
    </div>
  );
}

function Select<T extends string | number>({ value, options, onChange }: { value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <select
      className="settings-select"
      value={String(value)}
      onChange={(e) => {
        const chosen = options.find(([v]) => String(v) === e.target.value);
        if (chosen) onChange(chosen[0]);
      }}
    >
      {options.map(([v, label]) => (
        <option key={String(v)} value={String(v)}>
          {label}
        </option>
      ))}
    </select>
  );
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="settings-toggle">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span>{label}</span>
    </label>
  );
}

/** `~/…` plutôt que `/Users/yohan/…` */
const tildePath = (path: string) => path.replace(/^\/Users\/[^/]+/, "~");

function GeneralSettings() {
  const { t } = useTranslation();
  const appearance = useSettings((s) => s.appearance);
  const theme = useSettings((s) => s.theme);
  const language = useSettings((s) => s.language);
  const uiFont = useSettings((s) => s.uiFont);
  const canvasFont = useSettings((s) => s.canvasFont);
  const fileManagerMode = useSettings((s) => s.fileManager);
  const fileManagerPath = useSettings((s) => s.fileManagerPath);
  const fonts = useSettingsStore((s) => s.fonts);
  const fileManager = useSettingsStore((s) => s.fileManager);
  const info = useAppStore((s) => s.info);

  useEffect(() => {
    void useSettingsStore.getState().loadFonts();
    void useSettingsStore.getState().refreshFileManager();
  }, []);

  /** Police choisie mais absente du Mac : gardée dans la liste, pour ne pas la perdre en ouvrant les réglages */
  const fontOptions = (current: string): [string, string][] => {
    const families = fonts ?? [];
    const list = current && !families.includes(current) ? [current, ...families] : families;
    return [["", t("Police de macOS")], ...list.map((f): [string, string] => [f, f])];
  };

  const chooseApp = async () => {
    const path = await open({
      multiple: false,
      directory: false,
      defaultPath: "/Applications",
      title: t("Choisir l'app qui affiche les fichiers"),
      filters: [{ name: t("Applications"), extensions: ["app"] }],
    });
    if (typeof path === "string") updateSettings({ fileManager: "custom", fileManagerPath: path });
  };

  const fileManagerSummary =
    fileManagerMode === "finder"
      ? t("Les fichiers s'affichent dans le Finder.")
      : fileManagerMode === "custom"
        ? t("Les fichiers s'affichent dans {{name}}.", { name: fileManagerPath ? fileManager.name : "—" })
        : fileManager.detected
          ? t("Remplaçant du Finder détecté : {{name}}.", { name: fileManager.detected })
          : t("Aucun remplaçant du Finder détecté : les fichiers s'affichent dans le Finder.");

  return (
    <>
      <Group title={t("Apparence")}>
        <Row label={t("Apparence")}>
          <Select
            value={appearance}
            options={[
              ["system", t("Automatique")],
              ["light", t("Clair")],
              ["dark", t("Sombre")],
            ]}
            onChange={(v) => updateSettings({ appearance: v })}
          />
        </Row>
        <Row label={t("Thème de couleur")}>
          <span className="theme-choices" role="radiogroup">
            {THEMES.map((th) => (
              <button
                key={th}
                role="radio"
                aria-checked={th === theme}
                className={`theme-dot ${th === theme ? "selected" : ""} ${th === "system" ? "system" : ""}`}
                style={{ background: THEME_ACCENTS[th] ?? undefined }}
                title={themeLabel(t, th)}
                onClick={() => updateSettings({ theme: th })}
              />
            ))}
            <span className="theme-name">{themeLabel(t, theme)}</span>
          </span>
        </Row>
        <Row label={t("Langue")}>
          <Select
            value={language}
            options={[
              ["system", t("Langue du système")],
              ["fr", "Français"],
              ["en", "English"],
            ]}
            onChange={(v) => updateSettings({ language: v })}
          />
        </Row>
      </Group>

      <Group
        title={t("Polices")}
        footer={t("La police du canvas s'applique aux notes, aux titres des conteneurs et aux libellés des liens.")}
      >
        <Row label={t("Police de l'interface")}>
          <Select value={uiFont} options={fontOptions(uiFont)} onChange={(v) => updateSettings({ uiFont: v })} />
        </Row>
        <Row label={t("Police du canvas")}>
          <Select value={canvasFont} options={fontOptions(canvasFont)} onChange={(v) => updateSettings({ canvasFont: v })} />
        </Row>
        <p className="font-preview" style={{ fontFamily: "var(--font-canvas)" }}>
          {t("Portez ce vieux whisky au juge blond qui fume.")}
        </p>
      </Group>

      <Group title={t("Gestionnaire de fichiers")} footer={fileManagerSummary}>
        <Row label={t("Afficher les fichiers dans")}>
          <span className="settings-inline">
            <Select
              value={fileManagerMode}
              options={[
                ["auto", t("Automatique")],
                ["finder", "Finder"],
                ["custom", t("Une autre app")],
              ]}
              onChange={(v) => (v === "custom" && !fileManagerPath ? void chooseApp() : updateSettings({ fileManager: v }))}
            />
            {fileManagerMode === "custom" && (
              <button className="button" onClick={() => void chooseApp()}>
                {t("Choisir…")}
              </button>
            )}
          </span>
        </Row>
      </Group>

      {info && (
        <Group
          title={t("Données")}
          footer={t("Tes canvas et leurs fichiers sont enregistrés ici, et nulle part ailleurs. Time Machine les sauvegarde avec le reste de ton Mac.")}
        >
          <div className="settings-path" title={info.dataDir}>
            {tildePath(info.dataDir)}
          </div>
          <div>
            <button className="button" onClick={() => void ipc.revealPath(info.dataDir)}>
              {t("Afficher dans {{name}}", { name: fileManager.name === "Finder" ? t("le Finder") : fileManager.name })}
            </button>
          </div>
        </Group>
      )}
    </>
  );
}

function CanvasSettings() {
  const { t } = useTranslation();
  const s = useSettings((settings) => settings);

  return (
    <>
      <Group
        title={t("Enregistrement")}
        footer={t("⌘S enregistre à tout moment. Dans tous les cas, le canvas est enregistré quand tu en changes et quand tu quittes Nuvora.")}
      >
        <Row label={t("Enregistrement automatique")}>
          <Select
            value={s.autosaveMinutes}
            options={AUTOSAVE_CHOICES.map((m): [number, string] => [m, autosaveLabel(t, m)])}
            onChange={(v) => updateSettings({ autosaveMinutes: v })}
          />
        </Row>
      </Group>

      <Group title={t("Affichage")}>
        <Row label={t("Fond")}>
          <Select
            value={s.gridStyle}
            options={[
              ["dots", t("Points")],
              ["lines", t("Quadrillage")],
              ["plain", t("Uni")],
            ]}
            onChange={(v) => updateSettings({ gridStyle: v })}
          />
        </Row>
        <Toggle label={t("Aligner les éléments sur la grille")} checked={s.snapToGrid} onChange={(v) => updateSettings({ snapToGrid: v })} />
        <Toggle label={t("Afficher la miniature du canvas")} checked={s.showMinimap} onChange={(v) => updateSettings({ showMinimap: v })} />
        <Row label={t("Sens des nouveaux liens")}>
          <Select
            value={s.linkDirection}
            options={LINK_DIRECTIONS.map((d): [typeof d, string] => [d, directionLabel(t, d)])}
            onChange={(v) => updateSettings({ linkDirection: v })}
          />
        </Row>
      </Group>

      <Group
        title={t("Notes vocales")}
        footer={t("La transcription se fait sur ton Mac : l'audio n'est jamais envoyé en ligne. Si la langue n'est pas encore téléchargée, active la dictée dans Réglages Système › Clavier.")}
      >
        <Toggle
          label={t("Transcrire automatiquement les notes vocales")}
          checked={s.autoTranscribe}
          onChange={(v) => updateSettings({ autoTranscribe: v })}
        />
        <Row label={t("Langue de transcription")}>
          <Select
            value={s.transcriptionLocale}
            options={[
              ["system", t("Langue du système")],
              ["fr-FR", "Français"],
              ["en-US", "English (US)"],
              ["en-GB", "English (UK)"],
            ]}
            onChange={(v) => updateSettings({ transcriptionLocale: v })}
          />
        </Row>
      </Group>

      <Group
        title={t("Liens web")}
        footer={t("Nuvora lit le titre, l'image et l'icône de la page directement sur le site, une seule fois, puis les garde avec le canvas. Désactivé, aucun lien n'est ouvert sans toi.")}
      >
        <Toggle
          label={t("Récupérer l'aperçu des pages web")}
          checked={s.fetchLinkPreviews}
          onChange={(v) => updateSettings({ fetchLinkPreviews: v })}
        />
      </Group>
    </>
  );
}

/** Panneau « Mises à jour » (`UpdateSettings` en Swift, avec Sparkle) : recherche automatique, recherche à la
 *  demande, puis installation et relance */
function UpdateSettings() {
  const { t } = useTranslation();
  const info = useAppStore((s) => s.info);
  const automatic = useSettings((s) => s.checkForUpdates);
  const { status, version, notes, progress, error, lastCheck } = useUpdater();

  if (!updatesEnabled)
    return (
      <div className="settings-group">
        <p className="muted">{t("Désactivées dans les versions de développement.")}</p>
        {info && <p className="muted">{t("Version {{version}}", { version: info.version })}</p>}
      </div>
    );

  const state =
    status === "checking"
      ? t("Recherche…")
      : status === "upToDate"
        ? t("Nuvora est à jour.")
        : status === "available"
          ? t("Nuvora {{version}} est disponible.", { version })
          : status === "downloading"
            ? progress != null
              ? t("Téléchargement… {{percent}} %", { percent: Math.round(progress * 100) })
              : t("Téléchargement…")
            : status === "installing"
              ? t("Installation, puis Nuvora va se relancer…")
              : status === "error"
                ? t("La recherche a échoué : {{error}}", { error })
                : null;

  return (
    <>
      <Toggle
        label={t("Rechercher automatiquement les mises à jour")}
        checked={automatic}
        onChange={(v) => updateSettings({ checkForUpdates: v })}
      />
      <div className="settings-group">
        {info && <p className="muted">{t("Version {{version}}", { version: info.version })}</p>}
        {state && <p className={status === "error" ? "error-text" : status === "available" ? "" : "muted"}>{state}</p>}
        {status === "available" && notes && <pre className="update-notes">{notes}</pre>}
        <div className="settings-inline">
          {status === "available" ? (
            <button className="button primary" onClick={() => void installUpdate()}>
              {t("Installer et relancer")}
            </button>
          ) : (
            <button
              className="button"
              disabled={status === "checking" || status === "downloading" || status === "installing"}
              onClick={() => void checkForUpdates()}
            >
              {t("Rechercher maintenant")}
            </button>
          )}
        </div>
        {lastCheck && (
          <p className="muted settings-hint">
            {t("Dernière recherche : {{time}}", { time: new Date(lastCheck).toLocaleString([], { dateStyle: "short", timeStyle: "short" }) })}
          </p>
        )}
      </div>
    </>
  );
}
