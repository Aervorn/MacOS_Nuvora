import { describe, expect, it } from "vitest";
import type { LibraryIndex } from "../../bindings/LibraryIndex";
import { canDrop, canMoveFolder, canvasCountInTree, folderPath, moveDestinations } from "./libraryTree";

const canvas = (id: string, folderID?: string) => ({ id, name: id, folderID, createdAt: "", modifiedAt: "" });
const folder = (id: string, parentID?: string) => ({ id, name: id, parentID, isExpanded: true });

// Projets ⊃ Maison ⊃ Cuisine ; Vacances à part
const index = {
  folders: [folder("Projets"), folder("Maison", "Projets"), folder("Cuisine", "Maison"), folder("Vacances")],
  canvases: [canvas("a", "Projets"), canvas("b", "Maison"), canvas("c", "Cuisine"), canvas("d")],
} as unknown as LibraryIndex;

describe("arbre de la bibliothèque", () => {
  it("compte les canvas d'un dossier et de ses sous-dossiers", () => {
    expect(canvasCountInTree(index, "Projets")).toBe(3);
    expect(canvasCountInTree(index, "Cuisine")).toBe(1);
    expect(canvasCountInTree(index, "Vacances")).toBe(0);
  });

  it("écrit le chemin d'un dossier", () => {
    expect(folderPath(index, "Cuisine")).toBe("Projets › Maison › Cuisine");
    expect(folderPath(index, null)).toBe("");
  });

  it("refuse de ranger un dossier dans lui-même ou ses sous-dossiers", () => {
    expect(canMoveFolder(index, "Projets", "Cuisine")).toBe(false);
    expect(canMoveFolder(index, "Projets", "Projets")).toBe(false);
    expect(canMoveFolder(index, "Cuisine", "Vacances")).toBe(true);
    expect(canMoveFolder(index, "Cuisine", null)).toBe(true);
  });

  it("ignore un dépôt là où l'élément se trouve déjà", () => {
    expect(canDrop(index, { kind: "canvas", id: "b" }, "Maison")).toBe(false);
    expect(canDrop(index, { kind: "canvas", id: "b" }, null)).toBe(true);
    expect(canDrop(index, { kind: "canvas", id: "d" }, null)).toBe(false);
    expect(canDrop(index, { kind: "folder", id: "Maison" }, "Projets")).toBe(false);
    expect(canDrop(index, { kind: "folder", id: "Maison" }, "Cuisine")).toBe(false);
    expect(canDrop(index, { kind: "folder", id: "Maison" }, "Vacances")).toBe(true);
  });

  it("propose les destinations possibles, triées par chemin", () => {
    expect(moveDestinations(index, { kind: "folder", id: "Maison" }).map((d) => d.title)).toEqual(["Projets", "Vacances"]);
    expect(moveDestinations(index, { kind: "canvas", id: "a" })).toHaveLength(4);
  });
});
