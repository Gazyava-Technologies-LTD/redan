import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Scan, AppWindow, Monitor, X } from "lucide-react";
import { frame } from "../io";
import { contains, region, type Rect, type Point } from "../model";
type Area = Rect & { id?: number };
export function Capture({ mode: initialMode }: { mode: string }) {
  const portal = new URLSearchParams(location.search).has("portal");
  const [ratio, aspect] = useState(0);
  const [mode, choose] = useState(initialMode);
  const [drawing, draw] = useState(false);
  const ref = useRef<HTMLCanvasElement>(null);
  const areas = useRef<Area[]>([]);
  const origin = useRef<Point | null>(null);
  const [selection, set] = useState<Area>();
  const full = () => ({
    x: 0,
    y: 0,
    width: ref.current!.width,
    height: ref.current!.height,
  });
  const done = async (area?: Area) => invoke("finish", { area: area ?? null });
  useEffect(() => {
    const unlisten = listen<string>("capture-mode", (e) => choose(e.payload));
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") void done();
      if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement))
        void done(full());
    };
    window.addEventListener("keydown", key);
    frame()
      .then(async (image) => {
        const c = ref.current!;
        c.width = image.width;
        c.height = image.height;
        aspect(image.width / image.height);
        c.getContext("2d")!.drawImage(image, 0, 0);
        areas.current = await invoke<Area[]>("reveal");
        if (mode === "screen") set(full());
      })
      .catch(() => done());
    return () => {
      window.removeEventListener("keydown", key);
      void unlisten.then((f) => f());
    };
  }, []);
  useEffect(() => {
    set(mode === "screen" ? full() : undefined);
  }, [mode]);
  const pos = (e: React.PointerEvent) => {
    const canvas = ref.current!;
    const box = canvas.getBoundingClientRect();
    return {
      x: Math.round(
        Math.max(0, Math.min(1, (e.clientX - box.left) / box.width)) *
          canvas.width,
      ),
      y: Math.round(
        Math.max(0, Math.min(1, (e.clientY - box.top) / box.height)) *
          canvas.height,
      ),
    };
  };
  const find = (p: Point) =>
    mode === "screen" ? full() : areas.current.find((a) => contains(a, p));
  const w = ref.current?.width || 1,
    h = ref.current?.height || 1;
  return (
    <div
      className="capture"
      onContextMenu={(e) => {
        e.preventDefault();
        void done();
      }}
      onPointerCancel={() => {
        origin.current = null;
        draw(false);
        set(undefined);
      }}
      onPointerDown={(e) => {
        if (e.button === 0) {
          e.currentTarget.setPointerCapture(e.pointerId);
          origin.current = pos(e);
          draw(true);
        }
      }}
      onPointerMove={(e) => {
        const p = pos(e);
        set(
          origin.current && mode === "region"
            ? region(origin.current, p)
            : find(p),
        );
      }}
      onPointerUp={(e) => {
        if (!origin.current) return;
        const p = pos(e),
          r = region(origin.current, p);
        origin.current = null;
        draw(false);
        const area =
          mode === "region" && r.width > 2 && r.height > 2 ? r : find(p);
        if (area) void done(area);
      }}
    >
      <div
        style={
          portal && ratio
            ? {
                position: "absolute",
                inset: 0,
                margin: "auto",
                width: `min(100vw, ${100 * ratio}vh)`,
                height: `min(100vh, ${100 / ratio}vw)`,
              }
            : { position: "absolute", inset: 0 }
        }
      >
        <canvas ref={ref} />
        <div
          className="selection"
          style={
            selection
              ? {
                  left: (selection.x / w) * 100 + "%",
                  top: (selection.y / h) * 100 + "%",
                  width: (selection.width / w) * 100 + "%",
                  height: (selection.height / h) * 100 + "%",
                }
              : { width: 0, height: 0 }
          }
        />
      </div>
      {!drawing && (
        <nav
          className="snip"
          aria-label="Capture tools"
          onPointerDown={(e) => e.stopPropagation()}
          onPointerUp={(e) => e.stopPropagation()}
          onPointerMove={(e) => e.stopPropagation()}
        >
          {(
            [
              ["region", "Region", Scan],
              ["window", "Window", AppWindow],
              ["screen", "Full screen", Monitor],
            ] as const
          )
            .filter(([key]) => !portal || key !== "window")
            .map(([key, label, Icon]) => (
              <button
                key={key}
                aria-pressed={mode === key}
                title={label}
                onClick={(e) => {
                  e.currentTarget.blur();
                  choose(key);
                  if (!portal) void invoke("change_mode", { mode: key });
                }}
              >
                <Icon />
                {label}
              </button>
            ))}
          <em />
          <button
            title="Cancel (Esc)"
            aria-label="Cancel capture"
            onClick={() => void done()}
          >
            <X />
            <kbd>Esc</kbd>
          </button>
        </nav>
      )}
      {drawing && selection && (
        <span>
          {selection.width} × {selection.height}
        </span>
      )}
    </div>
  );
}
