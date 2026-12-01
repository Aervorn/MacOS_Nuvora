import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ChevronRight } from "lucide-react";

export interface MenuItem {
  label: string;
  action?: () => void;
  danger?: boolean;
  disabled?: boolean;
  /** Choix en cours (coche devant le libellé) */
  checked?: boolean;
  /** Raccourci affiché à droite (« ⌘S ») */
  shortcut?: string;
  /** Pastille de couleur devant le libellé (variable CSS ou couleur) */
  swatch?: string;
  /** Sous-menu, ouvert au survol */
  submenu?: MenuEntry[];
}

/** Ligne de titre d'une section (non cliquable) */
export interface MenuHeader {
  header: string;
}

export type MenuEntry = MenuItem | MenuHeader | "separator";

interface Props {
  x: number;
  y: number;
  items: MenuEntry[];
  onClose: () => void;
}

const isHeader = (e: MenuEntry): e is MenuHeader => typeof e === "object" && "header" in e;

/** Menu contextuel (clic droit), avec sous-menus. Se ferme au clic ailleurs, avec Échap ou après un choix. */
export function ContextMenu({ x, y, items, onClose }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const close = (e: PointerEvent) => {
      if (ref.current?.contains(e.target as Node)) return;
      // Comme sous macOS, le clic qui ferme le menu ne fait rien d'autre
      e.stopPropagation();
      e.preventDefault();
      onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.code === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    // `pointerdown` et pas `mousedown` : le canvas bloque le comportement par défaut de ses appuis, ce qui
    // empêche WebKit d'envoyer `mousedown`
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("blur", onClose);
    return () => {
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", onClose);
    };
  }, [onClose]);

  return (
    <div ref={ref} onContextMenu={(e) => e.preventDefault()}>
      <MenuPanel x={x} y={y} items={items} onClose={onClose} />
    </div>
  );
}

function MenuPanel({ x, y, items, onClose, flipFrom }: Props & { flipFrom?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: x, top: y });
  const [open, setOpen] = useState<number | null>(null);
  const [anchor, setAnchor] = useState({ x: 0, y: 0, left: 0 });

  // Rester dans la fenêtre ; un sous-menu qui dépasse à droite s'ouvre à gauche de son parent
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width, height } = el.getBoundingClientRect();
    let left = x;
    if (left + width > window.innerWidth - 4) left = flipFrom !== undefined ? flipFrom - width : window.innerWidth - width - 4;
    const top = Math.max(4, Math.min(y, window.innerHeight - height - 4));
    setPosition({ left: Math.max(4, left), top });
  }, [x, y, flipFrom, items]);

  const opened = open !== null ? items[open] : undefined;
  const submenu = opened && typeof opened === "object" && !isHeader(opened) ? opened.submenu : undefined;

  return (
    <div ref={ref} className="context-menu" style={position} role="menu">
      {items.map((item, i) => {
        if (item === "separator") return <div key={i} className="context-menu-separator" />;
        if (isHeader(item))
          return (
            <div key={i} className="context-menu-header">
              {item.header}
            </div>
          );
        return (
          <button
            key={i}
            role="menuitem"
            className={`context-menu-item${item.danger ? " danger" : ""}${open === i ? " open" : ""}`}
            disabled={item.disabled}
            onMouseEnter={(e) => {
              if (!item.submenu) return setOpen(null);
              const r = e.currentTarget.getBoundingClientRect();
              setAnchor({ x: r.right - 2, y: r.top - 5, left: r.left + 2 });
              setOpen(i);
            }}
            onClick={() => {
              if (item.submenu || !item.action) return;
              onClose();
              item.action();
            }}
          >
            {item.checked !== undefined && <span className="context-menu-check">{item.checked ? "✓" : ""}</span>}
            {item.swatch && <span className="context-menu-swatch" style={{ background: item.swatch }} />}
            <span className="context-menu-label">{item.label}</span>
            {item.shortcut && <span className="context-menu-shortcut">{item.shortcut}</span>}
            {item.submenu && <ChevronRight size={12} className="context-menu-arrow" />}
          </button>
        );
      })}
      {submenu && <MenuPanel x={anchor.x} y={anchor.y} flipFrom={anchor.left} items={submenu} onClose={onClose} />}
    </div>
  );
}
