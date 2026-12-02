import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: vi.fn() }));

const { SHORTCUTS, combo } = await import("./menu");

/** « CmdOrCtrl+Shift+] » (menu.rs) → « cmd+shift+] » (lu au clavier) */
const fromRust = (accelerator: string) =>
  accelerator
    .replace("CmdOrCtrl", "cmd")
    .split("+")
    .map((part) => part.toLowerCase())
    .join("+");

describe("menus", () => {
  it("la page et menu.rs ont les mêmes raccourcis", () => {
    const rust = readFileSync(new URL("../../src-tauri/src/menu.rs", import.meta.url), "utf8");
    const items = [...rust.matchAll(/\("([a-z-]+)", Some\("([^"]+)"\)/g)].map((m) => [m[1], fromRust(m[2])]);
    expect(items.length).toBeGreaterThan(20);
    expect(Object.fromEntries(items)).toEqual(SHORTCUTS);
  });

  it("lit les raccourcis par touche physique", () => {
    const key = (code: string, key: string, mods: Partial<KeyboardEvent> = {}) =>
      combo({ metaKey: true, shiftKey: false, altKey: false, ctrlKey: false, code, key, ...mods } as KeyboardEvent);
    expect(key("Digit1", "¡", { altKey: true })).toBe("cmd+alt+1");
    expect(key("KeyN", "N", { shiftKey: true })).toBe("cmd+shift+n");
    expect(key("BracketRight", "}", { shiftKey: true })).toBe("cmd+shift+]");
    expect(key("Equal", "+", { shiftKey: true })).toBe("cmd+=");
    expect(combo({ metaKey: false, code: "KeyA", key: "a" } as KeyboardEvent)).toBeNull();
  });
});
