import { errorText as rawText } from "aervorn-ui";
import i18n from "../i18n";

// Messages d'erreur dans la langue de l'interface. Rust les écrit en français (la langue source) ; comme les
// autres textes, ils servent de clés dans `locales/en.json`. Ceux qui ont une partie variable (chemin, détail de
// macOS) sont reconnus par leur modèle. Un message inconnu s'affiche tel quel.
// Nouveau message d'erreur montré à l'utilisateur : l'ajouter à `en.json`, et ici s'il a une partie variable.

/** Du plus précis au plus général : le premier qui correspond est pris */
export const ERROR_TEMPLATES = [
  "la copie de sécurité de la bibliothèque a échoué, Nuvora ne l'ouvre pas : {{detail}}",
  "library.json illisible et impossible à mettre de côté : {{detail}}",
  "Ce canvas ne peut pas être ouvert : {{detail}}",
  "lecture du canvas impossible : {{detail}}",
  "canvas illisible : {{detail}}",
  "copie de {{name}} impossible : rien n'a été envoyé",
  "copie de {{name}} impossible : {{detail}}",
  "écriture impossible : {{detail}}",
  "conversion en PNG impossible : {{detail}}",
  "impossible d'ouvrir {{path}}",
  "impossible d'afficher {{path}}",
  "le port {{port}} n'est pas libre : {{detail}}",
  "déjà utilisé par macOS ou une autre app ({{detail}})",
  "« {{name}} » : choisis une image PNG, JPEG, GIF, WebP, HEIC ou SVG.",
  "{{path}} : mise à la corbeille impossible : {{detail}}",
  "{{path}} non enregistré : {{detail}}",
  "{{path}} est un dossier",
  "{{path}} existe déjà",
];

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

const PATTERNS = ERROR_TEMPLATES.map((template) => ({
  template,
  pattern: new RegExp(
    `^${template
      .split(/(\{\{\w+\}\})/)
      .map((part) => (part.startsWith("{{") ? `(?<${part.slice(2, -2)}>.+)` : escape(part)))
      .join("")}$`,
    "s",
  ),
}));

/** Un message de Rust dans la langue de l'interface */
export function translateError(message: string): string {
  if (i18n.exists(message)) return i18n.t(message);
  for (const { template, pattern } of PATTERNS) {
    const values = pattern.exec(message)?.groups;
    if (values) return i18n.t(template, values);
  }
  return message;
}

/** Texte d'une erreur, traduit (à la place de `errorText` d'aervorn-ui) */
export const errorText = (error: unknown): string => translateError(rawText(error));

/** Erreur du plugin de mise à jour (messages en anglais, techniques) */
export function updateErrorText(error: unknown): string {
  const message = rawText(error);
  if (/signature|minisign/i.test(message)) return i18n.t("la signature de la mise à jour n'est pas valide.");
  if (/fetch|request|network|dns|connect|timed? ?out|status|release json|url/i.test(message))
    return i18n.t("le serveur n'a pas répondu correctement. Vérifie ta connexion.");
  return message;
}
