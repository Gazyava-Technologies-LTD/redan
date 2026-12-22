export type Point = { x: number; y: number };
export type Rect = Point & { width: number; height: number };
export type Hit = Rect & { kind: string; strict?: boolean };
export type Tool = "Select" | "Pan" | "Redact" | "Arrow" | "Box" | "Crop";
export type Mark = {
  tool: "Redact" | "Arrow" | "Box";
  a: Point;
  b: Point;
  color: string;
  size: number;
};
export type Edits = {
  disabled: number[];
  marks: Mark[];
  crop?: Rect;
  adjusted?: Record<number, Rect>;
};
export function adjustedHits(shot: Shot, edits: Edits) {
  return shot.hits.map((hit, i) => ({ ...hit, ...edits.adjusted?.[i], i }));
}
export function overlaps(a: Rect, b: Rect) {
  return (
    a.x < b.x + b.width &&
    b.x < a.x + a.width &&
    a.y < b.y + b.height &&
    b.y < a.y + a.height
  );
}
export const styles = ["Blackout", "Pill", "Mosaic"] as const;
export type Style = (typeof styles)[number];
export type Polish = {
  frame: boolean;
  pad: number;
  radius: number;
  shadow: number;
  bg: number;
  style: Style;
  labels: boolean;
};
export const initial: Polish = {
  frame: true,
  pad: 120,
  radius: 26,
  shadow: 58,
  bg: 8,
  style: "Blackout",
  labels: true,
};
export const themes = ["Light", "Gruvbox", "Catppuccin", "Nord"] as const;
export const defaults = {
  ...initial,
  frame: false,
  frameConfigured: false,
  strict: false,
  stroke: "#ff565e",
  sanitizeEnabled: true,
  sanitizeShortcut: "CommandOrControl+Alt+Shift+V",
  theme: "Light" as (typeof themes)[number],
  shortcutEnabled: true,
  email: true,
  ipv4: true,
  ipv6: true,
  cards: true,
  paths: true,
  identifiers: false,
  literals: "",
  patterns: "",
  bleed: 3,
  shortcut: "CommandOrControl+Shift+S",
  folder: "",
};
export type Preferences = typeof defaults;
export const native = "__TAURI_INTERNALS__" in window;
export const region = (a: Point, b: Point): Rect => ({
  x: Math.floor(Math.min(a.x, b.x)),
  y: Math.floor(Math.min(a.y, b.y)),
  width: Math.ceil(Math.max(a.x, b.x)) - Math.floor(Math.min(a.x, b.x)),
  height: Math.ceil(Math.max(a.y, b.y)) - Math.floor(Math.min(a.y, b.y)),
});
export const contains = (r: Rect, p: Point) =>
  p.x >= r.x && p.x < r.x + r.width && p.y >= r.y && p.y < r.y + r.height;
export type Shot = {
  image: HTMLCanvasElement;
  hits: Hit[];
  sample?: boolean;
  error?: string;
  scanning?: boolean;
};
export const empty: Edits = { disabled: [], marks: [] };
