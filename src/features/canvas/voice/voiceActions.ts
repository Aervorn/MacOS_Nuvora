import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import i18n from "../../../i18n";
import { useAppStore } from "../../../app/store";
import { useSettingsStore } from "../../../app/settings";
import { ipc, type Edited } from "../../../lib/ipc";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import type { Id } from "../../../bindings/Id";
import { setBeforeLeave, setOnActivateVoice, useCanvasStore } from "../canvasStore";
import { indexScene } from "../sceneIndex";
import { togglePlayback } from "./playback";
import { errorText } from "../../../app/errors";

// Notes vocales (étape 7, parties « Notes vocales » de `CanvasStore.swift`) : enregistrement (`VoiceRecorder.tsx`),
// lecture (`playback.ts`), forme d'onde et transcription. La forme d'onde vient de l'audio décodé par la page
// (WebKit lit tout ce que macOS sait lire), ramené à 64 barres par Rust (`SetWaveform`) ; la transcription est
// faite par macOS (`src-tauri/src/transcribe.rs`). Les deux sont posées hors historique.

interface VoiceState {
  /** Notes vocales en cours de transcription */
  transcribing: ReadonlySet<Id>;
  /** Dernière erreur de transcription de chaque note */
  errors: ReadonlyMap<Id, string>;
  /** Fenêtre d'enregistrement ouverte */
  recorderOpen: boolean;
}

export const useVoiceStore = create<VoiceState>(() => ({ transcribing: new Set(), errors: new Map(), recorderOpen: false }));

export const openRecorder = () => {
  if (useCanvasStore.getState().id) useVoiceStore.setState({ recorderOpen: true });
};
export const closeRecorder = () => useVoiceStore.setState({ recorderOpen: false });

/** Termine l'enregistrement en cours et l'ajoute à son canvas (fourni par la fenêtre d'enregistrement) */
let finishRecording: (() => Promise<void>) | null = null;
export const setFinishRecording = (f: (() => Promise<void>) | null) => {
  finishRecording = f;
};

/** Audio terminé, pas encore dans son canvas */
interface Recorded {
  canvas: Id;
  blob: Blob;
  duration: number;
}
/** Gardé tant que Rust ne l'a pas écrit (disque plein…) : un échec ne fait pas perdre la note vocale */
let recordings: Recorded[] = [];
/** Un envoi à la fois : la même note vocale ne peut pas être ajoutée deux fois */
let sending: Promise<void> = Promise.resolve();

/** Ajoute l'enregistrement à son canvas (`addRecording`), au centre de la vue ; en cas d'échec, un bandeau
 *  l'annonce et l'audio est gardé pour le prochain essai */
export function keepRecording(blob: Blob, duration: number): Promise<void> {
  const canvas = useCanvasStore.getState().id;
  if (canvas) recordings.push({ canvas, blob, duration });
  return sendRecordings().catch(report);
}

/** Envoie les enregistrements en attente ; rejette au premier échec */
function sendRecordings(): Promise<void> {
  const run = sending.then(async () => {
    while (recordings.length) {
      const { canvas, blob, duration } = recordings[0];
      const store = useCanvasStore.getState();
      // Canvas supprimé ou bibliothèque remplacée entre-temps : plus d'endroit où l'ajouter
      if (store.id === canvas) {
        await store.endEditing();
        const center = store.nextCenter();
        const result = await invoke<Edited>("canvas_add_recording", new Uint8Array(await blob.arrayBuffer()), {
          headers: { "x-canvas": canvas, "x-duration": String(duration), "x-center-x": String(center.x), "x-center-y": String(center.y) },
        });
        useCanvasStore.getState().receiveEdited(result);
        if (result.outcome.createdItem) enrichNewVoices([result.outcome.createdItem]);
      }
      recordings = recordings.slice(1);
    }
  });
  sending = run.catch(() => undefined);
  return run;
}

// On quitte le canvas pendant un enregistrement (⌘N, ⌘K, MCP) : il y est gardé, et la fenêtre se ferme
setBeforeLeave(async () => {
  // `finish` d'abord : fermer la fenêtre le lancerait aussi, sans qu'on puisse l'attendre
  const saved = finishRecording?.();
  closeRecorder();
  await saved;
  // Une note vocale qui n'a pas pu être écrite est réessayée ; toujours impossible, on reste sur ce canvas
  await sendRecordings();
});
// Réglages ou chronologie affichés à la place du canvas : pas de nouvel enregistrement au retour
useAppStore.subscribe((state, previous) => {
  if ((state.settingsOpen && !previous.settingsOpen) || (state.timelineOpen && !previous.timelineOpen)) closeRecorder();
});

const report = (e: unknown) => useAppStore.setState({ error: errorText(e) });

const itemOf = (id: Id): CanvasItem | undefined => {
  const scene = useCanvasStore.getState().scene;
  return scene ? indexScene(scene).byId.get(id) : undefined;
};

