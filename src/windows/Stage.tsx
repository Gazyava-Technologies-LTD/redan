import { useState, useRef, useLayoutEffect, type RefObject } from "react";
import {
  MousePointer2,
  Hand,
  MoveUpRight,
  Square,
  Undo2,
  Redo2,
  Minus,
  Plus,
  Maximize,
  Scan,
  Blend,
  Crop,
  Check,
  X,
} from "lucide-react";
import {
  contains,
  adjustedHits,
  type Rect,
  region,
  type Mark,
  type Tool,
  type Point,
  type Shot,
  type Edits,
  type Polish,
} from "../model";
import { render } from "../canvas/render";
import {
  bounded,
  transform,
  moveMask,
  intersect,
  corners,
  type Gesture,
  type Corner,
} from "../canvas/geometry";
const tools = {
  Select: MousePointer2,
  Pan: Hand,
  Crop,
  Redact: Blend,
  Arrow: MoveUpRight,
  Box: Square,
};
type Props = {
  color: string;
  paint: (color: string) => void;
  editing: (on: boolean) => void;
  shot: Shot;
  edits: Edits;
  p: Polish;
  strict: boolean;
  commit: (e: Edits) => void;
  toggle: (i: number) => void;
  undo?: () => void;
  redo?: () => void;
  target: RefObject<HTMLCanvasElement | null>;
  focus?: { i: number };
};
export function Stage({
  color,
  paint,
  editing,
  shot,
  edits,
  p,
  strict,
  commit,
  toggle,
  undo,
  redo,
  target,
  focus,
}: Props) {
  const bounds = useRef<HTMLDivElement>(null);
  const preview = useRef<HTMLCanvasElement>(null);
  const [space, resize] = useState({ w: 0, h: 0, ratio: devicePixelRatio });
  const { ratio } = space;
  const [tool, choose] = useState<Tool>("Select");
  const [crop, setCrop] = useState<Rect>();
  const [selected, select] = useState<number>();
  const [pending, update] = useState<Edits>();
  const gesture = useRef<Gesture | null>(null);
  const cropStart = useRef<Point | null>(null);
  const view = edits.crop ?? {
    x: 0,
    y: 0,
    width: shot.image.width,
    height: shot.image.height,
  };
  const live = pending ?? edits;
  const hits = adjustedHits(shot, live);
  const masks = hits
    .filter((h) => strict || !h.strict)
    .map((h) => ({ index: h.i, rect: intersect(h, view) }));
  live.marks.forEach((m, i) => {
    if (m.tool === "Redact")
      masks.push({ index: -1 - i, rect: intersect(region(m.a, m.b), view) });
  });
  const masksAt = (p: Point) =>
    masks
      .slice()
      .reverse()
      .find((m) => contains(m.rect, p));
  const [pan, move] = useState({ x: 0, y: 0 }),
    [zoom, scale] = useState(0);
  const [mark, draft] = useState<Mark>(),
    [hover, highlight] = useState<number>();
  const drag = useRef<Point | null>(null);
  const pad = p.frame ? p.pad : 0,
    w = view.width + 2 * pad,
    h = view.height + 2 * pad;
  // Zoom is relative to physical pixels. Keep one image pixel per display
  // pixel whenever a capture fits, including on mixed-scale monitors.
  const fit = Math.min(
    (space.w * ratio) / w,
    (space.h * ratio) / h,
    shot.sample ? 1.3 : 1,
  );
  const z = (zoom || fit) / ratio;
  const pw = Math.max(1, Math.round(w * z * ratio)),
    ph = Math.max(1, Math.round(h * z * ratio));
  const actual = () => {
    scale(1);
    move({ x: 0, y: 0 });
  };
  const reset = () => {
    scale(0);
    move({ x: 0, y: 0 });
  };
  const change = (amount: number) => {
    const next = Math.min(6, Math.max(fit / 3, z * ratio * amount));
    scale(next);
    move({ x: (pan.x * next) / (z * ratio), y: (pan.y * next) / (z * ratio) });
  };
  useLayoutEffect(() => {
    function measure() {
      const rect = bounds.current!.getBoundingClientRect();
      resize({ w: rect.width, h: rect.height, ratio: devicePixelRatio });
    }
    const observer = new ResizeObserver(measure);
    observer.observe(bounds.current!);
    window.addEventListener("resize", measure);
    const key = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || document.querySelector(".dialog"))
        return;
      if (e.key === "1") {
        e.preventDefault();
        actual();
      }
      if (e.key === "0") {
        e.preventDefault();
        reset();
      }
    };
    window.addEventListener("keydown", key);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", measure);
      window.removeEventListener("keydown", key);
    };
  }, []);
  useLayoutEffect(() => {
    reset();
    highlight(undefined);
    select(undefined);
    setCrop(undefined);
    cancelDrag();
    editing(false);
    choose("Select");
  }, [shot.image, edits.crop]);
  function leaveCrop(apply: boolean) {
    if (apply && crop && crop.width && crop.height) commit({ ...edits, crop });
    cancelDrag();
    setCrop(undefined);
    choose("Select");
    editing(false);
  }
  useLayoutEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (document.querySelector(".dialog")) return;
      if (e.key === "Escape") {
        leaveCrop(false);
        select(undefined);
        highlight(undefined);
      }
      if (tool === "Crop" && e.key === "Enter") {
        e.preventDefault();
        e.stopImmediatePropagation();
        leaveCrop(true);
      }
      if (
        tool === "Select" &&
        selected !== undefined &&
        (e.key === "Delete" || e.key === "Backspace")
      ) {
        e.preventDefault();
        if (selected < 0)
          commit({
            ...edits,
            marks: edits.marks.filter((_, i) => i !== -selected - 1),
          });
        else toggle(selected);
        select(undefined);
        highlight(undefined);
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  });
  useLayoutEffect(() => {
    select(undefined);
    update(undefined);
  }, [edits]);
  useLayoutEffect(() => {
    const hit = focus && hits[focus.i];
    if (!hit || !focus) return;
    const k = Math.min(4, Math.max(fit, (space.w * ratio * 0.65) / hit.width));
    scale(k);
    move({
      x: ((view.width / 2 + view.x - hit.x - hit.width / 2) * k) / ratio,
      y: ((view.height / 2 + view.y - hit.y - hit.height / 2) * k) / ratio,
    });
    choose("Select");
    highlight(focus.i);
    select(focus.i);
    editing(false);
    setCrop(undefined);
  }, [focus]);
  useLayoutEffect(() => {
    render(
      target.current!,
      shot,
      p,
      mark ? { ...edits, marks: [...edits.marks, mark] } : live,
      strict,
    );
  }, [target, shot, p, live, mark, strict]);
  useLayoutEffect(() => {
    const el = preview.current!,
      src = target.current!;
    // Downsample once with a high-quality filter at the display's exact
    // resolution. Keep the full export surface separate from the preview.
    el.width = Math.min(pw, w);
    el.height = Math.min(ph, h);
    const ctx = el.getContext("2d")!;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(src, 0, 0, el.width, el.height);
    el.style.imageRendering = pw > w ? "pixelated" : "auto";
  }, [target, shot, p, live, mark, strict, pw, ph, w, h]);
  useLayoutEffect(() => {
    const el = preview.current!;
    const box = bounds.current!.getBoundingClientRect();
    el.parentElement!.style.left =
      Math.round((box.left + space.w / 2 + pan.x) * ratio - pw / 2) / ratio -
      box.left +
      "px";
    el.parentElement!.style.top =
      Math.round((box.top + space.h / 2 + pan.y) * ratio - ph / 2) / ratio -
      box.top +
      "px";
  }, [pw, ph, space, ratio, pan]);
  function position(e: React.PointerEvent) {
    const r = preview.current!.getBoundingClientRect();
    return {
      x: ((e.clientX - r.left) * w) / r.width - pad + view.x,
      y: ((e.clientY - r.top) * h) / r.height - pad + view.y,
    };
  }
  const point = (e: React.PointerEvent) => {
    const a = position(e);
    return {
      x: bounded(a.x, view.x, view.x + view.width),
      y: bounded(a.y, view.y, view.y + view.height),
    };
  };
  function down(e: React.PointerEvent) {
    if (shot.scanning || (e.button !== 0 && e.button !== 1)) return;
    const corner = (e.target as HTMLElement).dataset.corner as
      Corner | undefined;
    const a = point(e);
    e.currentTarget.setPointerCapture(e.pointerId);
    if (tool === "Pan" || e.button === 1) {
      drag.current = { x: e.clientX - pan.x, y: e.clientY - pan.y };
      return;
    }
    if (tool === "Crop") {
      if (crop && (corner || contains(crop, a)))
        gesture.current = { index: 0, rect: crop, start: a, corner };
      else {
        cropStart.current = a;
        setCrop(undefined);
      }
    } else if (tool === "Select") {
      const hit = corner
        ? masks.find((m) => m.index === (hover ?? selected))
        : masksAt(position(e));
      select(hit?.index);
      highlight(hit?.index);
      if (hit) gesture.current = { ...hit, start: a, corner };
    } else
      draft({
        tool,
        a,
        b: a,
        color,
        size: Math.max(2, Math.round(Math.max(w, h) / 200)),
      });
  }
  function motion(e: React.PointerEvent) {
    const b = point(e);
    if (drag.current)
      move({ x: e.clientX - drag.current.x, y: e.clientY - drag.current.y });
    else if (gesture.current) {
      const g = gesture.current;
      const r = transform(g, b, view);
      if (tool === "Crop") setCrop(r);
      else update(moveMask(edits, g.index, r));
    } else if (cropStart.current) setCrop(region(cropStart.current, b));
    else if (mark) draft({ ...mark, b });
    else if (!(e.target as HTMLElement).dataset.corner)
      highlight(tool === "Select" ? masksAt(position(e))?.index : undefined);
  }
  function cancelDrag() {
    gesture.current = null;
    drag.current = null;
    cropStart.current = null;
    draft(undefined);
    update(undefined);
  }
  function up(e: React.PointerEvent) {
    const b = point(e),
      g = gesture.current;
    if (g) {
      const r = transform(g, b, view);
      if (tool === "Crop") setCrop(r);
      else if (Math.hypot(g.start.x - b.x, g.start.y - b.y) * z >= 2)
        commit(moveMask(edits, g.index, r));
      else if (!g.corner && g.index >= 0) toggle(g.index);
    } else if (cropStart.current) {
      const r = region(cropStart.current, b);
      setCrop(r.width && r.height ? r : undefined);
    } else if (mark) {
      const r = region(mark.a, b);
      if (
        (r.width > 1 && r.height > 1) ||
        (mark.tool === "Arrow" && r.width + r.height > 3)
      ) {
        commit({ ...edits, marks: [...edits.marks, { ...mark, b }] });
        if (mark.tool === "Redact") {
          choose("Select");
          highlight(-1 - edits.marks.length);
        }
      }
    }
    cancelDrag();
  }
  const coords = (r: Rect) => ({
    left: ((r.x - view.x + pad) * pw) / ratio / w,
    top: ((r.y - view.y + pad) * ph) / ratio / h,
    width: (r.width * pw) / ratio / w,
    height: (r.height * ph) / ratio / h,
  });
  const active =
    tool === "Crop"
      ? crop
      : tool === "Select"
        ? masks.find((m) => m.index === (hover ?? selected))?.rect
        : undefined;
  return (
    <main>
      <canvas ref={target} hidden data-output="true" />
      <div className="toolbar" role="toolbar" aria-label="Edit">
        {(Object.keys(tools) as Tool[]).map((k) => {
          const Icon = tools[k];
          return (
            <button
              key={k}
              className="icon"
              title={k}
              aria-label={k}
              aria-pressed={tool === k}
              onClick={() => {
                const next = k === "Crop" && tool === "Crop" ? "Select" : k;
                choose(next);
                editing(next === "Crop");
                setCrop(undefined);
                select(undefined);
                highlight(undefined);
              }}
            >
              {k === "Redact" ? <i className="barIcon" /> : <Icon />}
            </button>
          );
        })}
        {(tool === "Box" || tool === "Arrow") && (
          <input
            className="strokePicker"
            title="Stroke color"
            type="color"
            value={color}
            onChange={(e) => paint(e.target.value)}
          />
        )}
        <em />
        <button className="icon" title="Undo" disabled={!undo} onClick={undo}>
          <Undo2 />
        </button>
        <button className="icon" title="Redo" disabled={!redo} onClick={redo}>
          <Redo2 />
        </button>
      </div>
      <div
        className="viewport"
        onWheel={(e) => change(e.deltaY > 0 ? 0.9 : 1.1)}
        onPointerDown={down}
        onPointerMove={motion}
        onPointerUp={up}
        onPointerCancel={cancelDrag}
        onPointerLeave={() => {
          if (!gesture.current) highlight(undefined);
        }}
        style={{
          cursor:
            tool === "Pan"
              ? "grab"
              : tool === "Select"
                ? hover !== undefined
                  ? "move"
                  : "default"
                : "crosshair",
        }}
      >
        <div className="fit" ref={bounds}>
          <div
            className={"art " + (p.bg === 6 && p.frame ? "checker" : "")}
            style={{
              width: pw / ratio,
              height: ph / ratio,
            }}
          >
            <canvas ref={preview} aria-label="Screenshot preview" />
            {masks
              .filter(
                (m) =>
                  live.disabled.includes(m.index) &&
                  m.rect.width &&
                  m.rect.height,
              )
              .map((m) => (
                <i
                  key={m.index}
                  className="outlineHit visibleHit"
                  style={coords(m.rect)}
                />
              ))}
            {active && active.width > 0 && active.height > 0 && (
              <div
                className={"selectionBox " + (tool === "Crop" ? "cut" : "")}
                style={coords(active)}
              >
                {corners.map((c) => (
                  <i key={c} data-corner={c} className={"corner " + c} />
                ))}
              </div>
            )}
            {shot.scanning && <div className="cover">Scanning locally…</div>}
          </div>
        </div>
      </div>
      {tool === "Crop" && (
        <div className="cropActions">
          <span>
            {crop ? crop.width + " × " + crop.height + " px" : "Drag to crop"}
          </span>
          <button title="Cancel crop (Esc)" onClick={() => leaveCrop(false)}>
            <X />
            Cancel
          </button>
          <button
            disabled={!crop?.width || !crop?.height}
            onClick={() => leaveCrop(true)}
          >
            <Check />
            Apply crop
          </button>
        </div>
      )}
      <div className="bottom">
        <div className="zoom">
          <button title="Zoom out" className="icon" onClick={() => change(0.8)}>
            <Minus />
          </button>
          <button title="Actual size (Ctrl+1)" onClick={actual}>
            {Math.round(z * ratio * 100)}%
          </button>
          <button className="icon" title="Zoom in" onClick={() => change(1.25)}>
            <Plus />
          </button>
          <em />
          <button title="Fit to view (Ctrl+0)" className="icon" onClick={reset}>
            <Maximize />
          </button>
        </div>
        <span>
          <Scan />
          {w} × {h} px
        </span>
      </div>
    </main>
  );
}
