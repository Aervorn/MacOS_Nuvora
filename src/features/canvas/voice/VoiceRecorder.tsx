import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { MicOff, Square } from "lucide-react";
import { useAppStore } from "../../../app/store";
import { ipc } from "../../../lib/ipc";
import { useCanvasStore } from "../canvasStore";
import { formatDuration } from "../labels";
import { closeRecorder, enrichNewVoices, setFinishRecording, useVoiceStore } from "./voiceActions";
import { errorText } from "../../../app/errors";

// Fenêtre « Note vocale » (`VoiceRecorderView` en Swift) : l'enregistrement démarre dès l'ouverture, « Terminer »
// l'ajoute au canvas, « Annuler » le jette. Fermée autrement (clic à côté, Échap), l'enregistrement est gardé.
// L'audio est enregistré par WebKit (micro du WebView, AAC dans un `.m4a`, comme en Swift) puis envoyé à Rust.

/** Nombre de barres du niveau du micro (Swift : 40) */
const LEVEL_BARS = 40;
/** Un enregistrement plus court est jeté (Swift : 0,3 s) */
const MIN_DURATION = 0.3;

interface Recording {
  /** Arrête et rend l'audio, avec sa durée en secondes */
  stop: () => Promise<{ blob: Blob; duration: number }>;
  /** Arrête et jette l'audio */
  discard: () => void;
}

/** Démarre le micro ; `onLevel` reçoit le niveau (0 à 1) et le temps écoulé toutes les 50 ms */
async function startRecording(onLevel: (level: number, elapsed: number) => void): Promise<Recording> {
  if (!MediaRecorder.isTypeSupported("audio/mp4")) throw new Error("format");
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const recorder = new MediaRecorder(stream, { mimeType: "audio/mp4", audioBitsPerSecond: 128_000 });
  const chunks: Blob[] = [];
  recorder.ondataavailable = (e) => {
    if (e.data.size) chunks.push(e.data);
  };
  // Niveau du micro : moyenne quadratique en décibels, de -50 à 0 (`averagePower` en Swift)
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  analyser.fftSize = 2048;
  context.createMediaStreamSource(stream).connect(analyser);
  const samples = new Float32Array(analyser.fftSize);
  const started = performance.now();
  const timer = setInterval(() => {
    analyser.getFloatTimeDomainData(samples);
    let sum = 0;
    for (const s of samples) sum += s * s;
    const db = 20 * Math.log10(Math.sqrt(sum / samples.length) || 1e-8);
    onLevel(Math.max(0, Math.min(1, (db + 50) / 50)), (performance.now() - started) / 1000);
  }, 50);
  recorder.start(1000);

  const release = () => {
    clearInterval(timer);
    for (const track of stream.getTracks()) track.stop();
    void context.close();
  };
  return {
    stop: () =>
      new Promise((resolve) => {
        const duration = (performance.now() - started) / 1000;
        recorder.onstop = () => {
          release();
          resolve({ blob: new Blob(chunks, { type: "audio/mp4" }), duration });
        };
        // Déjà arrêté (micro débranché) : ce qui a été enregistré est gardé
        if (recorder.state === "inactive") {
          release();
          resolve({ blob: new Blob(chunks, { type: "audio/mp4" }), duration });
        } else recorder.stop();
      }),
    discard: () => {
      recorder.onstop = null;
      if (recorder.state !== "inactive") recorder.stop();
      release();
    },
  };
}

/** Ajoute l'enregistrement au canvas (`addRecording`), au centre de la vue */
async function save(blob: Blob, duration: number) {
  const canvas = useCanvasStore.getState();
  const id = canvas.id;
  if (!id) return;
  await canvas.endEditing();
  const center = canvas.nextCenter();
  try {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    const result = await invoke<Parameters<typeof canvas.receiveEdited>[0]>("canvas_add_recording", bytes, {
      headers: { "x-canvas": id, "x-duration": String(duration), "x-center-x": String(center.x), "x-center-y": String(center.y) },
    });
    useCanvasStore.getState().receiveEdited(result);
    if (result.outcome.createdItem) enrichNewVoices([result.outcome.createdItem]);
  } catch (e) {
    useAppStore.setState({ error: errorText(e) });
  }
}

