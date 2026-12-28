import { useEffect, useRef, type RefObject } from "react";
import { useCanvasStore } from "./canvasStore";
import { chooseFiles, paste } from "./media/mediaActions";
import { showAddLink } from "./links/linkActions";
import { openRecorder } from "./voice/voiceActions";
import { showEmojiPicker } from "./emoji/emojiActions";

/** Champ invisible qui reçoit ⌘V quand le canvas a le clavier : WebKit n'envoie l'événement `paste` (avec les
 *  fichiers copiés dans le Finder) qu'à un élément modifiable */
let pasteCatcher: HTMLTextAreaElement | null = null;
function catcher(): HTMLTextAreaElement {
  if (!pasteCatcher) {
    pasteCatcher = document.createElement("textarea");
    pasteCatcher.className = "paste-catcher";
    pasteCatcher.setAttribute("aria-hidden", "true");
    pasteCatcher.tabIndex = -1;
    document.body.appendChild(pasteCatcher);
  }
  return pasteCatcher;
}

// Gestes et raccourcis du canvas (`CanvasInputCatcher.swift`) : défilement à deux doigts ou à la molette,
// ⌘ + molette et pincement pour zoomer, Espace + glisser et mode main (H) pour faire défiler,
// ⌘0 / ⌘1 / ⌘+ / ⌘−, ⌘A, ⌘Z / ⇧⌘Z, ⌘S, ⌘V, ⌘D, ⌘G / ⇧⌘G, ⌘L, ⇧⌘] / ⇧⌘[, ⌥⌘1 / ⌥⌘3 / ⌥⌘5, Suppr, Échap et
// flèches (1 point, 10 avec Maj). Les clics et glisser sur les
// éléments sont dans `useCanvasPointer`.
//
// Différence avec la version Swift : le double tape à deux doigts (« zoom intelligent ») n'arrive pas
// jusqu'à la page dans WKWebView ; il n'est pas disponible pour l'instant.

/** Lignes de défilement (souris à crans) → points */
const LINE_HEIGHT = 16;

/** Un champ de texte a le clavier : les touches lui reviennent */
function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.isContentEditable || el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT");
}

/** Événements de geste de WebKit (pincement sur le trackpad), absents des types du DOM */
interface GestureEvent extends UIEvent {
  scale: number;
  clientX: number;
  clientY: number;
}

