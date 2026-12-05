import type { TimelineCard } from "../../bindings/TimelineCard";

// Vue chronologique (décembre 2026, reprise de Zettly) : filtres et regroupement par jour, sans interface.

export type Period = "all" | "week" | "month" | "year";

export const PERIOD_DAYS: Record<Period, number | null> = { all: null, week: 7, month: 30, year: 365 };

export interface TimelineFilter {
  canvas: string | null;
  period: Period;
  tag: string | null;
}

/** Jour local d'une date (« 2026-12-05 ») : les cartes sont rangées par jour de l'horloge du Mac */
export function dayKey(date: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

export function filterCards(cards: TimelineCard[], filter: TimelineFilter, now = new Date()): TimelineCard[] {
  const days = PERIOD_DAYS[filter.period];
  const since = days === null ? null : now.getTime() - days * 86_400_000;
  const tag = filter.tag?.toLocaleLowerCase();
  return cards.filter(
    (c) =>
      (!filter.canvas || c.canvasID === filter.canvas) &&
      (since === null || new Date(c.createdAt).getTime() >= since) &&
      (!tag || c.tags.some((t) => t.toLocaleLowerCase() === tag)),
  );
}

/** Cartes par jour, dans l'ordre reçu (les plus récentes d'abord) */
export function groupByDay(cards: TimelineCard[]): { day: string; cards: TimelineCard[] }[] {
  const groups: { day: string; cards: TimelineCard[] }[] = [];
  for (const card of cards) {
    const day = dayKey(new Date(card.createdAt));
    const last = groups[groups.length - 1];
    if (last?.day === day) last.cards.push(card);
    else groups.push({ day, cards: [card] });
  }
  return groups;
}

/** Étiquettes présentes, avec leur nombre de cartes, les plus fréquentes d'abord */
export function tagCounts(cards: TimelineCard[]): { name: string; count: number }[] {
  const counts = new Map<string, { name: string; count: number }>();
  for (const card of cards)
    for (const tag of card.tags) {
      const key = tag.toLocaleLowerCase();
      const entry = counts.get(key) ?? { name: tag, count: 0 };
      entry.count += 1;
      counts.set(key, entry);
    }
  return [...counts.values()].sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}
