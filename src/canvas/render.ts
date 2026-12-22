import {
  region,
  adjustedHits,
  type Polish,
  type Mark,
  type Hit,
  type Shot,
  type Edits,
} from "../model";

export const backdrops = [
  ["Iris", "#7262fa", "#c3aafa", "#ffb8d2", "#ffdaaf"],
  ["Ocean", "#0758d6", "#5786ff", "#95f0fe"],
  ["Lagoon", "#0b797e", "#49d3bf", "#c1f7bc"],
  ["Sunset", "#ed5366", "#ff936f", "#ffe298"],
  ["Petal", "#a754ed", "#ef8fd3", "#ffccd4"],
  ["Dusk", "#242250", "#504193", "#8c9afa"],
  ["Transparent"],
  ["Snow", "#ffffff"],
  ["Mist", "#c1c9df", "#d7deef", "#e3e9f5"],
  ["Slate", "#72809a"],
  ["Ink", "#282a39"],
  ["Black", "#090a0f"],
  ["Gruvbox", "#282828", "#b57614", "#fabd2f"],
  ["Catppuccin", "#313244", "#b4befe", "#f5c2e7"],
  ["Nord", "#2e3440", "#5e81ac", "#88c0d0"],
];
export function swatch(index: number) {
  const [, ...colors] = backdrops[index];
  return colors.length > 1
    ? "linear-gradient(45deg," + colors.join(",") + ")"
    : colors[0];
}
export function canvas(width: number, height: number) {
  const el = document.createElement("canvas");
  el.width = width;
  el.height = height;
  return el;
}
type Ctx = CanvasRenderingContext2D;
function rounded(
  c: Ctx,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  c.beginPath();
  c.roundRect(x, y, w, h, r);
}
function background(c: Ctx, i: number) {
  const { width: w, height: h } = c.canvas;
  const [, ...colors] = backdrops[i];
  if (!colors.length) return;
  const g = c.createLinearGradient(0, h, w, 0);
  colors.forEach((v, j) =>
    g.addColorStop(j / Math.max(1, colors.length - 1), v),
  );
  c.fillStyle = g;
  c.fillRect(0, 0, w, h);
  if (colors.length === 1) return;
  c.save();
  c.scale(w, h);
  const glow = (x: number, y: number, r: number, color: string) => {
    const a = c.createRadialGradient(x, y, 0, x, y, r);
    a.addColorStop(0, color);
    a.addColorStop(1, color.slice(0, 7) + "00");
    c.fillStyle = a;
    c.fillRect(0, 0, 1, 1);
  };
  if (!i) {
    glow(0.04, 0.04, 0.7, "#858cff");
    glow(0.03, 0.8, 0.55, "#5743ee");
    glow(0.52, -0.1, 0.53, "#f8c3ed");
    glow(0.97, 0.4, 0.53, "#ff999c");
    glow(0.76, 1.15, 0.58, "#8e55ff");
    glow(0.98, 0.87, 0.42, "#f890cd");
    const wave = c.createLinearGradient(0.4, 0.2, 0.65, 0.85);
    wave.addColorStop(0, "#f5dcff95");
    wave.addColorStop(0.55, "#fff4ea22");
    wave.addColorStop(1, "#c2abff77");
    c.fillStyle = wave;
    c.beginPath();
    c.moveTo(0, 0.72);
    c.bezierCurveTo(0.18, 0.17, 0.45, 0.35, 0.62, 0);
    c.lineTo(0.85, 0);
    c.bezierCurveTo(0.74, 0.41, 0.35, 0.49, 0.26, 1);
    c.lineTo(0, 1);
    c.fill();
    glow(0.22, 0.92, 0.44, "#6452fc");
    glow(0.92, 0.06, 0.34, "#ffe2af");
  } else {
    glow(0.05, 0.02, 0.68, colors[1]);
    glow(0.98, 0.99, 0.68, colors[0]);
  }
  c.restore();
}
// All styles first overwrite the entire integer-aligned rectangle. Even the
// rounded pill's corners and the mosaic are independent of the source.
function mask(c: Ctx, h: Hit, p: Polish) {
  const x = Math.floor(h.x),
    y = Math.floor(h.y),
    w = Math.ceil(h.x + h.width) - x,
    d = Math.ceil(h.y + h.height) - y;
  c.save();
  c.fillStyle = "#000";
  c.fillRect(x, y, w, d);
  if (p.style === "Pill") {
    const r = Math.min(d * 0.3, 10);
    rounded(c, x - r, y - 1, w + 2 * r, d + 2, r);
    c.fillStyle = "#343445";
    c.fill();
    c.strokeStyle = "#767788";
    c.lineWidth = 1;
    c.stroke();
    if (p.labels && w > 22) {
      c.font =
        "600 " + Math.min(d * 0.6, w / (h.kind.length * 0.7)) + "px monospace";
      c.fillStyle = "#fff";
      c.textAlign = "center";
      c.textBaseline = "middle";
      c.fillText(h.kind, x + w / 2, y + d / 2);
    }
  }
  if (p.style === "Mosaic") {
    const step = Math.max(4, Math.round(d / 3));
    let seed = 57;
    for (let j = 0; j < d; j += step)
      for (let i = 0; i < w; i += step) {
        seed = (seed * 16807) % 2147483647;
        const v = 30 + (seed % 90);
        c.fillStyle = "rgb(" + v + "," + v + "," + (v + 6) + ")";
        c.fillRect(x + i, y + j, Math.min(step, w - i), Math.min(step, d - j));
      }
  }
  c.restore();
}
function draw(c: Ctx, { a, b, color, size, tool }: Mark) {
  c.save();
  c.strokeStyle = color;
  c.lineWidth = size;
  c.lineCap = "round";
  c.lineJoin = "round";
  if (tool === "Box") {
    const r = region(a, b);
    c.strokeRect(r.x, r.y, r.width, r.height);
  } else {
    const angle = Math.atan2(b.y - a.y, b.x - a.x),
      len = Math.min(size * 4, Math.hypot(b.y - a.y, b.x - a.x) * 0.42);
    c.beginPath();
    c.moveTo(a.x, a.y);
    c.lineTo(b.x, b.y);
    for (const f of [-0.55, 0.55]) {
      c.moveTo(b.x, b.y);
      c.lineTo(
        b.x - len * Math.cos(angle + f),
        b.y - len * Math.sin(angle + f),
      );
    }
    c.stroke();
  }
  c.restore();
}
export function render(
  target: HTMLCanvasElement,
  shot: Shot,
  p: Polish,
  edits: Edits,
  strict: boolean,
) {
  const { width: w, height: h } = edits.crop ?? shot.image,
    pad = p.frame ? p.pad : 0;
  target.width = w + 2 * pad;
  target.height = h + 2 * pad;
  if (shot.scanning) return;
  const c = target.getContext("2d")!;
  const layer = canvas(w, h),
    l = layer.getContext("2d")!;
  if (edits.crop) l.translate(-edits.crop.x, -edits.crop.y);
  l.drawImage(shot.image, 0, 0);
  adjustedHits(shot, edits).forEach((hit, i) => {
    if ((strict || !hit.strict) && !edits.disabled.includes(i)) mask(l, hit, p);
  });
  for (const m of edits.marks)
    if (m.tool === "Redact")
      mask(l, { kind: "HIDDEN", ...region(m.a, m.b) }, p);
  for (const m of edits.marks) if (m.tool !== "Redact") draw(l, m);
  if (p.frame) {
    background(c, p.bg);
    rounded(c, pad, pad, w, h, p.radius);
    if (p.shadow > 0 && pad > 0) {
      c.save();
      c.beginPath();
      c.rect(0, 0, target.width, target.height);
      c.roundRect(pad, pad, w, h, p.radius);
      c.clip("evenodd");
      c.shadowColor = "rgba(11,8,38," + p.shadow / 115 + ")";
      c.shadowBlur = Math.min(pad, Math.max(w, h) * 0.05);
      c.shadowOffsetY = Math.min(pad * 0.28, h * 0.045);
      rounded(c, pad, pad, w, h, p.radius);
      c.fillStyle = "#13132a";
      c.fill();
      c.restore();
    }
    rounded(c, pad, pad, w, h, p.radius);
    c.clip();
  }
  c.drawImage(layer, pad, pad);
  layer.width = 0;
}