/** Message d'une erreur de transcription : code envoyé par Rust, sinon le message de macOS */
export function transcriptionMessage(code: string): string {
  const t = i18n.t.bind(i18n);
  switch (code) {
    case "denied":
      return t("Nuvora n'a pas accès à la reconnaissance vocale. Autorise-la dans Réglages Système › Confidentialité et sécurité.");
    case "unavailable":
      return t("La reconnaissance vocale n'est pas disponible pour cette langue.");
    case "onDeviceUnsupported":
      return t("La transcription sur le Mac n'est pas disponible pour cette langue. Télécharge-la dans Réglages Système › Clavier › Dictée.");
    case "empty":
      return t("Aucune parole reconnue.");
    default:
      return code;
  }
}

/** Transcrit une note vocale (`transcribe`) ; rien si c'est déjà en cours */
export function transcribe(item: Id) {
  const canvas = useCanvasStore.getState().id;
  const { transcribing, errors } = useVoiceStore.getState();
  if (!canvas || transcribing.has(item) || !itemOf(item)?.asset) return;
  const cleared = new Map(errors);
  cleared.delete(item);
  useVoiceStore.setState({ transcribing: new Set(transcribing).add(item), errors: cleared });
  ipc
    .canvasTranscribe(canvas, item)
    .then((result) => {
      if (result && useCanvasStore.getState().id === canvas) useCanvasStore.getState().receiveEdited(result);
    })
    .catch((e) => useVoiceStore.setState({ errors: new Map(useVoiceStore.getState().errors).set(item, transcriptionMessage(errorText(e))) }))
    .finally(() => {
      const now = new Set(useVoiceStore.getState().transcribing);
      now.delete(item);
      useVoiceStore.setState({ transcribing: now });
    });
}

/** Échantillons envoyés à Rust pour la forme d'onde (Swift : un sur `longueur / 8 000`) */
const WAVEFORM_SAMPLES = 8000;
/** Fréquence de décodage : assez pour une forme d'onde, et 30 minutes ne prennent que quelques dizaines de Mo */
const DECODE_RATE = 8000;
/** Fichier trop gros pour être décodé dans la page : pas de forme d'onde */
const DECODE_LIMIT = 300 * 1024 * 1024;
/** Formes d'onde déjà demandées (canvas et élément) */
const requested = new Set<string>();

/** Forme d'onde (et durée, si elle manque) d'une note vocale, lues sur son fichier (`WaveformReader`, `enrich`) */
export async function readWaveform(item: CanvasItem) {
  const canvas = useCanvasStore.getState().id;
  if (!canvas || !item.asset || item.kind !== "voice") return;
  const key = `${canvas}/${item.id}`;
  if (requested.has(key)) return;
  requested.add(key);
  try {
    const bytes = await ipc.canvasAssetBytes(canvas, item.asset);
    if (bytes.byteLength === 0 || bytes.byteLength > DECODE_LIMIT) return;
    const buffer = await new OfflineAudioContext(1, 1, DECODE_RATE).decodeAudioData(bytes);
    const data = buffer.getChannelData(0);
    const stride = Math.max(1, Math.floor(data.length / WAVEFORM_SAMPLES));
    const samples: number[] = [];
    for (let i = 0; i < data.length; i += stride) samples.push(data[i]);
    const store = useCanvasStore.getState();
    if (store.id !== canvas) return;
    if (item.media?.duration == null && Number.isFinite(buffer.duration))
      await store.edit({ type: "setMedia", id: item.id, duration: buffer.duration, pixelWidth: null, pixelHeight: null });
    if (samples.length) await useCanvasStore.getState().edit({ type: "setWaveform", id: item.id, samples });
  } catch {
    // Audio illisible par WebKit : la carte garde une forme d'onde neutre
  }
}

/** Nouvelles notes vocales (enregistrées ou importées) : forme d'onde, puis transcription si les réglages le veulent */
export function enrichNewVoices(ids: Iterable<Id>) {
  const automatic = useSettingsStore.getState().settings?.autoTranscribe ?? true;
  for (const id of ids) {
    const item = itemOf(id);
    if (item?.kind !== "voice") continue;
    void readWaveform(item);
    if (automatic) transcribe(id);
  }
}

/** « Créer une note avec la transcription » : à droite de la note vocale */
export function noteFromTranscript(id: Id) {
  const item = itemOf(id);
  if (!item?.transcript) return;
  const [[x, y], [width, height]] = item.frame;
  void useCanvasStore.getState().addNote({ x: x + width + 150, y: y + height / 2 }, "card", item.transcript);
}

export function copyTranscript(id: Id) {
  const text = itemOf(id)?.transcript;
  if (text) void navigator.clipboard.writeText(text).catch(report);
}

/** Double-clic sur une note vocale (`activate` en Swift) : lire ou mettre en pause */
setOnActivateVoice((id) => togglePlayback(id));
