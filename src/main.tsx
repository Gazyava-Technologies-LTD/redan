import { createRoot } from "react-dom/client";
import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Camera,
  ClipboardCheck,
  FolderOpen,
  Check,
  ChevronDown,
  Copy,
  Download,
  Monitor,
  AppWindow,
  Scan,
  ImagePlus,
  Settings as Gear,
} from "lucide-react";
import { example } from "./canvas/sample";
import { frame, loadImage, output, scan } from "./io";
import {
  initial,
  native,
  empty,
  defaults,
  type Preferences,
  type Edits,
  type Shot,
  type Polish,
} from "./model";
import { Inspector } from "./windows/Inspector";
import { Stage } from "./windows/Stage";
import { Settings } from "./windows/Settings";
import { Capture } from "./windows/Capture";

import "@fontsource-variable/inter/index.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "./style.css";

function clipboardMessage(code: string) {
  const messages: Record<string, string> = {
    empty: "Copy an image first",
    large: "Image too large · Clipboard unchanged",
    failed: "Clipboard operation failed",
    ocr: "OCR failed · Clipboard unchanged",
    changed: "Clipboard changed · Skipped replacement",
    rules: "Check your blocklist · Clipboard unchanged",
    unreadable: "No text recognized · Clipboard unchanged",
    "0": "No matches · Clipboard unchanged",
  };
  return (
    messages[code] ??
    "Clipboard updated · " +
      code +
      " area" +
      (code === "1" ? "" : "s") +
      " masked"
  );
}
function appearance(v: Preferences, sample = false): Polish {
  const { frame, pad, radius, shadow, bg, style, labels } = v;
  return {
    frame: frame || (sample && !v.frameConfigured),
    pad,
    radius,
    shadow,
    bg,
    style,
    labels,
  };
}
function Editor() {
  const [shot, set] = useState<Shot>(),
    [polish, style] = useState(initial),
    [strict, flip] = useState(false);
  const [config, prefs] = useState(defaults),
    [settings, open] = useState(false),
    [menu, show] = useState(false),
    [dest, folderMenu] = useState(false);
  const [history, record] = useState([empty]),
    [index, go] = useState(0);
  const [focus, jump] = useState<{ i: number }>(),
    [toast, tell] = useState(""),
    [busy, lock] = useState(false);
  const file = useRef<HTMLInputElement>(null),
    target = useRef<HTMLCanvasElement>(null);
  const generation = useRef(0),
    timer = useRef(0),
    closing = useRef(0);
  const [cropping, editing] = useState(false);
  const edits = history[index];
  const queue = useRef(Promise.resolve());
  const delayed = useRef(0);
  function persist(v: Preferences) {
    clearTimeout(delayed.current);
    if (!native) return Promise.resolve();
    const write = queue.current.then(() =>
      invoke<void>("configure", { settings: v }),
    );
    queue.current = write.catch(() => {});
    return write;
  }
  function remember(patch: Partial<Preferences>) {
    const next = { ...config, ...patch };
    prefs(next);
    clearTimeout(delayed.current);
    delayed.current = window.setTimeout(() => {
      void persist(next).catch((e) => notify(String(e)));
    }, 180);
  }
  function adjust(patch: Partial<Polish>) {
    style({ ...polish, ...patch });
    if (["frame", "pad", "radius", "shadow", "bg"].some((k) => k in patch))
      remember({ frameConfigured: true, frame: polish.frame, ...patch });
    else remember(patch);
  }
  function notify(message: string) {
    tell(message);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => tell(""), 3400);
  }
  const commit = (next: Edits) => {
    record([...history.slice(0, index + 1), next]);
    go(index + 1);
  };
  const undo = index ? () => go(index - 1) : undefined,
    redo = index < history.length - 1 ? () => go(index + 1) : undefined;
  const toggle = (i: number) =>
    commit({
      ...edits,
      disabled: edits.disabled.includes(i)
        ? edits.disabled.filter((x) => x !== i)
        : [...edits.disabled, i],
    });
  function reset() {
    clearTimeout(closing.current);
    show(false);
    folderMenu(false);
    editing(false);
    open(false);
    go(0);
    record([empty]);
    jump(undefined);
    style(appearance(config, true));
    return ++generation.current;
  }
  async function demo() {
    // Release the working capture before resetting its masks and annotations.
    set(undefined);
    const id = reset(),
      sample = await example();
    if (generation.current === id) set(sample);
  }
  async function image(source: Promise<HTMLCanvasElement>, captured?: number) {
    try {
      const img = await source;
      const id = reset();
      style(appearance(config));
      set({ image: img, hits: [], scanning: true });
      const result = await scan(img, captured);
      if (generation.current === id) set(result);
    } catch (e) {
      notify(String(e));
    }
  }
  async function configure(next: Preferences) {
    await persist(next);
    prefs(next);
    if (next.style !== config.style) style({ ...polish, style: next.style });
    const detectionChanged = (
      [
        "email",
        "cards",
        "ipv4",
        "ipv6",
        "paths",
        "identifiers",
        "literals",
        "patterns",
        "bleed",
      ] as const
    ).some((k) => config[k] !== next[k]);
    if (detectionChanged && shot && !shot.sample && native) {
      const id = ++generation.current;
      set({ ...shot, scanning: true });
      const result = await scan(shot.image);
      if (generation.current === id) {
        record(
          history.map((h) => ({ ...h, disabled: [], adjusted: undefined })),
        );
        jump(undefined);
        set(result);
      }
    }
  }
  async function destination(reset = false) {
    folderMenu(false);
    try {
      const folder = reset ? "" : await invoke<string | null>("choose_folder");
      if (folder === null) return;
      await configure({ ...config, folder });
      notify(
        folder ? "Screenshot folder updated" : "Redan will ask where to save",
      );
    } catch (e) {
      notify(String(e));
    }
  }
  async function action(mode: string) {
    clearTimeout(closing.current);
    show(false);
    if (mode === "sanitize") {
      if (native)
        try {
          notify("Scanning clipboard…");
          await invoke("sanitize");
        } catch (e) {
          notify(String(e));
        }
      return;
    }
    if (mode === "open") return;
    if (mode === "settings") {
      open(true);
      return;
    }
    if (mode === "captureError") {
      notify("Could not capture that window. Try dragging a region.");
      return;
    }
    if (mode === "import") {
      file.current?.click();
      return;
    }
    if (!native) {
      try {
        const media = await navigator.mediaDevices.getDisplayMedia({
          video: true,
          audio: false,
        });
        try {
          const v = document.createElement("video");
          v.srcObject = media;
          await v.play();
          const c = document.createElement("canvas");
          c.width = v.videoWidth;
          c.height = v.videoHeight;
          c.getContext("2d")!.drawImage(v, 0, 0);
          void image(Promise.resolve(c));
        } finally {
          media.getTracks().forEach((t) => t.stop());
        }
      } catch {
        notify("Capture cancelled or unavailable. You can also open an image.");
      }
      return;
    }
    try {
      await invoke("capture", { mode });
    } catch (e) {
      notify(String(e));
    }
  }
  async function send(copy: boolean) {
    if (
      !shot ||
      !target.current ||
      shot.scanning ||
      busy ||
      settings ||
      cropping
    )
      return;
    if (
      shot.error &&
      native &&
      !window.confirm(
        "Automatic detection failed. Have you manually checked and redacted this image for export?",
      )
    )
      return;
    lock(true);
    try {
      const id = generation.current;
      if (await output(target.current, copy)) {
        notify(
          copy
            ? "Copied to clipboard"
            : config.folder
              ? "Saved to " + config.folder
              : "PNG saved",
        );
        if (copy && native && id === generation.current) {
          closing.current = window.setTimeout(() => {
            void invoke("dismiss");
            void demo();
          }, 680);
        }
      }
    } catch (e) {
      notify(String(e));
    } finally {
      lock(false);
    }
  }
  const callbacks = useRef({ action, image, demo });
  callbacks.current = { action, image, demo };
  useEffect(() => {
    void demo();
    if (!native) return;
    invoke<[Preferences, boolean, boolean, boolean]>("preferences").then(
      ([v, ok, clipboardOk, portal]) => {
        prefs(v);
        style(appearance(v, true));
        flip(v.strict);
        if (portal) return;
        if (v.sanitizeEnabled && !clipboardOk) {
          notify("Clipboard shortcut unavailable. Change it in Settings.");
          return;
        }
        if (!v.shortcutEnabled) return;
        if (!ok) notify("Shortcut unavailable. Choose another in Settings.");
        else if (v.shortcut !== defaults.shortcut)
          notify(
            "Capture shortcut · " +
              v.shortcut.replace(
                "CommandOrControl",
                navigator.platform.includes("Mac") ? "Cmd" : "Ctrl",
              ),
          );
      },
    );
    const subs = [
      listen<string>("action", (e) => callbacks.current.action(e.payload)),
      listen("shortcut-unavailable", () =>
        notify("Desktop shortcuts unavailable. Use Capture or the tray menu."),
      ),
      listen<number>("captured", (e) =>
        callbacks.current.image(frame(), e.payload),
      ),
      listen<string>("sanitize-result", (e) =>
        notify(clipboardMessage(e.payload)),
      ),
      listen("discard", () => callbacks.current.demo()),
    ];
    return () => subs.forEach((s) => s.then((unsub) => unsub()));
  }, []);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (e.key === "Escape") {
        open(false);
        show(false);
        folderMenu(false);
        return;
      }
      if (settings || busy || cropping) return;
      const k = e.key.toLowerCase();
      if (e.metaKey || e.ctrlKey) {
        if (k === "z") (e.shiftKey ? redo : undo)?.();
        else if (k === "y") redo?.();
        else if (k === "s") void send(false);
        else if (k === "c") void send(true);
        else if (k === "o") void action("import");
        else return;
      } else if (k === "enter") void send(true);
      else return;
      e.preventDefault();
    }
    function paste(e: ClipboardEvent) {
      const item = e.clipboardData?.files[0];
      if (!settings && item) void image(loadImage(item));
    }
    window.addEventListener("keydown", key);
    window.addEventListener("paste", paste);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("paste", paste);
    };
  });
  const disabled = !shot || !!shot.scanning || busy || cropping;
  return (
    <div
      className="app"
      data-theme={config.theme}
      onPointerDown={(e) => {
        if (!(e.target as HTMLElement).closest(".captureMenu")) show(false);
        if (!(e.target as HTMLElement).closest(".saveGroup")) folderMenu(false);
      }}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        const f = e.dataTransfer.files[0];
        if (f && !settings) void image(loadImage(f));
      }}
    >
      <header>
        <div className="brand">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <g transform="rotate(-12 12 12)">
              <rect x="2" y="3" width="20" height="4.5" rx="1" />
              <rect x="2" y="10" width="15" height="4.5" rx="1" />
              <rect x="2" y="17" width="20" height="4.5" rx="1" />
            </g>
          </svg>
          Redan
        </div>
        <div className="captureMenu">
          <button
            className="btn"
            aria-expanded={menu}
            onClick={() => show(!menu)}
          >
            <Camera />
            Capture
            <ChevronDown size={15} />
          </button>
          {menu && (
            <div className="menu">
              {native ? (
                <>
                  <button
                    onClick={() => action("region")}
                    title={
                      config.shortcutEnabled
                        ? config.shortcut
                        : "Capture region"
                    }
                  >
                    <Scan />
                    Capture region
                  </button>
                  <button onClick={() => action("window")}>
                    <AppWindow />
                    Capture window
                  </button>
                  <button onClick={() => action("screen")}>
                    <Monitor />
                    Capture screen
                  </button>
                  <button
                    title={
                      config.sanitizeEnabled
                        ? config.sanitizeShortcut
                        : "Mask clipboard image in place"
                    }
                    onClick={() => action("sanitize")}
                  >
                    <ClipboardCheck />
                    Sanitize clipboard
                  </button>
                </>
              ) : (
                <button onClick={() => action("screen")}>
                  <Monitor />
                  Choose screen or window
                </button>
              )}
              <button onClick={() => action("import")}>
                <ImagePlus />
                Open image…
              </button>
            </div>
          )}
        </div>
        <input
          type="file"
          hidden
          ref={file}
          accept="image/png,image/jpeg,image/webp"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void image(loadImage(f));
            e.target.value = "";
          }}
        />
        <button
          className="icon ml-auto"
          title="Settings"
          aria-label="Settings"
          onClick={() => open(true)}
        >
          <Gear />
        </button>
        <div className="saveGroup">
          <button
            disabled={disabled}
            className="btn"
            onClick={() => send(false)}
            aria-label="Save PNG"
            title={
              "Save PNG (Ctrl+S)" + (config.folder ? " · " + config.folder : "")
            }
          >
            <Download />
            Save
          </button>
          <button
            className="btn"
            aria-label="Screenshot folder"
            title="Screenshot folder"
            aria-expanded={dest}
            onClick={() => folderMenu(!dest)}
          >
            <ChevronDown />
          </button>
          {dest && (
            <div className="menu destination">
              <h3>Screenshot folder</h3>
              {config.folder && <p>{config.folder}</p>}
              <button disabled={!native} onClick={() => destination()}>
                <FolderOpen />
                {config.folder ? "Change folder…" : "Choose folder…"}
              </button>
              <button
                disabled={!config.folder}
                onClick={() => destination(true)}
              >
                {!config.folder ? <Check /> : <span className="w-5" />}Ask each
                time
              </button>
              {!native && (
                <p>Folder selection is available in Redan desktop.</p>
              )}
            </div>
          )}
        </div>
        <button
          disabled={disabled}
          className="btn primary"
          onClick={() => send(true)}
          aria-label="Copy image"
          title="Copy image (Enter)"
        >
          <Copy />
          Copy
        </button>
      </header>
      {shot && (
        <>
          <Stage
            color={config.stroke}
            paint={(stroke) => remember({ stroke })}
            editing={editing}
            {...{
              shot,
              edits,
              strict,
              commit,
              toggle,
              undo,
              redo,
              target,
              focus,
            }}
            p={polish}
          />
          {!cropping && (
            <Inspector
              key={generation.current}
              {...{ shot, edits, strict, toggle }}
              p={polish}
              update={adjust}
              flip={() => {
                flip(!strict);
                remember({ strict: !strict });
              }}
              jump={(i) => jump({ i })}
            />
          )}
        </>
      )}
      {settings && (
        <Settings value={config} save={configure} close={() => open(false)} />
      )}
      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
      )}
    </div>
  );
}
const notice = new URLSearchParams(location.search).get("notice");
const mode = new URLSearchParams(location.search).get("mode");
createRoot(document.getElementById("root")!).render(
  notice ? (
    <div className="clipboardNote">
      <ClipboardCheck />
      {clipboardMessage(notice)}
    </div>
  ) : mode ? (
    <Capture mode={mode} />
  ) : (
    <Editor />
  ),
);
