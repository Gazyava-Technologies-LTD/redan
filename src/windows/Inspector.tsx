import { useState, useEffect } from "react";
import {
  ShieldCheck,
  ChevronUp,
  Check,
  Info,
  Layers,
  Eye,
  EyeOff,
  TriangleAlert,
} from "lucide-react";
import { backdrops, swatch } from "../canvas/render";
import {
  adjustedHits,
  overlaps,
  styles,
  type Polish,
  type Shot,
  type Edits,
} from "../model";
import { Switch } from "./Settings";
type Props = {
  shot: Shot;
  p: Polish;
  update: (patch: Partial<Polish>) => void;
  edits: Edits;
  strict: boolean;
  flip: () => void;
  jump: (i: number) => void;
  toggle: (i: number) => void;
};
export function Inspector({
  shot,
  p,
  update,
  edits,
  strict,
  flip,
  jump,
  toggle,
}: Props) {
  const [panel, expand] = useState<"redactions" | "frame" | null>(null);
  useEffect(() => {
    const outside = (e: PointerEvent) => {
      if (!(e.target as HTMLElement).closest("aside")) expand(null);
    };
    const close = (e: KeyboardEvent) => {
      if (e.key === "Escape") expand(null);
    };
    window.addEventListener("pointerdown", outside);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("keydown", close);
    };
  }, []);
  const visible = adjustedHits(shot, edits).filter(
    (h) => (!h.strict || strict) && (!edits.crop || overlaps(h, edits.crop)),
  );
  const count = visible.filter((h) => !edits.disabled.includes(h.i)).length;
  const range = (
    key: "pad" | "radius" | "shadow",
    title: string,
    max: number,
    unit = "px",
  ) => (
    <label className="adjust">
      {title}
      <input
        aria-label={title}
        type="range"
        min={0}
        max={max}
        value={p[key]}
        onChange={(e) => update({ [key]: Number(e.target.value) })}
        style={{
          background:
            "linear-gradient(to right,var(--accent) " +
            (p[key] / max) * 100 +
            "%,var(--border) 0)",
        }}
      />
      <span>
        {p[key]}
        {unit}
      </span>
    </label>
  );
  return (
    <aside>
      <button
        className={"badge " + (shot.error ? "error" : "")}
        title={shot.error || "Review redactions"}
        aria-expanded={panel === "redactions"}
        onClick={() => expand(panel === "redactions" ? null : "redactions")}
      >
        {shot.error ? <TriangleAlert /> : <ShieldCheck />}
        {shot.error
          ? "Review manually"
          : shot.scanning
            ? "Scanning…"
            : count + " secret" + (count === 1 ? "" : "s") + " redacted"}
        <ChevronUp />
      </button>
      <button
        className="frameBtn"
        aria-expanded={panel === "frame"}
        onClick={() => expand(panel === "frame" ? null : "frame")}
      >
        <Layers />
        Frame
        <ChevronUp />
      </button>
      {panel === "redactions" && (
        <section>
          <h2>Redactions</h2>
          {shot.error && <div role="alert">{shot.error}</div>}
          <div className="hits">
            {visible.map(({ kind, i }) => (
              <div className="between hit" key={i}>
                <button
                  onClick={() => {
                    jump(i);
                    expand(null);
                  }}
                >
                  #{i + 1}　{kind}
                </button>
                <button
                  className="icon"
                  title={
                    edits.disabled.includes(i)
                      ? "Hide sensitive text"
                      : "Reveal sensitive text"
                  }
                  onClick={() => toggle(i)}
                >
                  {edits.disabled.includes(i) ? <Eye /> : <EyeOff />}
                </button>
              </div>
            ))}
          </div>
          <div className="between strict">
            Strict mode{" "}
            <span
              className="mr-auto ml-1"
              title="Also flag long, unpredictable tokens that may be secrets"
            >
              <Info size={14} />
            </span>
            <Switch label="Strict mode" on={strict} change={flip} />
          </div>
          <div className="label">Redaction style</div>
          <div className="styles">
            {styles.map((style, i) => (
              <button
                key={style}
                aria-label={style}
                aria-pressed={style === p.style}
                onClick={() => update({ style })}
              >
                <span className={"sample s" + i}>
                  {i === 1 ? "API KEY" : ""}
                </span>
                {style}
              </button>
            ))}
          </div>
          {p.style === "Pill" && (
            <div className="between mt-4">
              Category labels
              <Switch
                label="Category labels"
                on={p.labels}
                change={() => update({ labels: !p.labels })}
              />
            </div>
          )}
        </section>
      )}
      {panel === "frame" && (
        <section>
          <h2>
            <Layers />
            Frame
            <div className="ml-auto flex">
              <Switch
                label="Frame"
                on={p.frame}
                change={() => update({ frame: !p.frame })}
              />
            </div>
          </h2>
          {p.frame ? (
            <>
              <div className="label">Background</div>
              <div className="swatches">
                {backdrops.map(([name], i) => (
                  <button
                    key={name}
                    title={name}
                    aria-label={name}
                    aria-pressed={p.bg === i}
                    className={i === 6 ? "checker" : ""}
                    style={{ background: swatch(i) }}
                    onClick={() => update({ bg: i })}
                  >
                    {p.bg === i && <Check size={18} strokeWidth={3} />}
                  </button>
                ))}
              </div>
              <div className="ranges">
                {range("pad", "Padding", 240)}
                {range("radius", "Corners", 80)}
                {range("shadow", "Shadow", 100, "%")}
              </div>
            </>
          ) : (
            <p>Raw image at original size</p>
          )}
        </section>
      )}
    </aside>
  );
}
