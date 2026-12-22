import { canvas } from "./render";
import type { Shot, Hit } from "../model";

export async function example(): Promise<Shot> {
  await document.fonts.load('400 30px "JetBrains Mono"');
  await document.fonts.load('500 24px "Inter Variable"');
  const image = canvas(1200, 764),
    c = image.getContext("2d")!;
  c.fillStyle = "#1b1c26";
  c.fillRect(0, 0, 1200, 764);
  c.fillStyle = "#252631";
  c.fillRect(0, 0, 1200, 86);
  c.fillStyle = "#363744";
  c.fillRect(0, 85, 1200, 1);
  ["#ff605b", "#ffbd44", "#27c941"].forEach((v, i) => {
    c.fillStyle = v;
    c.beginPath();
    c.arc(47 + i * 37, 43, 11, 0, Math.PI * 2);
    c.fill();
  });
  c.fillStyle = "#529bfa";
  c.beginPath();
  c.roundRect(516, 28, 29, 29, 4);
  c.fill();
  c.font = "bold 17px sans-serif";
  c.fillStyle = "#171922";
  c.fillText("TS", 522, 54);
  c.fillStyle = "#d2d3e1";
  c.font = '500 25px "Inter Variable"';
  c.fillText("config.ts", 558, 52);
  const key = "#91bafa",
    str = "#a4dfb0",
    pun = "#d0d2e2",
    kw = "#ce99fa",
    num = "#f9b679",
    note = "#83879d";
  const hits: Hit[] = [];
  type Part = [string, string?, string?];
  const rows: Part[][] = [
    [["// Production configuration", note]],
    [["export const ", kw], ["config", key], [" = {"]],
    [["  apiUrl", key], [": "], ["'https://api.orbit.dev'", str], [","]],
    [
      ["  apiKey", key],
      [": "],
      ["'", str],
      ["sk-demo-1234567890abcdef", str, "API KEY"],
      ["'", str],
      [","],
    ],
    [],
    [["  database", key], [": {"]],
    [
      ["    host", key],
      [": "],
      ["'", str],
      ["192.168.100.24", str, "IP"],
      ["'", str],
      [","],
    ],
    [["    port", key], [": "], ["5432", num], [","]],
    [["  },"]],
    [],
    [
      ["  adminEmail", key],
      [": "],
      ["'", str],
      ["alex@orbit.dev", str, "EMAIL"],
      ["'", str],
      [","],
    ],
    [["  debug", key], [": "], ["false", num], [","]],
    [["};"]],
  ];
  c.font = '31px "JetBrains Mono"';
  rows.forEach((row, i) => {
    const y = 150 + i * 46.5;
    c.textAlign = "right";
    c.fillStyle = "#606478";
    c.fillText("" + (i + 1), 78, y);
    c.textAlign = "left";
    let x = 124;
    for (const [text, color, kind] of row) {
      c.fillStyle = color ?? pun;
      c.fillText(text, x, y);
      const width = c.measureText(text).width;
      if (kind)
        hits.push({ x: x - 3, y: y - 31, width: width + 6, height: 39, kind });
      x += width;
    }
  });
  return { image, hits, sample: true };
}
