import { useEffect, useRef, useState } from "react";

interface Props {
  value: string;
  onDone: (name: string | null) => void;
}

/** Champ de renommage dans une ligne de liste : ↩ valide, Échap ou clic ailleurs annule si vide. */
export function InlineRename({ value, onDone }: Props) {
  const [text, setText] = useState(value);
  const ref = useRef<HTMLInputElement>(null);

  useEffect(() => {
    ref.current?.select();
  }, []);

  // Une seule fois : le champ perd le clavier en disparaissant, ce qui validerait un renommage annulé par Échap
  const done = useRef(false);
  const finish = (commit: boolean) => {
    if (done.current) return;
    done.current = true;
    onDone(commit && text.trim() && text.trim() !== value ? text.trim() : null);
  };

  return (
    <input
      ref={ref}
      className="inline-rename"
      value={text}
      autoFocus
      onChange={(e) => setText(e.target.value)}
      onBlur={() => finish(true)}
      onKeyDown={(e) => {
        if (e.code === "Enter" || e.code === "NumpadEnter") finish(true);
        if (e.code === "Escape") finish(false);
        e.stopPropagation();
      }}
      onClick={(e) => e.stopPropagation()}
    />
  );
}
