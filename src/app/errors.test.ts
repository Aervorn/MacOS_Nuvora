import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import i18n from "../i18n";
import en from "../locales/en.json";
import { ERROR_TEMPLATES, errorText, translateError } from "./errors";

const translations = en as Record<string, string>;

function sources(dir: string, extension: RegExp): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? sources(path, extension) : extension.test(name) ? [path] : [];
  });
}

describe("messages d'erreur", () => {
  const before = i18n.language;
  beforeAll(() => i18n.changeLanguage("en"));
  afterAll(() => i18n.changeLanguage(before));

  it("traduit un message fixe et un message à partie variable", () => {
    expect(errorText("canvas introuvable")).toBe("canvas not found");
    expect(translateError("impossible d'ouvrir /Users/moi/a b.pdf")).toBe("/Users/moi/a b.pdf couldn't be opened");
    expect(translateError("copie de a.png impossible : rien n'a été envoyé")).toBe("a.png couldn't be copied: nothing was sent");
    expect(translateError("/x/canvas.json non enregistré : No space left")).toBe("/x/canvas.json not saved: No space left");
  });

  it("laisse tel quel un message inconnu, et le français en français", async () => {
    expect(errorText(new Error("boom"))).toBe("boom");
    await i18n.changeLanguage("fr");
    expect(translateError("impossible d'ouvrir /a")).toBe("impossible d'ouvrir /a");
    await i18n.changeLanguage("en");
  });

  it("a une traduction pour chaque modèle", () => {
    expect(ERROR_TEMPLATES.filter((t) => !translations[t])).toEqual([]);
  });
});

describe("traductions", () => {
  it("chaque texte de l'interface existe en anglais, avec les mêmes variables", () => {
    const missing: string[] = [];
    for (const path of sources("src", /(?<!\.test)\.tsx?$/)) {
      const code = readFileSync(path, "utf8");
      for (const m of code.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) {
        const key = JSON.parse(`"${m[1]}"`) as string;
        if (!translations[key]) missing.push(`${path} : ${key}`);
      }
    }
    expect(missing).toEqual([]);
    const variables = (s: string) => [...s.matchAll(/\{\{\w+\}\}/g)].map((m) => m[0]).sort().join();
    expect(Object.entries(translations).filter(([k, v]) => variables(k) !== variables(v))).toEqual([]);
  });
});