export function useCanvasInput(surface: RefObject<HTMLDivElement | null>) {
  /** Le dernier clic a eu lieu sur le canvas : les touches sans ⌘ lui reviennent */
  const hasFocus = useRef(true);

  useEffect(() => {
    const el = surface.current;
    if (!el) return;
    const store = useCanvasStore.getState;

    const local = (clientX: number, clientY: number) => {
      const r = el.getBoundingClientRect();
      return { x: clientX - r.left, y: clientY - r.top };
    };

    // ── Défilement et zoom ────────────────────────────────────────────────
    let pinching = false;
    let pinchStart = 1;

    const onWheel = (e: WheelEvent) => {
      // Texte long en cours de saisie : il défile lui-même (sans ⌘ ni pincement)
      if (!e.ctrlKey && !e.metaKey && (e.target as Element | null)?.closest?.("[data-scrollable]")) return;
      e.preventDefault();
      const unit = e.deltaMode === 1 ? LINE_HEIGHT : e.deltaMode === 2 ? el.clientHeight : 1;
      const dx = e.deltaX * unit;
      const dy = e.deltaY * unit;
      const { viewport, setZoom, pan } = store();
      if (e.ctrlKey) {
        // Pincement transmis comme une molette avec Ctrl (Chromium) ; WebKit envoie des gestes, plus bas
        if (!pinching) setZoom(viewport.zoom * Math.exp(-dy * 0.01), local(e.clientX, e.clientY));
      } else if (e.metaKey) {
        setZoom(viewport.zoom * Math.exp(-dy * 0.01), local(e.clientX, e.clientY));
      } else {
        // Le contenu suit les doigts (sens inverse des deltas du DOM)
        pan(-dx, -dy);
      }
    };

    const onGestureStart = (e: Event) => {
      e.preventDefault();
      pinching = true;
      pinchStart = store().viewport.zoom;
    };
    const onGestureChange = (e: Event) => {
      e.preventDefault();
      const g = e as GestureEvent;
      store().setZoom(pinchStart * g.scale, local(g.clientX, g.clientY));
    };
    const onGestureEnd = (e: Event) => {
      e.preventDefault();
      pinching = false;
    };

    // ── Glisser pour faire défiler (Espace enfoncée ou mode main) ─────────
    let dragging: { id: number; x: number; y: number } | null = null;

    const onPointerDown = (e: PointerEvent) => {
      const { spacePanning, handMode } = store();
      if (e.button !== 0 || !(spacePanning || handMode)) return;
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      dragging = { id: e.pointerId, x: e.clientX, y: e.clientY };
      el.classList.add("grabbing");
    };
    const onPointerMove = (e: PointerEvent) => {
      if (!dragging || e.pointerId !== dragging.id) return;
      store().pan(e.clientX - dragging.x, e.clientY - dragging.y);
      dragging = { ...dragging, x: e.clientX, y: e.clientY };
    };
    const onPointerUp = (e: PointerEvent) => {
      if (!dragging || e.pointerId !== dragging.id) return;
      dragging = null;
      el.classList.remove("grabbing");
    };

    // Le canvas a le clavier tant que le dernier clic a eu lieu dessus (barre flottante et miniature comprises)
    const area = el.closest(".canvas-area") ?? el;
    const onAnyPointerDown = (e: PointerEvent) => {
      hasFocus.current = area.contains(e.target as Node);
    };

    // ── Clavier ───────────────────────────────────────────────────────────
    const onKeyDown = (e: KeyboardEvent) => {
      const s = store();
      // Lettres : `e.key` (le caractère, quelle que soit la disposition) ; chiffres : `e.code` (en AZERTY,
      // ⌘1 donne `e.key = "&"`, et la touche A est à la place du Q du QWERTY)
      const letter = e.key.length === 1 ? e.key.toLowerCase() : "";
      if (e.metaKey && !e.ctrlKey && !e.altKey && letter === "s") {
        // ⌘S : enregistrer tout de suite, même pendant la saisie
        e.preventDefault();
        void s.flush();
        return;
      }
      if (isTyping(e.target)) return;
      // Une fenêtre est ouverte par-dessus (aperçu, icône, palette…) : ⌫ ou ⌘Z n'agissent pas sur le canvas caché
      if (document.querySelector(".dialog-backdrop, .palette-backdrop, .viewer-backdrop")) return;
      // ⌘V : le champ invisible prend le clavier juste avant que macOS colle (`onPaste` ci-dessous)
      if (e.metaKey && !e.ctrlKey && !e.altKey && letter === "v" && hasFocus.current) {
        catcher().focus({ preventScroll: true });
        // Rien à coller (presse-papiers vide) : le canvas reprend le clavier
        setTimeout(() => pasteCatcher?.blur(), 300);
        return;
      }
      // Menu « Insertion » : ⌥⌘1 note, ⌥⌘2 note vocale, ⌥⌘3 fichier, ⌥⌘4 lien web, ⌥⌘5 conteneur, ⌥⌘6 texte libre,
      // ⌥⌘7 émoji, ⌥⌘8 surligneur (⌥ change les caractères : `e.code`)
      if (e.metaKey && e.altKey && !e.ctrlKey) {
        if (e.code === "Digit1" || e.code === "Numpad1") void s.addNote();
        else if (e.code === "Digit2" || e.code === "Numpad2") openRecorder();
        else if (e.code === "Digit3" || e.code === "Numpad3") void chooseFiles();
        else if (e.code === "Digit4" || e.code === "Numpad4") showAddLink();
        else if (e.code === "Digit5" || e.code === "Numpad5") void s.addContainer();
        else if (e.code === "Digit6" || e.code === "Numpad6") void s.addText();
        else if (e.code === "Digit7" || e.code === "Numpad7") showEmojiPicker();
        else if (e.code === "Digit8" || e.code === "Numpad8") void s.addHighlight();
        else return;
        e.preventDefault();
        return;
      }
      if (e.metaKey && !e.ctrlKey && !e.altKey) {
        if (e.code === "Digit0" || e.code === "Numpad0") s.zoomToActualSize();
        else if (e.code === "Digit1" || e.code === "Numpad1") s.fitAll();
        else if (e.key === "+" || e.key === "=" || e.code === "NumpadAdd") s.zoomIn();
        else if (e.key === "-" || e.code === "NumpadSubtract") s.zoomOut();
        else if (letter === "z") {
          if (e.shiftKey) void s.redo();
          else void s.undo();
        } else if (letter === "a") {
          // Jamais « tout sélectionner » le texte de l'interface ; sur le canvas, tous les éléments
          if (hasFocus.current) s.selectAll();
        } else if (letter === "d") s.duplicate();
        else if (letter === "g") {
          if (e.shiftKey) s.ungroup();
          else s.group();
        } else if (letter === "l") s.connectSelection();
        // Premier plan ⇧⌘], arrière-plan ⇧⌘[ (caractère ou position de la touche, selon le clavier)
        else if (e.shiftKey && (e.key === "]" || e.key === "}" || e.code === "BracketRight")) s.bringToFront();
        else if (e.shiftKey && (e.key === "[" || e.key === "{" || e.code === "BracketLeft")) s.sendToBack();
        else return;
        e.preventDefault();
        return;
      }
      if (!hasFocus.current || e.metaKey || e.ctrlKey || e.altKey) return;
      const step = e.shiftKey ? 10 : 1;
      const arrows: Record<string, [number, number]> = {
        ArrowLeft: [-step, 0],
        ArrowRight: [step, 0],
        ArrowUp: [0, -step],
        ArrowDown: [0, step],
      };
      if (arrows[e.key] && s.selection.size) {
        e.preventDefault();
        s.nudge(...arrows[e.key]);
        return;
      }
      if (e.key === "Backspace" || e.key === "Delete") {
        if (s.selection.size || s.selectedLink) {
          e.preventDefault();
          s.deleteSelection();
        }
        return;
      }
      if (e.key === "Escape") {
        s.escape();
        return;
      }
      if (e.code === "Space") {
        e.preventDefault();
        if (!e.repeat) s.setSpacePanning(true);
        return;
      }
      const key = e.key.toLowerCase();
      if (key === "h") s.setHandMode(true);
      else if (key === "v") s.setHandMode(false);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space" && store().spacePanning) {
        e.preventDefault();
        store().setSpacePanning(false);
      }
    };
    // Fenêtre quittée Espace enfoncée : on ne reste pas bloqué en mode défilement
    const onBlur = () => store().setSpacePanning(false);

    el.addEventListener("wheel", onWheel, { passive: false });
    el.addEventListener("gesturestart", onGestureStart);
    el.addEventListener("gesturechange", onGestureChange);
    el.addEventListener("gestureend", onGestureEnd);
    el.addEventListener("pointerdown", onPointerDown);
    el.addEventListener("pointermove", onPointerMove);
    el.addEventListener("pointerup", onPointerUp);
    el.addEventListener("pointercancel", onPointerUp);
    window.addEventListener("pointerdown", onAnyPointerDown, true);
    // ⌘V sur le canvas : fichiers, image, sinon texte (`paste` en Swift)
    const onPaste = (e: ClipboardEvent) => {
      const fromCatcher = e.target === pasteCatcher;
      if (!e.clipboardData || (!fromCatcher && (!hasFocus.current || isTyping(e.target)))) return;
      e.preventDefault();
      pasteCatcher?.blur();
      void paste(e.clipboardData);
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("paste", onPaste);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      el.removeEventListener("wheel", onWheel);
      el.removeEventListener("gesturestart", onGestureStart);
      el.removeEventListener("gesturechange", onGestureChange);
      el.removeEventListener("gestureend", onGestureEnd);
      el.removeEventListener("pointerdown", onPointerDown);
      el.removeEventListener("pointermove", onPointerMove);
      el.removeEventListener("pointerup", onPointerUp);
      el.removeEventListener("pointercancel", onPointerUp);
      window.removeEventListener("pointerdown", onAnyPointerDown, true);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, [surface]);
}
