// Adresses web (copie de `WebAddress::parse` dans `nuvora-core/src/helpers.rs`, qui a le dernier mot : la page
// s'en sert pour réagir tout de suite, pendant la saisie ou au collage). Toute modification se reporte de l'un à
// l'autre ; `webAddress.test.ts` reprend les cas de `core_tests.rs`.

export interface WebAddress {
  /** Adresse complète, telle qu'elle sera enregistrée (`https://` ajouté si besoin) */
  href: string;
  /** Nom d'hôte (`www.exemple.fr`) */
  host: string;
}

/** `https://exemple.fr`, `exemple.fr/page` ou `www.exemple.fr` → adresse http(s) ; `null` si ce n'en est pas une */
export function parseWebAddress(raw: string): WebAddress | null {
  const text = raw.trim();
  if (!text || /\s/.test(text)) return null;
  if (/^[A-Za-z][A-Za-z0-9+\-.]*:/.test(text)) {
    try {
      const url = new URL(text);
      const scheme = url.protocol.slice(0, -1).toLowerCase();
      if ((scheme !== "http" && scheme !== "https") || !url.hostname) return null;
      return { href: text, host: url.hostname };
    } catch {
      return null;
    }
  }
  // Sans schéma : il faut au moins un nom de domaine avec un point
  const hostPart = text.split("/")[0];
  const colon = hostPart.indexOf(":");
  const name = colon < 0 ? hostPart : hostPart.slice(0, colon);
  const port = colon < 0 ? null : hostPart.slice(colon + 1);
  const validName = /^[A-Za-z0-9.-]+$/.test(name) && name.includes(".") && !name.startsWith(".") && !name.endsWith(".");
  const validPort = port === null || /^[0-9]+$/.test(port);
  if (!validName || !validPort || hostPart.endsWith(".")) return null;
  try {
    const href = `https://${text}`;
    const url = new URL(href);
    return url.hostname ? { href, host: url.hostname } : null;
  } catch {
    return null;
  }
}

/** Nom d'hôte sans « www. », pour l'affichage (l'adresse telle quelle si elle ne se lit pas) */
export function displayHost(url: string | null | undefined): string {
  if (!url) return "";
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** Adresse glissée depuis une autre app : `text/uri-list` (lignes, `#` pour les commentaires), sinon le texte */
export function droppedAddress(uriList: string, text: string): WebAddress | null {
  const first = uriList
    .split(/\r?\n/)
    .map((l) => l.trim())
    .find((l) => l && !l.startsWith("#"));
  return (first ? parseWebAddress(first) : null) ?? parseWebAddress(text);
}
