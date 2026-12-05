import { describe, expect, it } from "vitest";
import type { TimelineCard } from "../../bindings/TimelineCard";
import { filterCards, groupByDay, tagCounts } from "./timeline";

const card = (id: string, createdAt: string, tags: string[] = [], canvasID = "A"): TimelineCard => ({
  canvasID,
  id,
  kind: "note",
  title: id,
  excerpt: "",
  tags,
  color: "plain",
  createdAt,
  image: null,
});

describe("chronologie", () => {
  const cards = [
    card("c3", "2026-12-05T15:00:00Z", ["Projet"]),
    card("c2", "2026-12-05T08:00:00Z", [], "B"),
    card("c1", "2026-10-01T10:00:00Z", ["projet", "lu"]),
  ];
  const now = new Date("2026-12-05T18:00:00Z");

  it("filtre par canvas, période et étiquette (sans tenir compte des majuscules)", () => {
    expect(filterCards(cards, { canvas: "B", period: "all", tag: null }, now).map((c) => c.id)).toEqual(["c2"]);
    expect(filterCards(cards, { canvas: null, period: "month", tag: null }, now).map((c) => c.id)).toEqual(["c3", "c2"]);
    expect(filterCards(cards, { canvas: null, period: "all", tag: "PROJET" }, now).map((c) => c.id)).toEqual(["c3", "c1"]);
  });

  it("regroupe par jour et compte les étiquettes", () => {
    expect(groupByDay(cards).map((g) => g.cards.length)).toEqual([2, 1]);
    expect(tagCounts(cards)).toEqual([
      { name: "Projet", count: 2 },
      { name: "lu", count: 1 },
    ]);
  });
});
