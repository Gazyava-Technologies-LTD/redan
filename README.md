# Redan 0.3

Redan is a local screenshot editor built with Tauri 2, Rust, React, TypeScript and Tailwind. It opens on a synthetic TypeScript example with three interactive masks. You can try every style before capturing your own screen.

## Using Redan

1. Choose **Capture** or use the tray icon. The default shortcut is Ctrl+Shift+S on Windows and Linux or Cmd+Shift+S on macOS. On first run, if the shortcut is taken, Redan tries adding Alt and then changing S to R. Settings → General shows the active choice. Turn off **Global shortcut** and save settings to disable it.
2. Use the capture toolbar to choose Region, Window or Full screen. Drag on a display, click a window or press Enter for the focused display. Escape, right-click, the × button or pressing the global shortcut again cancels and restores your previous session. For a particular monitor, select Capture screen and click that display. A dragged region stays on one display. Window capture requests the whole window from the OS and can include obscured areas.
3. Inspect the redaction count in the bottom left. Open the badge and click a detection to jump to a match, and click a mask with the pointer tool to reveal or restore it. A dashed outline marks a revealed match. Strict mode adds high-entropy tokens. Use the bar tool for anything the scan missed.
4. Screenshots and imports default to their original pixel dimensions. The preview uses a 1:1 pixel scale when it fits and downsamples larger images for display. Ctrl+1 shows actual pixels and Ctrl+0 fits the view. Scroll to zoom or use the hand tool or middle mouse to pan. Click **Frame** at the bottom left to add a backdrop, padding, rounded corners or shadow.
5. Press Enter or Ctrl+C to copy and dismiss. Ctrl+S writes a flattened PNG. Use the arrow beside **Save** → **Choose folder** to set a permanent destination for future saves. **Ask each time** restores the save dialog. Copying and capturing never auto-save. The close button discards the capture and leaves Redan in the tray. Choose Quit in the tray menu to exit.

### Edit a capture

- With **Select**, drag an automatic or manual mask to move it. Drag a corner to resize. Click a manual mask and press Delete to remove it. Moving or shrinking a mask can expose the text it covered.
- Choose **Crop**, drag out the area to keep, then move or resize it. Press Enter to apply or Escape to cancel. The selection affects both copy and save. Use Ctrl+Z to undo edits and Ctrl+Y or Ctrl+Shift+Z to redo.
- Ctrl+O, paste and drop support PNG, JPEG and WebP. On macOS use Cmd in place of Ctrl. A new capture replaces the current editor session. Detection rule changes rescan a real capture, reset automatic mask positions and visibility, and keep manual annotations and crops.
- Redan remembers strict mode, mask style, labels, annotation color and frame settings. The first demo uses a frame so you can try the controls. Choose Light, Gruvbox, Catppuccin Mocha or Nord in Settings → General. Export backgrounds are independent of the interface theme.

### Paste-to-sanitize

Copy an image and press **Ctrl+Alt+Shift+V** (Cmd+Option+Shift+V on macOS) while Redan is running. You can also choose **Capture → Sanitize clipboard** or **Sanitize Clipboard Image** in the tray. Change or disable the shortcut in Settings → General.

Wait for **Clipboard updated** before pasting. Redan scans once, uses your detection rules and strict mode, and replaces the clipboard image with opaque black masks at the original resolution. This skips the editor, frame and custom styles. Redan does not watch the clipboard, paste into another app or save a file. Earlier copies may remain in clipboard history or sync services.

If there is no image, OCR fails or no matches are found, the clipboard is unchanged and may contain sensitive text. Redan also checks whether the image changed during scanning before writing. To review the result first, paste into the Redan editor with Ctrl+V and check every mask before copying.

## Privacy and detection limits

**Review the complete image before sharing.** OCR can miss small, rotated, split or low-contrast text. A scan with zero detections does not certify an image as safe. Word slices estimate character positions and may need more bleed for proportional fonts. Zoom in, check the edges and draw an oversized manual mask if necessary.

