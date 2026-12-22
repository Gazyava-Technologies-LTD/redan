import { type Rect, type Point, type Edits, region } from "../model";
export const corners = ["nw", "ne", "sw", "se"] as const;
export type Corner = (typeof corners)[number];
export type Gesture = {
  index: number;
  rect: Rect;
  start: Point;
  corner?: Corner;
};
export const bounded = (v: number, min: number, max: number) =>
  Math.max(min, Math.min(max, v));
export function transform(
  { rect: r, start, corner }: Gesture,
  end: Point,
  limit: Rect,
): Rect {
  const dx = Math.round(end.x - start.x),
    dy = Math.round(end.y - start.y);
  if (!corner)
    return {
      ...r,
      x: bounded(r.x + dx, limit.x, limit.x + limit.width - r.width),
      y: bounded(r.y + dy, limit.y, limit.y + limit.height - r.height),
    };
  const x1 = r.x,
    y1 = r.y,
    x2 = x1 + r.width,
    y2 = y1 + r.height;
  const left = corner.endsWith("w"),
    top = corner.startsWith("n");
  return region(
    {
      x: left ? bounded(x1 + dx, limit.x, x2 - 1) : x1,
      y: top ? bounded(y1 + dy, limit.y, y2 - 1) : y1,
    },
    {
      x: left ? x2 : bounded(x2 + dx, x1 + 1, limit.x + limit.width),
      y: top ? y2 : bounded(y2 + dy, y1 + 1, limit.y + limit.height),
    },
  );
}
// Nonnegative indices identify OCR masks. Negative indices point to manual marks.
export function moveMask(edits: Edits, index: number, rect: Rect): Edits {
  const { x, y, width, height } = rect;
  if (index >= 0)
    return {
      ...edits,
      adjusted: { ...edits.adjusted, [index]: { x, y, width, height } },
    };
  return {
    ...edits,
    marks: edits.marks.map((m, i) =>
      i === -index - 1
        ? { ...m, a: { x, y }, b: { x: x + width, y: y + height } }
        : m,
    ),
  };
}
export function intersect(a: Rect, b: Rect) {
  const x = Math.max(a.x, b.x),
    y = Math.max(a.y, b.y);
  return {
    x,
    y,
    width: Math.max(0, Math.min(a.x + a.width, b.x + b.width) - x),
    height: Math.max(0, Math.min(a.y + a.height, b.y + b.height) - y),
  };
}
