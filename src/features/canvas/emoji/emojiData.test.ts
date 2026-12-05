import { describe, expect, it } from "vitest";
import { fold, loadEmojis, searchEmojis } from "./emojiData";

describe("émojis", () => {
  it("cherche sans tenir compte des accents ni des majuscules, le nom d'abord", async () => {
    const list = await loadEmojis("fr");
    expect(list.length).toBeGreaterThan(1500);
    expect(fold("Fusée")).toBe("fusee");
    expect(searchEmojis(list, "FUSEE")[0].emoji).toBe("🚀");
    // Mot-clé (« espace ») et plusieurs mots
    expect(searchEmojis(list, "espace").map((e) => e.emoji)).toContain("🚀");
    expect(searchEmojis(list, "chat qui").every((e) => e.search.includes("chat"))).toBe(true);
    expect(searchEmojis(list, "zzzqqq")).toEqual([]);
  });

  it("écarte les composants et les émojis trop récents pour macOS 26", async () => {
    const list = await loadEmojis("en");
    expect(list.some((e) => (e.group as number) === 2)).toBe(false);
    expect(list.map((e) => e.emoji)).not.toContain("🏻");
    expect(searchEmojis(list, "rocket")[0].emoji).toBe("🚀");
  });
});