export function VoiceRecorder() {
  const open = useVoiceStore((s) => s.recorderOpen);
  // Un autre canvas ouvert : l'enregistrement est d'abord gardé dans celui qu'on quitte (`setBeforeLeave`)
  return open ? <RecorderDialog /> : null;
}

function RecorderDialog() {
  const { t } = useTranslation();
  const [levels, setLevels] = useState<number[]>(() => Array<number>(LEVEL_BARS).fill(0));
  const [elapsed, setElapsed] = useState(0);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<"denied" | "failed" | null>(null);
  const session = useRef<Recording | null>(null);

  useEffect(() => {
    let cancelled = false;
    startRecording((level, seconds) => {
      setLevels((previous) => [...previous.slice(1), level]);
      setElapsed(seconds);
    })
      .then((started) => {
        if (cancelled) return started.discard();
        session.current = started;
        setRecording(true);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        const name = e instanceof DOMException ? e.name : "";
        setError(name === "NotAllowedError" || name === "SecurityError" ? "denied" : "failed");
      });
    // Fermée sans « Annuler » : l'enregistrement n'est pas perdu
    const finish = async () => {
      const current = session.current;
      session.current = null;
      if (!current) return;
      const { blob, duration } = await current.stop();
      if (duration > MIN_DURATION && blob.size > 0) await save(blob, duration);
    };
    setFinishRecording(finish);
    // Échap et ↩ sans avoir à cliquer dans la fenêtre (rien n'y a le clavier au départ)
    const key = (e: KeyboardEvent) => {
      // ↩ sur un bouton choisi au clavier : c'est à lui de répondre
      const finishes = e.key === "Enter" && !!session.current && !(e.target instanceof HTMLButtonElement);
      if (e.key !== "Escape" && !finishes) return;
      e.preventDefault();
      e.stopPropagation();
      closeRecorder();
    };
    window.addEventListener("keydown", key, true);
    return () => {
      cancelled = true;
      window.removeEventListener("keydown", key, true);
      setFinishRecording(null);
      void finish();
    };
  }, []);

  const cancel = () => {
    session.current?.discard();
    session.current = null;
    closeRecorder();
  };

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && closeRecorder()}>
      <form
        className="dialog recorder-dialog"
        onSubmit={(e) => {
          e.preventDefault();
          closeRecorder();
        }}
      >
        <h3>{t("Note vocale")}</h3>
        {error ? (
          <>
            <p className="recorder-error">
              <MicOff size={14} />
              {error === "denied"
                ? t("Nuvora n'a pas accès au micro. Autorise-le dans Réglages Système › Confidentialité et sécurité › Micro.")
                : t("L'enregistrement n'a pas pu démarrer.")}
            </p>
            <div className="dialog-buttons">
              {error === "denied" && (
                <button type="button" onClick={() => void ipc.openPrivacySettings("microphone").catch(() => undefined)}>
                  {t("Ouvrir les réglages du micro")}
                </button>
              )}
              <button type="button" className="primary" onClick={closeRecorder}>
                {t("Fermer")}
              </button>
            </div>
          </>
        ) : (
          <>
            <div className="recorder-levels">
              {levels.map((level, i) => (
                <span key={i} style={{ height: Math.max(3, level * 44) }} />
              ))}
            </div>
            <p className="recorder-time">{formatDuration(elapsed)}</p>
            <div className="dialog-buttons recorder-buttons">
              <button type="button" onClick={cancel}>
                {t("Annuler")}
              </button>
              <button type="submit" className="primary recorder-stop" disabled={!recording} autoFocus>
                <Square size={10} fill="currentColor" /> {t("Terminer")}
              </button>
            </div>
          </>
        )}
      </form>
    </div>
  );
}
