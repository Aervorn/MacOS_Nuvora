import { useEffect, useState } from "react";
import {
  Archive, Banknote, Bell, Bike, Book, Bookmark, Brain, Briefcase, BriefcaseMedical, Building2, Cake, Calendar, Camera, Car,
  ChartColumn, ChartPie, Clock, Cloud, Coffee, Cpu, CreditCard, Drama, Droplet, Dumbbell, Eye, FileText, Film, Flag, Flame, Folder,
  Footprints, Gamepad2, Gift, Globe, GraduationCap, Guitar, Hammer, Headphones, Heart, House, Key, Landmark, Laptop, LayoutDashboard,
  Leaf, Library, Lightbulb, List, ListChecks, Lock, Mail, Map, Medal, MessageSquare, Mic, Monitor, Moon, Mountain, Music, Network,
  Newspaper, Package, Paintbrush, Palette, PawPrint, Pencil, PersonStanding, Phone, Pill, Plane, Printer, Puzzle, Scissors, Server,
  Settings, Shield, ShoppingCart, Smartphone, Smile, Snowflake, Sparkles, Star, Sun, Tag, Target, Tent, ThumbsUp, TramFront, Trash2,
  Trophy, Tv, User, Users, Utensils, WandSparkles, Wifi, Wine, Wrench, Zap, type LucideIcon,
} from "lucide-react";
import { ipc } from "../../lib/ipc";
import type { ItemColor } from "../../bindings/ItemColor";

// Icônes des canvas (`CanvasIcons` / `CanvasIconView` de la version Swift). Le champ `icon` d'un canvas garde
// le format de la version Swift : nom d'un symbole SF (`star`), `emoji:😀` ou `file:<nom>` (image du dossier
// `Icons/`). Les symboles SF n'existent pas dans une page web : chacun est dessiné avec l'icône lucide la plus
// proche (table ci-dessous). Un symbole inconnu (choisi ailleurs) prend l'icône par défaut, sans être réécrit.

export const DEFAULT_SYMBOL = "rectangle.3.group";

/** Symboles proposés, dans l'ordre de la version Swift, et leur équivalent lucide */
export const SYMBOLS: [string, LucideIcon][] = [
  ["rectangle.3.group", LayoutDashboard], ["lightbulb", Lightbulb], ["star", Star], ["heart", Heart], ["book", Book],
  ["books.vertical", Library], ["briefcase", Briefcase], ["house", House], ["hammer", Hammer], ["wrench.and.screwdriver", Wrench],
  ["paintpalette", Palette], ["paintbrush", Paintbrush], ["pencil", Pencil], ["music.note", Music], ["guitars", Guitar],
  ["camera", Camera], ["film", Film], ["tv", Tv], ["headphones", Headphones], ["mic", Mic], ["gamecontroller", Gamepad2],
  ["puzzlepiece", Puzzle], ["airplane", Plane], ["car", Car], ["bicycle", Bike], ["tram", TramFront], ["map", Map],
  ["globe", Globe], ["mountain.2", Mountain], ["tent", Tent], ["leaf", Leaf], ["pawprint", PawPrint], ["sun.max", Sun],
  ["moon", Moon], ["cloud", Cloud], ["bolt", Zap], ["flame", Flame], ["drop", Droplet], ["snowflake", Snowflake], ["flag", Flag],
  ["target", Target], ["trophy", Trophy], ["medal", Medal], ["graduationcap", GraduationCap], ["brain", Brain], ["person", User],
  ["person.2", Users], ["figure.walk", Footprints], ["figure.run", PersonStanding], ["dumbbell", Dumbbell],
  ["cross.case", BriefcaseMedical], ["pills", Pill], ["fork.knife", Utensils], ["cup.and.saucer", Coffee], ["wineglass", Wine],
  ["birthday.cake", Cake], ["gift", Gift], ["cart", ShoppingCart], ["creditcard", CreditCard], ["banknote", Banknote],
  ["chart.bar", ChartColumn], ["chart.pie", ChartPie], ["building.2", Building2], ["building.columns", Landmark],
  ["folder", Folder], ["doc.text", FileText], ["newspaper", Newspaper], ["list.bullet", List], ["checklist", ListChecks],
  ["calendar", Calendar], ["clock", Clock], ["bell", Bell], ["bookmark", Bookmark], ["tag", Tag], ["envelope", Mail],
  ["message", MessageSquare], ["phone", Phone], ["gearshape", Settings], ["cpu", Cpu], ["desktopcomputer", Monitor],
  ["laptopcomputer", Laptop], ["iphone", Smartphone], ["server.rack", Server], ["network", Network], ["wifi", Wifi],
  ["lock", Lock], ["key", Key], ["shield", Shield], ["sparkles", Sparkles], ["wand.and.stars", WandSparkles],
  ["scissors", Scissors], ["printer", Printer], ["archivebox", Archive], ["shippingbox", Package], ["trash", Trash2],
  ["eye", Eye], ["hand.thumbsup", ThumbsUp], ["face.smiling", Smile], ["theatermasks", Drama],
];

