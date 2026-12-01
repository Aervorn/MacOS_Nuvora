// Mise en forme dans une ligne d'une note : **gras**, *italique*, `code`, ~~barré~~, [liens](https://…).
// Le découpage en blocs (titres, listes, tâches…) est fait par Rust (`NoteMarkdown::blocks`) ; ce qui reste
// dans une ligne était confié en Swift à `AttributedString(markdown:, .inlineOnlyPreservingWhitespace)`.
// Ce lecteur en reprend l'essentiel ; ce qu'il ne reconnaît pas reste du texte.

export type Inline =
  | { type: "text"; text: string }
  | { type: "code"; text: string }
  | { type: "strong"; children: Inline[] }
  | { type: "em"; children: Inline[] }
  | { type: "strike"; children: Inline[] }
  | { type: "link"; href: string; children: Inline[] };

/** Marques qui entourent du texte, de la plus longue à la plus courte */
const PAIRS: { marker: string; type: "strong" | "em" | "strike" }[] = [
  { marker: "**", type: "strong" },
  { marker: "__", type: "strong" },
  { marker: "~~", type: "strike" },
  { marker: "*", type: "em" },
  { marker: "_", type: "em" },
];

/** Un `_` au milieu d'un mot (nom_de_fichier) n'est pas de l'italique */
const isWordChar = (c: string | undefined) => !!c && /[\p{L}\p{N}]/u.test(c);

export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let buffer = "";
  const flush = () => {
    if (buffer) out.push({ type: "text", text: buffer });
    buffer = "";
  };

  let i = 0;
  while (i < text.length) {
    const c = text[i];

    // Caractère échappé : \* reste une étoile
    if (c === "\\" && i + 1 < text.length && /[\\`*_~[\]()]/.test(text[i + 1])) {
      buffer += text[i + 1];
      i += 2;
      continue;
    }

    // `code` : rien n'est interprété dedans
    if (c === "`") {
      const end = text.indexOf("`", i + 1);
      if (end > i + 1) {
        flush();
        out.push({ type: "code", text: text.slice(i + 1, end) });
        i = end + 1;
        continue;
      }
    }

    // [texte](adresse)
    if (c === "[") {
      const close = findClosingBracket(text, i);
      if (close > 0 && text[close + 1] === "(") {
        const end = text.indexOf(")", close + 2);
        if (end > close + 1) {
          const href = text.slice(close + 2, end).trim();
          if (href) {
            flush();
            out.push({ type: "link", href, children: parseInline(text.slice(i + 1, close)) });
            i = end + 1;
            continue;
          }
        }
      }
    }

    // Gras, italique, barré
    const pair = PAIRS.find((p) => text.startsWith(p.marker, i));
    if (pair) {
      const m = pair.marker;
      const opensWord = !/\s/.test(text[i + m.length] ?? " ");
      const inWord = m[0] === "_" && isWordChar(text[i - 1]);
      if (opensWord && !inWord) {
        const end = findClosing(text, i + m.length, m);
        if (end > i + m.length) {
          flush();
          out.push({ type: pair.type, children: parseInline(text.slice(i + m.length, end)) });
          i = end + m.length;
          continue;
        }
      }
    }

    buffer += c;
    i += 1;
  }
  flush();
  return out;
}

/** Marque fermante : précédée d'autre chose qu'une espace, et pas au milieu d'un mot pour `_` */
function findClosing(text: string, from: number, marker: string): number {
  let i = text.indexOf(marker, from);
  while (i >= 0) {
    const before = text[i - 1];
    const after = text[i + marker.length];
    const doubled = marker.length === 1 && (text[i + 1] === marker || before === marker);
    const okUnderscore = marker[0] !== "_" || !isWordChar(after);
    if (before && !/\s/.test(before) && !doubled && okUnderscore) {
      // Suite de marques collées (« *** ») : la marque double se ferme sur les dernières
      if (marker.length > 1) while (text[i + marker.length] === marker[0]) i++;
      return i;
    }
    i = text.indexOf(marker, i + marker.length);
  }
  return -1;
}

/** Crochet fermant correspondant (les crochets peuvent s'imbriquer) */
function findClosingBracket(text: string, open: number): number {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "\\") {
      i++;
      continue;
    }
    if (text[i] === "[") depth++;
    else if (text[i] === "]" && --depth === 0) return i;
  }
  return -1;
}

/** Texte brut, sans les marques (titres, recherche) */
export function plainText(nodes: Inline[]): string {
  return nodes.map((n) => (n.type === "text" || n.type === "code" ? n.text : plainText(n.children))).join("");
}
