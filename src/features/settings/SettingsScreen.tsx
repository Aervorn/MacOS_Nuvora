import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { Bot, Copy, FolderSync, Inbox, LayoutDashboard, RefreshCw, Settings2, type LucideIcon } from "lucide-react";
import { useAppStore } from "../../app/store";
import { checkForUpdates, setUpdateDialogOpen, updateOffered, updatesEnabled, useUpdater } from "../../app/updater";
import { THEMES, THEME_ACCENTS, updateSettings, useSettings, useSettingsStore } from "../../app/settings";
import { ipc } from "../../lib/ipc";
import type { Theme } from "../../bindings/Theme";
import { displayShortcut, shortcutFromEvent } from "../capture/shortcut";
import { AUTOSAVE_CHOICES } from "../canvas/canvasStore";
import { LINK_DIRECTIONS, autosaveLabel, directionLabel } from "../canvas/labels";
import { errorText, translateError } from "../../app/errors";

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
  const mcpEnabled = useSettings((s) => s.mcpEnabled);
  const close = () => useAppStore.getState().setSettingsOpen(false);
  const updates = (
    <Panel title={t("Mises à jour")} icon={FolderSync} tint="var(--settings-green)">
      <UpdateSettings />
    </Panel>
  );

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
        {/* Deux colonnes de hauteurs proches quand la place le permet, sinon l'une sous l'autre. Le panneau MCP est
            trois fois plus haut une fois activé : « Mises à jour » passe alors dans la colonne de gauche. */}
        <div className="settings-columns">
          <div className="settings-column">
            <Panel title={t("Général")} icon={Settings2} tint="var(--settings-blue)">
              <GeneralSettings />
            </Panel>
            <Panel title={t("Capture rapide")} icon={Inbox} tint="var(--settings-blue)">
              <CaptureSettings />
            </Panel>
            {mcpEnabled && updates}
          </div>
          <div className="settings-column">
            <Panel title={t("Canvas")} icon={LayoutDashboard} tint="var(--settings-purple)">
              <CanvasSettings />
            </Panel>
            <Panel title={t("Connexion aux apps IA (MCP)")} icon={Bot} tint="var(--settings-purple)">
              <McpSettings />
            </Panel>
            {!mcpEnabled && updates}
          </div>
        </div>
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