const BY_SYMBOL = new globalThis.Map<string, LucideIcon>(SYMBOLS);

export const EMOJIS = [
  "💡", "⭐️", "❤️", "🔥", "✨", "🎯", "🚀", "🧠", "📚", "📖", "📝", "✏️", "📌", "📎", "🗂️", "📁",
  "🗓️", "⏰", "✅", "❓", "⚠️", "🔒", "🔑", "🛠️", "⚙️", "🧰", "🔧", "🧪", "🔬", "💻", "🖥️", "📱",
  "🌐", "📡", "🔌", "🎨", "🖌️", "🎬", "🎥", "📷", "🎵", "🎸", "🎹", "🎧", "🎤", "🎮", "🧩", "🎲",
  "🏠", "🏡", "🏢", "🏗️", "🛋️", "🛏️", "🚗", "🚲", "✈️", "🚆", "⛵️", "🗺️", "🧭", "🏔️", "🏖️", "⛺️",
  "🌳", "🌱", "🌸", "🌻", "🍀", "☀️", "🌙", "⛅️", "🌧️", "❄️", "🌊", "🐶", "🐱", "🐦", "🐝", "🦋",
  "🍎", "🍋", "🥑", "🍞", "🧀", "🍕", "🍣", "🍰", "☕️", "🍷", "🍺", "🛒", "🎁", "🎉", "🎂", "🎄",
  "💼", "💰", "💳", "📈", "📊", "🏦", "🧾", "✉️", "💬", "📞", "🤝", "👥", "👨‍👩‍👧‍👦", "👶", "🧒", "🧑‍💻",
  "🏃", "🚴", "🏋️", "🧘", "⚽️", "🏀", "🎾", "🏆", "🥇", "🩺", "💊", "🧬", "🧳", "🎓", "🏷️", "🔖",
];

export const emojiOf = (icon?: string | null) => (icon?.startsWith("emoji:") ? icon.slice(6) : null);
export const fileOf = (icon?: string | null) => (icon?.startsWith("file:") ? icon.slice(5) : null);

/** Icône lucide d'un symbole (celle par défaut pour un emoji, une image ou un symbole inconnu) */
export const symbolIcon = (icon?: string | null): LucideIcon =>
  (icon && !icon.includes(":") && BY_SYMBOL.get(icon)) || LayoutDashboard;

const MIME: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
  heic: "image/heic",
  svg: "image/svg+xml",
};

/** Images d'icônes déjà lues (adresse `blob:`), une lecture par nom */
const images = new globalThis.Map<string, Promise<string | null>>();

function iconImage(name: string): Promise<string | null> {
  let url = images.get(name);
  if (!url) {
    const ext = name.split(".").pop()?.toLowerCase() ?? "";
    url = ipc
      .libraryIcon(name)
      .then((bytes) => URL.createObjectURL(new Blob([bytes], { type: MIME[ext] ?? "application/octet-stream" })))
      .catch(() => null);
    images.set(name, url);
  }
  return url;
}

function useIconImage(name: string | null): string | null {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    setUrl(null);
    if (!name) return;
    let live = true;
    void iconImage(name).then((u) => live && setUrl(u));
    return () => {
      live = false;
    };
  }, [name]);
  return url;
}

export const tintOf = (color?: ItemColor | null) => (color && color !== "plain" ? `var(--item-${color})` : undefined);

/** Icône d'un canvas : emoji, image personnelle, ou symbole teinté de sa couleur */
export function CanvasIcon({ icon, color, size = 15 }: { icon?: string | null; color?: ItemColor | null; size?: number }) {
  const emoji = emojiOf(icon);
  const file = fileOf(icon);
  const image = useIconImage(file);
  const style = { width: size + 3, height: size + 3 };
  if (emoji)
    return (
      <span className="canvas-icon emoji" style={{ ...style, fontSize: size - 2 }}>
        {emoji}
      </span>
    );
  if (file && image)
    return (
      <span className="canvas-icon" style={style}>
        <img src={image} alt="" />
      </span>
    );
  const Symbol = symbolIcon(icon);
  return (
    <span className="canvas-icon" style={{ ...style, color: tintOf(color) ?? "var(--text-secondary)" }}>
      <Symbol size={size} strokeWidth={1.75} />
    </span>
  );
}
