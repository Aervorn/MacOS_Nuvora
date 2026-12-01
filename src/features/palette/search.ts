// Recherche dans la page, comme `nuvora_core::library::standard_contains` (copie : toute modification se
// reporte dans `library.rs`, et inversement) : sans tenir compte de la casse ni des accents.

/** Texte sans accents, en minuscules (décomposition NFD, puis retrait des diacritiques U+0300 à U+036F) */
export const fold = (text: string) => text.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Le texte contient-il la recherche (`localizedStandardContains`) ? Une recherche vide est toujours trouvée. */
export const standardContains = (text: string, query: string) => fold(text).includes(fold(query));
