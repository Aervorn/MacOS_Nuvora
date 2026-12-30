import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CanvasItem } from "../bindings/CanvasItem";
import type { OpenedSession } from "../bindings/OpenedSession";

// Relance après une mise à jour : rien ne doit être perdu si le canvas ouvert ne s'enregistre pas du premier coup.
// Rust est remplacé par une mémoire (`memory`) et un disque (`disk`) ; le vrai canvasStore, le vrai code des notes
// vocales et la vraie logique d'aervorn-ui tournent.

const rust = vi.hoisted(() => ({
  memory: "",
  voices: 0,
  disk: { text: "", voices: 0 },
  full: false,
  /** Retient l'enregistrement suivant, pour simuler un disque lent */
  gate: null as Promise<void> | null,
  downloads: 0,
  relaunch: vi.fn(async () => undefined),
}));

const FULL = "/x/canvas.json non enregistré : No space left on device (os error 28)";
const NOTE = "NOTE";
const item = (text: string) => ({ id: NOTE, kind: "note", text, frame: [[0, 0], [240, 160]] }) as unknown as CanvasItem;
const scene = () => ({ containers: [], items: [item(rust.memory)], connections: [], collapsed: [], bounds: null, cardCount: 1, containerCount: 0, notes: {} });
const edited = () => ({
  scene: scene(),
  outcome: { changed: true, selectedLink: null, createdItem: null, select: null },
  history: { undo: null, redo: null },
  undone: null,
});

vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: vi.fn(),
  invoke: vi.fn(async (command: string, args: { edit?: { type: string; text?: string } }) => {
    if (command === "canvas_edit") {
      if (args.edit?.type === "setText") rust.memory = args.edit.text ?? "";
      return edited();
    }
    if (command === "canvas_add_recording") {
      if (rust.full) throw FULL;
      rust.voices += 1;
      return edited();
    }
    if (command === "canvas_save") {
      const { gate, full } = rust;
      const written = { text: rust.memory, voices: rust.voices };
      rust.gate = null;
      await gate;
      if (full) throw FULL;
      rust.disk = written;
      return {};
    }
    return null;
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setTheme: async () => undefined }) }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.5.3", getIdentifier: async () => "io.github.aervorn.nuvora" }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: rust.relaunch }));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: async () => ({ version: "0.6.0", body: "", close: async () => undefined, downloadAndInstall: async () => void (rust.downloads += 1) }),
}));
vi.stubEnv("DEV", false);

const { saveBeforeRelaunch, updater } = await import("./updater");
const { useCanvasStore } = await import("../features/canvas/canvasStore");
const { keepRecording, setFinishRecording } = await import("../features/canvas/voice/voiceActions");
const { default: i18n } = await import("../i18n");

const canvas = useCanvasStore.getState;
const type = (text: string) => {
  canvas().beginEditing(NOTE);
  canvas().setDraft(text);
};

beforeEach(async () => {
  canvas().clear();
  Object.assign(rust, { memory: "avant", voices: 0, disk: { text: "avant", voices: 0 }, full: false, gate: null });
  rust.relaunch.mockClear();
  setFinishRecording(null);
  canvas().open({ entry: { id: "CANVAS" }, scene: scene(), viewport: { offsetX: 0, offsetY: 0, zoom: 1 } } as unknown as OpenedSession);
  await i18n.changeLanguage("fr");
});

describe("avant la relance", () => {
  it("termine la saisie en cours et l'enregistre", async () => {
    type("écrit pendant le téléchargement");
    await saveBeforeRelaunch();
    expect(rust.disk.text).toBe("écrit pendant le téléchargement");
    expect(canvas().editing).toBeNull();
  });

  it("garde la note vocale en cours", async () => {
    setFinishRecording(() => keepRecording(new Blob(["audio"]), 2));
    await saveBeforeRelaunch();
    expect(rust.disk.voices).toBe(1);
  });

  it("attend un enregistrement déjà parti, et remarque son échec", async () => {
    type("en route");
    await canvas().endEditing();
    let release = () => {};
    rust.gate = new Promise((r) => (release = r));
    rust.full = true;
    const first = canvas().flush();
    await new Promise((r) => setTimeout(r));
    let done = false;
    const leaving = saveBeforeRelaunch().catch((e: Error) => e).finally(() => (done = true));
    await new Promise((r) => setTimeout(r, 5));
    expect(done).toBe(false);
    release();
    await first;
    expect(await leaving).toBeInstanceOf(Error);
  });

  it("explique l'échec en français et en anglais", async () => {
    rust.full = true;
    type("a");
    await expect(saveBeforeRelaunch()).rejects.toThrow(/^le canvas ouvert n'a pas pu être enregistré \(.*No space left/);
    await i18n.changeLanguage("en");
    await expect(saveBeforeRelaunch()).rejects.toThrow(/^the open canvas couldn't be saved \(\/x\/canvas\.json not saved: No space left/);
  });
});

describe("relance annulée, puis refaite", () => {
  it("le deuxième essai enregistre tout, sans retélécharger", async () => {
    await updater.check("auto");
    type("première modification");
    setFinishRecording(() => {
      setFinishRecording(null);
      return keepRecording(new Blob(["audio"]), 2);
    });
    rust.full = true;
    await updater.install();
    expect(rust.relaunch).not.toHaveBeenCalled();
    expect(updater.getState()).toMatchObject({ installed: true, phase: "idle" });
    expect(rust.disk).toEqual({ text: "avant", voices: 0 });
    // Toujours là, dans l'app
    expect(rust.memory).toBe("première modification");

    // Toujours impossible : toujours pas de relance
    await updater.install();
    expect(rust.relaunch).not.toHaveBeenCalled();

    // Encore une modification, puis le disque se libère
    type("deuxième modification");
    rust.full = false;
    rust.relaunch.mockImplementationOnce(async () => {
      // Au moment de relancer, tout est déjà sur le disque ; la note vocale n'y est qu'une fois
      expect(rust.disk).toEqual({ text: "deuxième modification", voices: 1 });
    });
    await updater.install();
    expect(rust.relaunch).toHaveBeenCalledTimes(1);
    expect(rust.disk).toEqual({ text: "deuxième modification", voices: 1 });
    expect(rust.downloads).toBe(1);
  });

  it("sans rien toucher entre les deux, le deuxième essai enregistre quand même", async () => {
    type("seule modification");
    rust.full = true;
    await expect(saveBeforeRelaunch()).rejects.toThrow("No space left");
    rust.full = false;
    await saveBeforeRelaunch();
    expect(rust.disk.text).toBe("seule modification");
  });

  it("une note vocale seule, pas écrite, suffit à annuler la relance", async () => {
    rust.full = true;
    setFinishRecording(() => {
      setFinishRecording(null);
      return keepRecording(new Blob(["audio"]), 2);
    });
    const failed = saveBeforeRelaunch();
    await expect(failed).rejects.toThrow("No space left");
    rust.full = false;
    await saveBeforeRelaunch();
    expect(rust.disk.voices).toBe(1);
  });
});
