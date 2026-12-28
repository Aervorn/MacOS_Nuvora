import { describe, expect, it } from "vitest";
import i18n from "../../i18n";
import { displayShortcut, shortcutFromEvent } from "./shortcut";

const key = (code: string, mods: Partial<KeyboardEvent> = {}) =>
  shortcutFromEvent({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });

describe("raccourcis de capture", () => {
  it("lit la touche physique et les modificateurs", () => {
    expect(key("KeyN", { ctrlKey: true, altKey: true, metaKey: true })).toBe("control+alt+super+KeyN");
    expect(key("Digit1", { metaKey: true, shiftKey: true })).toBe("shift+super+Digit1");
    expect(key("KeyN")).toBeNull();
    expect(key("MetaLeft", { metaKey: true })).toBeNull();
  });

  it("s'affiche comme dans les menus de macOS", async () => {
    await i18n.changeLanguage("fr");
    expect(displayShortcut("control+alt+super+KeyN")).toBe("⌃⌥⌘N");
    expect(displayShortcut("shift+super+Space")).toBe("⇧⌘Espace");
    await i18n.changeLanguage("en");
    expect(displayShortcut("shift+super+Space")).toBe("⇧⌘Space");
    expect(displayShortcut("")).toBe("");
  });
});
