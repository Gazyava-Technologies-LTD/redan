import { useState } from "react";
import { X, FolderOpen } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { themes, styles, native, type Preferences, type Style } from "../model";
export function Switch({
  label,
  on,
  change,
}: {
  label: string;
  on: boolean;
  change: () => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-label={label}
      aria-checked={on}
      onClick={change}
      className={"switch " + (on ? "on" : "")}
    >
      <i />
    </button>
  );
}
export function Settings({
  value,
  save,
  close,
}: {
  value: Preferences;
  save: (v: Preferences) => Promise<void>;
  close: () => void;
}) {
  const [draft, set] = useState(value),
    [error, warn] = useState("");
  const change = (fields: Partial<Preferences>) => set({ ...draft, ...fields });
  const [tab, select] = useState("General");
  const options = {
    email: "Email addresses",
    cards: "Payment cards",
    ipv4: "IPv4 addresses",
    ipv6: "IPv6 addresses",
    paths: "Path usernames",
    identifiers: "Scan IDs in Strict Mode",
  };
  return (
    <div
      className="scrim"
      data-theme={draft.theme}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <form
        className="dialog"
        role="dialog"
        aria-label="Settings"
        onSubmit={async (e) => {
          e.preventDefault();
          try {
            await save(draft);
            close();
          } catch (ex) {
            warn(String(ex));
          }
        }}
      >
        <div className="between">
          <h2>Settings</h2>
          <button className="icon" type="button" title="Close" onClick={close}>
            <X />
          </button>
        </div>
        <nav className="tabs">
          {["General", "Detection"].map((name) => (
            <button
              type="button"
              key={name}
              aria-pressed={tab === name}
              onClick={() => select(name)}
            >
              {name}
            </button>
          ))}
        </nav>
        {tab === "Detection" ? (
          <>
            <h3>Local detection</h3>
            <div className="grid grid-cols-2 gap-3">
              {(Object.keys(options) as (keyof typeof options)[]).map((k) => (
                <label className="flex items-center gap-2" key={k}>
                  <input
                    type="checkbox"
                    checked={draft[k]}
                    onChange={() => change({ [k]: !draft[k] })}
                  />
                  {options[k]}
                </label>
              ))}
            </div>
            <label className="between mt-4">
              Redaction bleed (px)
              <input
                type="number"
                min="0"
                max="12"
                required
                value={draft.bleed}
                onChange={(e) => change({ bleed: Number(e.target.value) })}
              />
            </label>
            <h3>Blocklist</h3>
            <div className="grid grid-cols-2 gap-3">
              <label>
                Plain text · one per line
                <textarea
                  spellCheck={false}
                  placeholder="Acme"
                  value={draft.literals}
                  onChange={(e) => change({ literals: e.target.value })}
                />
              </label>
              <label>
                Regex · one per line
                <textarea
                  spellCheck={false}
                  placeholder={"[a-z]+[.]corp[.]local"}
                  value={draft.patterns}
                  onChange={(e) => change({ patterns: e.target.value })}
                />
              </label>
            </div>
          </>
        ) : (
          <>
            <h3>Theme</h3>
            <div className="themes">
              {themes.map((name) => (
                <button
                  type="button"
                  key={name}
                  data-theme={name}
                  aria-pressed={name === draft.theme}
                  onClick={() => change({ theme: name })}
                >
                  <i />
                  <strong>{name}</strong>
                </button>
              ))}
            </div>
            <h3>Capture & export</h3>
            <div className="grid gap-3">
              <div className="between">
                Global shortcut
                <Switch
                  label="Global shortcut"
                  on={draft.shortcutEnabled}
                  change={() =>
                    change({ shortcutEnabled: !draft.shortcutEnabled })
                  }
                />
              </div>
              {draft.shortcutEnabled && (
                <label className="between">
                  Key combination
                  <input
                    type="text"
                    required
                    value={draft.shortcut}
                    onChange={(e) => change({ shortcut: e.target.value })}
                  />
                </label>
              )}
              <div className="between">
                Sanitize clipboard shortcut
                <Switch
                  label="Sanitize clipboard shortcut"
                  on={draft.sanitizeEnabled}
                  change={() =>
                    change({ sanitizeEnabled: !draft.sanitizeEnabled })
                  }
                />
              </div>
              {draft.sanitizeEnabled && (
                <label className="between">
                  Clipboard keys
                  <input
                    type="text"
                    required
                    value={draft.sanitizeShortcut}
                    onChange={(e) =>
                      change({ sanitizeShortcut: e.target.value })
                    }
                  />
                </label>
              )}
              <small>
                Replaces the copied image with blackouts at original size. Paste
                normally to review first.
              </small>
              <label className="between">
                Default redaction
                <select
                  value={draft.style}
                  onChange={(e) => change({ style: e.target.value as Style })}
                >
                  {styles.map((s) => (
                    <option key={s}>{s}</option>
                  ))}
                </select>
              </label>
              <h3>Screenshot folder</h3>
              <div className="between gap-2">
                <span className="truncate" title={draft.folder}>
                  {draft.folder || "Ask where to save each PNG"}
                </span>
                {draft.folder && (
                  <button type="button" onClick={() => change({ folder: "" })}>
                    Reset
                  </button>
                )}
                <button
                  type="button"
                  className="btn"
                  disabled={!native}
                  onClick={async () => {
                    const folder = await invoke<string | null>("choose_folder");
                    if (folder) change({ folder });
                  }}
                >
                  <FolderOpen /> Choose folder
                </button>
              </div>
            </div>
          </>
        )}
        {error && <p role="alert">{error}</p>}
        {!native && (
          <p>
            Desktop settings are temporary in browser preview. Native OCR and
            hotkeys require the desktop app.
          </p>
        )}
        <div className="flex justify-end gap-2 mt-6">
          <button className="btn" type="button" onClick={close}>
            Cancel
          </button>
          <button className="btn primary">Save settings</button>
        </div>
      </form>
    </div>
  );
}
