import { describe, expect, it } from "vitest";
import { standardContains } from "./search";

describe("recherche de la palette", () => {
  it("ignore la casse et les accents, comme Rust", () => {
    expect(standardContains("Rénovation de la CUISINE", "renov")).toBe(true);
    expect(standardContains("Plan de travail en chêne", "CHENE")).toBe(true);
    expect(standardContains("Vacances", "été")).toBe(false);
    expect(standardContains("Vacances", "")).toBe(true);
  });
});