/** Choix exclusif entre quelques boutons : le sélecteur `.segmented` d'aervorn-ui */
function Segmented<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="group" aria-label={label}>
      {options.map(([option, text]) => (
        <button key={option} type="button" aria-pressed={option === value} className={option === value ? "selected" : ""} onClick={() => onChange(option)}>
          {text}
        </button>
      ))}
    </div>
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
          <Segmented
            label={t("Apparence")}
            value={appearance}
            options={[
              ["system", t("Système")],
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
          <Segmented
            label={t("Langue")}
            value={language}
            options={[
              ["system", t("Système")],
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
        <Toggle
          label={t("Repères d'alignement sur les éléments voisins (⌘ pendant le geste : désactivés)")}
          checked={s.alignmentGuides}
          onChange={(v) => updateSettings({ alignmentGuides: v })}
        />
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

/** Capture rapide : boîte de réception et raccourcis */
function CaptureSettings() {
  const { t } = useTranslation();
  const enabled = useSettings((s) => s.globalCapture);
  const idea = useSettings((s) => s.captureIdeaShortcut);
  const tab = useSettings((s) => s.captureTabShortcut);
  const alwaysShowInbox = useSettings((s) => s.alwaysShowInbox);
  const [status, setStatus] = useState<{ ideaError: string | null; tabError: string | null }>({ ideaError: null, tabError: null });

  useEffect(() => {
    // Les raccourcis sont enregistrés auprès de macOS quand le réglage est sauvé : état relu peu après
    const timer = setTimeout(() => void ipc.captureStatus().then(setStatus).catch(() => undefined), 300);
    return () => clearTimeout(timer);
  }, [enabled, idea, tab]);

  return (
    <Group
      footer={t(
        "Depuis n'importe quelle app : le premier raccourci ouvre une petite fenêtre pour noter une idée, le second ajoute l'onglet affiché dans le navigateur au premier plan. Tout arrive dans le canvas « Boîte de réception ». Safari, Chrome, Vivaldi, Arc, Brave et Edge sont lus par AppleScript (autorisation « Automatisation ») ; Opera, Firefox et Zen par leur barre d'adresse (autorisation « Accessibilité »).",
      )}
    >
      <Toggle
        label={t("Toujours afficher la boîte de réception, même vide")}
        checked={alwaysShowInbox}
        onChange={(v) => {
          updateSettings({ alwaysShowInbox: v });
          if (v) void ipc.libraryEnsureInbox().then(() => useAppStore.getState().refresh());
        }}
      />
      <Toggle label={t("Raccourcis de capture dans toutes les apps")} checked={enabled} onChange={(v) => updateSettings({ globalCapture: v })} />
      {enabled && (
        <>
          <Row label={t("Noter une idée")}>
            <ShortcutField value={idea} fallback="control+alt+super+KeyN" onChange={(v) => updateSettings({ captureIdeaShortcut: v })} />
          </Row>
          {status.ideaError && <p className="error-text settings-hint">{translateError(status.ideaError)}</p>}
          <Row label={t("Ajouter l'onglet du navigateur")}>
            <ShortcutField value={tab} fallback="control+alt+super+KeyS" onChange={(v) => updateSettings({ captureTabShortcut: v })} />
          </Row>
          {status.tabError && <p className="error-text settings-hint">{translateError(status.tabError)}</p>}
        </>
      )}
      <div className="settings-inline">
        <button className="button" onClick={() => void ipc.captureOpen()}>
          {t("Ouvrir la fenêtre de capture")}
        </button>
      </div>
    </Group>
  );
}

/** Champ qui enregistre un raccourci : clic, puis la combinaison voulue (Échap annule, ⌫ efface) */
function ShortcutField({ value, fallback, onChange }: { value: string; fallback: string; onChange: (v: string) => void }) {
  const { t } = useTranslation();
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey) return setRecording(false);
    if ((e.key === "Backspace" || e.key === "Delete") && !e.metaKey && !e.ctrlKey && !e.altKey) {
      onChange("");
      setError(null);
      return setRecording(false);
    }
    const shortcut = shortcutFromEvent(e.nativeEvent);
    if (!shortcut) return;
    void ipc
      .captureCheckShortcut(shortcut)
      .then((checked) => {
        setError(null);
        onChange(checked);
        setRecording(false);
      })
      .catch((err) => setError(errorText(err)));
  };

  return (
    <span className="shortcut-field-wrap">
      <button
        className={`shortcut-field ${recording ? "recording" : ""}`}
        data-recording={recording ? "" : undefined}
        onClick={(e) => {
          // WebKit ne donne pas le clavier à un bouton cliqué
          e.currentTarget.focus();
          setRecording(!recording);
        }}
        onKeyDown={onKeyDown}
        onBlur={() => setRecording(false)}
        title={t("Clique, puis tape la combinaison (⌫ : aucun raccourci, Échap : annuler)")}
      >
        {recording ? t("Tape le raccourci…") : displayShortcut(value) || t("Aucun")}
      </button>
      {value !== fallback && !recording && (
        <button className="button plain" title={t("Revenir au raccourci par défaut")} onClick={() => onChange(fallback)}>
          {displayShortcut(fallback)}
        </button>
      )}
      {error && <span className="error-text settings-hint">{error}</span>}
    </span>
  );
}

/** Jeton aléatoire de 32 caractères */
const newToken = () => crypto.randomUUID().replaceAll("-", "");

function McpSettings() {
  const { t } = useTranslation();
  const enabled = useSettings((s) => s.mcpEnabled);
  const token = useSettings((s) => s.mcpToken);
  const [status, setStatus] = useState<{ running: boolean; url: string; error: string | null } | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [app, setApp] = useState<"code" | "desktop">("code");

  useEffect(() => {
    // Le serveur démarre quand le réglage est enregistré : état relu peu après
    const timer = setTimeout(() => void ipc.mcpStatus().then(setStatus).catch(() => undefined), 300);
    return () => clearTimeout(timer);
  }, [enabled, token]);

  const url = status?.url ?? "http://127.0.0.1:47110/mcp";
  const code = `claude mcp add --transport http nuvora ${url} --header "Authorization: Bearer ${token}"`;
  const desktop = JSON.stringify(
    { mcpServers: { nuvora: { command: "npx", args: ["-y", "mcp-remote", url, "--header", `Authorization: Bearer ${token}`] } } },
    null,
    2,
  );
  const copy = (key: string, value: string) => {
    void navigator.clipboard.writeText(value);
    setCopied(key);
    setTimeout(() => setCopied(null), 1500);
  };

  return (
    <>
      <Group
        footer={t(
          "Pendant que Nuvora est ouvert, Claude Desktop, Claude Code ou une autre app compatible MCP peut chercher, lire, créer, modifier et supprimer des cartes, et dessiner des diagrammes. Seulement depuis ce Mac, avec le jeton ci-dessous. Ce qui touche le canvas ouvert s'annule avec ⌘Z.",
        )}
      >
        <Toggle
          label={t("Autoriser les apps IA à utiliser Nuvora")}
          checked={enabled}
          onChange={(v) => updateSettings(v && !token ? { mcpEnabled: true, mcpToken: newToken() } : { mcpEnabled: v })}
        />
        {enabled && status && (
          <p className={status.error ? "error-text" : "muted"}>
            {status.error ? t("Serveur arrêté : {{error}}", { error: translateError(status.error) }) : status.running ? t("En écoute sur {{url}}", { url }) : t("Démarrage…")}
          </p>
        )}
      </Group>
      {enabled && token && (
        <>
          <Group title={t("Jeton")}>
            <div className="settings-inline">
              <code className="mcp-token">{token.slice(0, 6)}…{token.slice(-4)}</code>
              <button className="button" onClick={() => copy("token", token)}>
                <Copy size={12} /> {copied === "token" ? t("Copié") : t("Copier")}
              </button>
              <button className="button plain" title={t("Les apps déjà configurées devront recevoir le nouveau jeton")} onClick={() => updateSettings({ mcpToken: newToken() })}>
                <RefreshCw size={12} /> {t("Nouveau jeton")}
              </button>
            </div>
          </Group>
          <Group
            title={t("Connecter une app")}
            footer={app === "code" ? t("À lancer une fois dans le Terminal.") : t("À ajouter dans claude_desktop_config.json (Réglages de Claude › Développeur › Modifier la configuration), puis relancer Claude. Demande Node.js (npx).")}
          >
            <Row label={t("App")}>
              <Segmented
                label={t("Connecter une app")}
                value={app}
                options={[
                  ["code", "Claude Code"],
                  ["desktop", "Claude Desktop"],
                ]}
                onChange={setApp}
              />
            </Row>
            <pre className="mcp-snippet">{app === "code" ? code : desktop}</pre>
            <div className="settings-inline">
              <button className="button" onClick={() => copy(app, app === "code" ? code : desktop)}>
                <Copy size={12} /> {copied === app ? t("Copié") : app === "code" ? t("Copier la commande") : t("Copier la configuration")}
              </button>
            </div>
          </Group>
        </>
      )}
    </>
  );
}

/** Panneau « Mises à jour » (`UpdateSettings` en Swift, avec Sparkle) : recherche automatique, recherche à la
 *  demande ; la fenêtre « Mise à jour disponible » montre les nouveautés et installe */
function UpdateSettings() {
  const { t, i18n } = useTranslation();
  const info = useAppStore((s) => s.info);
  const automatic = useSettings((s) => s.checkForUpdates);
  const { status, version, progress, error, failed, lastCheck } = useUpdater();
  const offered = useUpdater(updateOffered);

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
                ? failed === "install"
                  ? t("L'installation a échoué : {{error}}", { error })
                  : t("La recherche a échoué : {{error}}", { error })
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
        <div className="settings-inline">
          {offered ? (
            <button className="button primary" onClick={() => setUpdateDialogOpen(true)}>
              {t("Afficher la mise à jour")}
            </button>
          ) : (
            <button className="button" disabled={status === "checking"} onClick={() => void checkForUpdates("settings")}>
              {t("Rechercher maintenant")}
            </button>
          )}
        </div>
        {lastCheck && (
          <p className="muted settings-hint">
            {t("Dernière recherche : {{time}}", { time: new Date(lastCheck).toLocaleString(i18n.language, { dateStyle: "short", timeStyle: "short" }) })}
          </p>
        )}
      </div>
    </>
  );
}
