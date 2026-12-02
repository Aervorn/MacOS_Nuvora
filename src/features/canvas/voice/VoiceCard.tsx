import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { LoaderCircle, Pause, Play } from "lucide-react";
import type { CanvasItem } from "../../../bindings/CanvasItem";
import { formatDuration } from "../labels";
import { seekPlayback, togglePlayback, usePlayback } from "./playback";
import { readWaveform, transcribe, useVoiceStore } from "./voiceActions";
import { TagPills } from "../tags/TagPills";

// Carte d'une note vocale (`VoiceContent` en Swift) : bouton lire, nom et durée (ou avancement), forme d'onde
// cliquable, puis la transcription (ou son erreur, ou un bouton « Transcrire »).

/** Barres d'une forme d'onde encore inconnue */
const FLAT = Array<number>(48).fill(0.15);

export function VoiceCard({ item }: { item: CanvasItem }) {
  const { t } = useTranslation();
  const current = usePlayback((s) => s.currentId === item.id);
  const playing = usePlayback((s) => s.currentId === item.id && s.playing);
  const progress = usePlayback((s) => (s.currentId === item.id ? s.progress : 0));
  const currentTime = usePlayback((s) => (s.currentId === item.id ? s.currentTime : 0));
  const transcribing = useVoiceStore((s) => s.transcribing.has(item.id));
  const error = useVoiceStore((s) => s.errors.get(item.id));

  // Note vocale d'avant l'étape 7, ou importée sans forme d'onde : lue une fois
  useEffect(() => {
    if (!item.waveform) void readWaveform(item);
  }, [item.id, item.waveform]);

  const total = item.media?.duration ?? 0;
  const time = current ? `${formatDuration(currentTime)} / ${formatDuration(total)}` : formatDuration(total);

  return (
    <div className="voice-card">
      <div className="voice-head">
        <button
          className="voice-play"
          data-interactive
          title={playing ? t("Pause") : t("Lire")}
          onClick={() => togglePlayback(item.id)}
        >
          {playing ? <Pause size={14} fill="currentColor" /> : <Play size={14} fill="currentColor" />}
        </button>
        <div className="voice-lines">
          <strong>{item.originalName ?? t("Note vocale")}</strong>
          <span className="muted">{time}</span>
        </div>
        {transcribing && (
          <span className="voice-busy" title={t("Transcription…")}>
            <LoaderCircle size={14} className="spinning" />
          </span>
        )}
      </div>

      <Waveform bars={item.waveform ?? FLAT} progress={progress} onSeek={(f) => seekPlayback(item.id, f)} />

      {item.transcript ? (
        <p className="voice-transcript">{item.transcript}</p>
      ) : error ? (
        <p className="voice-error muted">{error}</p>
      ) : (
        !transcribing && (
          <button className="voice-transcribe" data-interactive onClick={() => transcribe(item.id)}>
            {t("Transcrire")}
          </button>
        )
      )}
      <TagPills tags={item.tags} />
    </div>
  );
}

/** Forme d'onde en barres ; la partie déjà lue prend la teinte (`WaveformBars`). Un clic lit à partir de là. */
function Waveform({ bars, progress, onSeek }: { bars: number[]; progress: number; onSeek: (fraction: number) => void }) {
  return (
    <div
      className="voice-waveform"
      data-interactive
      onClick={(e) => {
        const r = e.currentTarget.getBoundingClientRect();
        if (r.width > 0) onSeek((e.clientX - r.left) / r.width);
      }}
    >
      {bars.map((value, i) => (
        <span key={i} className="voice-bar">
          <span
            className={(i + 0.5) / bars.length <= progress ? "played" : ""}
            style={{ height: `${Math.max(2 / 30, value) * 100}%` }}
          />
        </span>
      ))}
    </div>
  );
}
