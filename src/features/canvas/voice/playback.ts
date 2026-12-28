import { create } from "zustand";
import { useAppStore } from "../../../app/store";
import type { Id } from "../../../bindings/Id";
import { useCanvasStore } from "../canvasStore";
import { assetUrl } from "../media/mediaActions";
import { indexScene } from "../sceneIndex";
import { errorText } from "../../../app/errors";

// Lecture des notes vocales (`AudioPlayback` en Swift) : une seule à la fois, dans la page (`<audio>` sur le
// fichier du canvas). L'avancement est suivi à chaque image tant que la lecture dure.

interface PlaybackState {
  currentId: Id | null;
  playing: boolean;
  /** Secondes déjà lues */
  currentTime: number;
  /** Avancement entre 0 et 1 */
  progress: number;
}

const IDLE = { currentId: null, playing: false, currentTime: 0, progress: 0 };
export const usePlayback = create<PlaybackState>(() => IDLE);

let audio: HTMLAudioElement | null = null;
/** Durée connue par le canvas, si le fichier n'en donne pas (enregistrements de WebKit) */
let knownDuration = 0;
let frame = 0;

const report = (e: unknown) => useAppStore.setState({ error: errorText(e) });

const itemOf = (id: Id) => {
  const scene = useCanvasStore.getState().scene;
  return scene ? indexScene(scene).byId.get(id) : undefined;
};

function duration(): number {
  const d = audio?.duration ?? 0;
  return Number.isFinite(d) && d > 0 ? d : knownDuration;
}

function tick() {
  if (!audio) return;
  const total = duration();
  usePlayback.setState({ currentTime: audio.currentTime, progress: total > 0 ? Math.min(1, audio.currentTime / total) : 0 });
  if (!audio.paused) frame = requestAnimationFrame(tick);
}

function resume() {
  const current = audio;
  if (!current) return;
  current
    .play()
    .then(() => {
      if (audio !== current) return;
      usePlayback.setState({ playing: true });
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(tick);
    })
    .catch(report);
}

function pause() {
  audio?.pause();
  cancelAnimationFrame(frame);
  usePlayback.setState({ playing: false });
}

function play(id: Id, fraction: number) {
  const item = itemOf(id);
  const url = assetUrl(item?.asset);
  if (!url) return;
  stopPlayback();
  const element = new Audio(url);
  audio = element;
  knownDuration = item?.media?.duration ?? 0;
  // Fin de la lecture : on revient au début (la note reste la note en cours)
  element.onended = () => {
    cancelAnimationFrame(frame);
    usePlayback.setState({ playing: false, progress: 0, currentTime: 0 });
  };
  usePlayback.setState({ currentId: id, playing: false, currentTime: 0, progress: fraction });
  if (fraction > 0) {
    element.addEventListener(
      "loadedmetadata",
      () => {
        element.currentTime = duration() * fraction;
        resume();
      },
      { once: true },
    );
    element.load();
  } else resume();
}

/** Lire ou mettre en pause (bouton de la carte, double-clic, menu) */
export function togglePlayback(id: Id) {
  if (usePlayback.getState().currentId === id && audio) {
    if (audio.paused) resume();
    else pause();
    return;
  }
  play(id, 0);
}

/** Clic sur la forme d'onde : lecture à partir de cet endroit (entre 0 et 1) */
export function seekPlayback(id: Id, fraction: number) {
  const f = Math.min(Math.max(fraction, 0), 1);
  if (usePlayback.getState().currentId === id && audio && duration() > 0) {
    audio.currentTime = duration() * f;
    if (audio.paused) resume();
    tick();
  } else play(id, f);
}

export function stopPlayback() {
  cancelAnimationFrame(frame);
  if (audio) {
    audio.onended = null;
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  }
  audio = null;
  knownDuration = 0;
  if (usePlayback.getState().currentId) usePlayback.setState(IDLE);
}

// Une note supprimée, ou un autre canvas ouvert : la lecture s'arrête (`stopIfPlaying`)
useCanvasStore.subscribe((state, previous) => {
  const current = usePlayback.getState().currentId;
  if (!current) return;
  if (state.id !== previous.id || (state.scene !== previous.scene && !state.scene?.items.some((i) => i.id === current)))
    stopPlayback();
});