- The packaged app has no upload, analytics, remote font or update client. xcap supplies in-memory frames. Each display gets an overlay whose pointer coordinates scale to that display's actual pixel buffer. Native OCR runs on a worker while the editor receives pixels. OCR text stays in Rust and the local provider. The UI receives categories and pixel rectangles.
- The original stays in memory during editing for undo and false positive recovery. The app does not write capture history or temporary screenshot files. OS swap, crash dumps, clipboard history or synchronization, third-party clipboard managers and the behavior of installed system components are outside Redan's control.
- The full-resolution canvas overwrites every enabled rectangle before rounding, compositing and export. The pill paints an opaque base under its label. Mosaic uses generated blocks independent of the hidden colors. Arrows, outlines and disabled masks provide no protection. Native export decodes the flattened PNG into RGBA for the clipboard and re-encodes plain pixels on save.
- Preferences live in the app configuration directory for `app.redan.desktop` in `preferences.json`. Blocklist entries and the destination folder are local **plaintext**. Avoid storing actual credentials there. Plain strings are case insensitive. Regex rules use Rust regex syntax, one per line, for example `(?i)[a-z0-9.-]+\.corp\.local`. Invalid and empty-matching rules are rejected.
- The detector recognizes provider prefixes, JWTs, authorization headers, database URIs, PEM private keys, config values, emails, IP addresses, Luhn-validated card numbers and path usernames. Strict mode flags tokens of at least 20 characters with Shannon entropy of at least 3.5 bits per character. UUIDs and 40-character hex IDs are exempt by default. Seven-character hashes already fall below the length threshold.

## Platform requirements

| Platform | Capture and OCR |
| --- | --- |
| Windows x64 | WebView2 must already be installed. The installer skips downloading it. Windows Media OCR needs a supported profile language and its OCR pack. |
| macOS | Allow Screen Recording access. Apple Vision runs through a small Swift bridge compiled by Xcode. The deployment target is macOS 12. Use a current WebKit runtime. |
| Linux | X11 session for capture. Install Tesseract and English data (`tesseract-ocr tesseract-ocr-eng` on Debian). Images go to its standard input as PGM. Wayland capture is disabled because the xcap portal path can use temporary files. Import or paste instead. Global shortcuts and tray support depend on the desktop. |

## Development

Install a current stable Rust toolchain, Node 22.12+ and npm. Windows builds need MSVC C++ Build Tools and the Windows SDK. macOS needs Xcode and Swift. The Ubuntu dependencies are listed in [.github/workflows/desktop.yml](.github/workflows/desktop.yml).

```sh
npm ci
npm run tauri dev
```

For frontend work alone, `npm run dev` starts a loopback Vite preview with the sample and browser-based editing. Desktop scanning, the tray, persistence and global keys require the native build. Use synthetic inputs while developing.

```sh
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npx playwright install chromium
npm test
```

The native OCR test uses the generated email fixture and needs local OCR. For a desktop integration check, set the build environment variable `REDAN_TEST_DISPLAY=1` before starting `npm run tauri dev`. Debug builds then substitute the same fixture for monitor capture and isolate preferences in `.temp/preferences.json`. Unset the variable and rebuild to use live monitors. Browser tests select Edge on Windows and Playwright Chromium elsewhere. Set `BROWSER_CHANNEL` to override the installed browser channel.

## Build and release

Run `npm run tauri build -- --bundles nsis` for Windows, or substitute `dmg` on macOS or `deb` on Linux. Packages appear under `src-tauri/target/release/bundle`. The Windows executable can also run directly from `src-tauri/target/release/redan.exe`. Building and fetching dependencies can require internet access.

The GitHub workflow runs editor checks and packages all three platforms. A pushed `v*` tag additionally generates SHA-256 checksums, signs build provenance through GitHub artifact attestations and creates a **draft** release. Review the draft before publishing. Platform certificate signing and Apple notarization require separate credentials and are not configured here.

The compact editor layout draws on the design guidance in [Unslop by Damir Sokolovsky](https://github.com/heydamir/unslop) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Redan is released under the [MIT license](LICENSE).
