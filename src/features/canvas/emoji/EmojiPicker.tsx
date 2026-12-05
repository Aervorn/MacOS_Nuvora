import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { EMOJI_GROUPS, loadEmojis, searchEmojis, type EmojiEntry, type EmojiGroup } from "./emojiData";
import { chooseEmoji, closeEmojiPicker, useEmojiStore } from "./emojiActions";

// Sélecteur d'émojis (décembre 2026) : recherche par nom ou mot-clé, récents, puis les catégories. Entrée
// choisit le premier résultat, Échap ferme.

/** Émoji qui représente chaque catégorie dans la barre d'onglets */
const GROUP_ICONS: Record<EmojiGroup, string> = { 0: "😀", 1: "👋", 3: "🐻", 4: "🍔", 5: "🚀", 6: "⚽", 7: "💡", 8: "❤️", 9: "🏳️" };

function groupLabel(t: TFunction, group: EmojiGroup): string {
  const labels: Record<EmojiGroup, string> = {
    0: t("Smileys et émotions"),
    1: t("Personnes"),
    3: t("Animaux et nature"),
    4: t("Nourriture et boissons"),
    5: t("Voyages et lieux"),
    6: t("Activités"),
    7: t("Objets"),
    8: t("Symboles"),
    9: t("Drapeaux"),
  };
  return labels[group];
}

export function EmojiPicker() {
  const { t, i18n } = useTranslation();
  const picker = useEmojiStore((s) => s.picker);
  const recent = useEmojiStore((s) => s.recent);
  const [list, setList] = useState<EmojiEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [hovered, setHovered] = useState<EmojiEntry | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const grid = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!picker) return;
    setQuery("");
    setHovered(null);
    let live = true;
    void loadEmojis(i18n.language).then((l) => live && setList(l));
    setTimeout(() => input.current?.focus(), 60);
    return () => {
      live = false;
    };
  }, [picker, i18n.language]);

  const results = useMemo(() => (list && query.trim() ? searchEmojis(list, query) : null), [list, query]);
  const byEmoji = useMemo(() => new Map(list?.map((e) => [e.emoji, e]) ?? []), [list]);
  const sections = useMemo(
    () => EMOJI_GROUPS.map((group) => ({ group, emojis: list?.filter((e) => e.group === group) ?? [] })),
    [list],
  );

  if (!picker) return null;

  const cell = (entry: EmojiEntry | { emoji: string; label: string }, key: string) => (
    <button
      key={key}
      type="button"
      className="emoji-cell"
      title={entry.label}
      onClick={() => chooseEmoji(entry.emoji)}
      onMouseEnter={() => setHovered("group" in entry ? entry : null)}
    >
      {entry.emoji}
    </button>
  );

  const jump = (group: EmojiGroup) => {
    setQuery("");
    requestAnimationFrame(() => {
      const section = grid.current?.querySelector(`[data-group="${group}"]`) as HTMLElement | null;
      if (section && grid.current) grid.current.scrollTop = section.offsetTop - grid.current.offsetTop;
    });
  };

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && closeEmojiPicker()}>
      <div
        className="dialog emoji-picker"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            closeEmojiPicker();
          } else if (e.key === "Enter" && results?.length) {
            e.preventDefault();
            chooseEmoji(results[0].emoji);
          }
        }}
      >
        <h3>{picker.mode === "add" ? t("Ajouter un émoji") : t("Changer l'émoji")}</h3>
        <input
          ref={input}
          value={query}
          placeholder={t("Rechercher un émoji")}
          spellCheck={false}
          autoCorrect="off"
          onChange={(e) => setQuery(e.target.value)}
        />
        {!results && (
          <div className="emoji-tabs">
            {EMOJI_GROUPS.map((group) => (
              <button key={group} type="button" title={groupLabel(t, group)} onClick={() => jump(group)}>
                {GROUP_ICONS[group]}
              </button>
            ))}
          </div>
        )}
        <div ref={grid} className="emoji-grid" data-scrollable>
          {!list ? (
            <p className="emoji-empty">{t("Chargement…")}</p>
          ) : results ? (
            results.length ? (
              <div className="emoji-cells">{results.map((e) => cell(e, e.emoji))}</div>
            ) : (
              <p className="emoji-empty">{t("Aucun émoji trouvé")}</p>
            )
          ) : (
            <>
              {recent.length > 0 && (
                <section>
                  <h4>{t("Récents")}</h4>
                  <div className="emoji-cells">{recent.map((e) => cell(byEmoji.get(e) ?? { emoji: e, label: e }, `recent-${e}`))}</div>
                </section>
              )}
              {sections.map(({ group, emojis }) => (
                <section key={group} data-group={group}>
                  <h4>{groupLabel(t, group)}</h4>
                  <div className="emoji-cells">{emojis.map((e) => cell(e, e.emoji))}</div>
                </section>
              ))}
            </>
          )}
        </div>
        <p className="emoji-hint">
          {hovered ? (
            <>
              <span className="emoji-hint-glyph">{hovered.emoji}</span> {hovered.label}
            </>
          ) : (
            t("Entrée choisit le premier résultat")
          )}
        </p>
      </div>
    </div>
  );
}
