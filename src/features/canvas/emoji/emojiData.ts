// Liste des émojis du sélecteur (décembre 2026), tirée d'emojibase-data (licence MIT) : nom et mots-clés dans
// la langue de l'interface. Chargée à la première ouverture du sélecteur seulement (fichier séparé de ~800 Ko).
// Seuls les émojis qu'affiche macOS 26 (Emoji 16 et avant) sont gardés ; pas de variantes de couleur de peau.

/** Groupes d'emojibase (`group`), dans l'ordre d'affichage ; le 2 (« composants ») est écarté */
export const EMOJI_GROUPS = [0, 1, 3, 4, 5, 6, 7, 8, 9] as const;
export type EmojiGroup = (typeof EMOJI_GROUPS)[number];

/** Dernière version d'Emoji affichée par macOS 26 */
const MAX_EMOJI_VERSION = 16;

export interface EmojiEntry {
  emoji: string;
  label: string;
  group: EmojiGroup;
  /** Nom et mots-clés, sans accents ni majuscules, pour la recherche */
  search: string;
}

interface RawEmoji {
  emoji: string;
  label: string;
  group?: number;
  order?: number;
  tags?: string[];
  version: number;
}

/** « Fusée » → « fusee » : la recherche ignore les accents et les majuscules */
export const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();

export function prepare(raw: RawEmoji[]): EmojiEntry[] {
  return raw
    .filter((e) => e.group !== undefined && e.group !== 2 && e.version <= MAX_EMOJI_VERSION)
    .sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
    .map((e) => ({
      emoji: e.emoji,
      label: e.label,
      group: e.group as EmojiGroup,
      search: fold([e.label, ...(e.tags ?? [])].join(" ")),
    }));
}

/** Émojis dont le nom ou un mot-clé commence par chaque mot cherché ; ceux dont le nom commence par la
    recherche d'abord */
export function searchEmojis(list: EmojiEntry[], query: string): EmojiEntry[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return list;
  const found = list.filter((e) => words.every((w) => e.search.includes(` ${w}`) || e.search.startsWith(w)));
  const first = fold(words.join(" "));
  return [...found.filter((e) => fold(e.label).startsWith(first)), ...found.filter((e) => !fold(e.label).startsWith(first))];
}

const loaded = new Map<string, Promise<EmojiEntry[]>>();

/** Liste dans la langue donnée (« fr » ou « en ») */
export function loadEmojis(language: string): Promise<EmojiEntry[]> {
  const lang = language.startsWith("fr") ? "fr" : "en";
  let list = loaded.get(lang);
  if (!list) {
    const data = lang === "fr" ? import("emojibase-data/fr/data.json") : import("emojibase-data/en/data.json");
    list = data.then((m) => prepare(m.default as unknown as RawEmoji[]));
    loaded.set(lang, list);
  }
  return list;
}
