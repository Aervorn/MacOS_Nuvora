import { describe, expect, it } from "vitest";
import { parseInline, plainText } from "./inline";

describe("mise en forme dans une ligne", () => {
  it("gras, italique, code, barré", () => {
    expect(parseInline("un **gras** et *penché*")).toEqual([
      { type: "text", text: "un " },
      { type: "strong", children: [{ type: "text", text: "gras" }] },
      { type: "text", text: " et " },
      { type: "em", children: [{ type: "text", text: "penché" }] },
    ]);
    expect(parseInline("`a **b**` ~~c~~")).toEqual([
      { type: "code", text: "a **b**" },
      { type: "text", text: " " },
      { type: "strike", children: [{ type: "text", text: "c" }] },
    ]);
  });

  it("imbrication et liens", () => {
    expect(parseInline("**gras *et penché***")).toEqual([
      {
        type: "strong",
        children: [
          { type: "text", text: "gras " },
          { type: "em", children: [{ type: "text", text: "et penché" }] },
        ],
      },
    ]);
    expect(parseInline("voir [le **site**](https://exemple.fr)")).toEqual([
      { type: "text", text: "voir " },
      {
        type: "link",
        href: "https://exemple.fr",
        children: [
          { type: "text", text: "le " },
          { type: "strong", children: [{ type: "text", text: "site" }] },
        ],
      },
    ]);
  });

  it("ce qui n'est pas une marque reste du texte", () => {
    expect(plainText(parseInline("2 * 3 * 4"))).toBe("2 * 3 * 4");
    expect(parseInline("nom_de_fichier.txt")).toEqual([{ type: "text", text: "nom_de_fichier.txt" }]);
    expect(parseInline("**pas fermé")).toEqual([{ type: "text", text: "**pas fermé" }]);
    expect(parseInline("\\*pas penché\\*")).toEqual([{ type: "text", text: "*pas penché*" }]);
    expect(parseInline("[lien sans adresse]()")).toEqual([{ type: "text", text: "[lien sans adresse]()" }]);
  });
});
