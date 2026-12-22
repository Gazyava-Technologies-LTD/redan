<h1 align="center">
  <img src="redan.svg" width="40" height="40" align="middle" alt=""> Redan
</h1>

<p align="center">
  <strong>Hide API keys, passwords, and personal details in screenshots.</strong><br>
  Redan finds sensitive text on your device and lets you review each mask before sharing.
</p>

<p align="center">
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_x64-setup.exe"><img src="docs/images/installer.svg" width="173" alt="Download the Windows installer"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan.exe"><img src="docs/images/portable.svg" width="144" alt="Download the portable EXE"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_amd64.deb"><img src="docs/images/linux.svg" width="144" alt="Download the Linux .deb for AMD64"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_aarch64.dmg"><img src="docs/images/macos.svg" width="144" alt="Download the macOS .dmg for Apple Silicon"></a>
</p>

<p align="center">
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/tag/v0.3.0">v0.3.0</a> · <a href="#downloads">System requirements</a> · <a href="#nixos">NixOS</a> · <a href="#build-from-source">Build from source</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-dark.png">
  <img src="docs/images/editor-light.png" width="100%" alt="Redan showing a sample TypeScript file with labeled masks covering an API key, an IP address, and an email address.">
</picture>

## Your first screenshot

1. **Capture or paste.** Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> to capture a region, window, or screen. Already have an image? Paste it into Redan or drop in a PNG, JPEG, or WebP.
2. **Review the masks.** Click the redaction count in the bottom left to jump to a match. Drag a mask to move it or pull a corner to resize it. Use **Redact** to cover anything the scan missed.
3. **Copy or save.** Press <kbd>Enter</kbd> to copy the edited image and dismiss the editor, or <kbd>Ctrl</kbd> + <kbd>S</kbd> to save a flattened PNG. Choose **Save → Choose folder** to set a default destination.

| Review detected text | Crop before sharing |
| :--- | :--- |
| [![The Redactions panel lists three matches and offers Blackout, Pill, and Mosaic styles.](docs/images/redactions.png)](docs/images/redactions.png) | [![The Gruvbox editor with a crop selection around the database settings.](docs/images/crop.png)](docs/images/crop.png) |
| Choose **Blackout**, **Pill**, or **Mosaic**. Pill labels can show what kind of value was hidden. | Drag over the area to keep. Press **Enter** to apply or **Esc** to cancel. |

> [!IMPORTANT]
> Check the whole image before sharing. OCR can miss small, low-contrast, or split text. Zoom in with **Ctrl+1** and check both ends of each mask.

## Paste-to-sanitize

Copy an image anywhere, then press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> while Redan is running. Wait for **Clipboard updated** before pasting. Redan replaces the clipboard image with a copy at its original resolution, with opaque black rectangles over detected text.

This shortcut uses your detection rules and strict mode. It skips the editor and frame settings. If OCR fails or finds no matches, **the original stays on the clipboard**. To review the masks first, use **Ctrl+V** inside Redan.

<details>
<summary><strong>Keyboard shortcuts and capture controls</strong></summary>

| Action | Windows and Linux |
| --- | --- |
| Start capture or cancel an active capture | <kbd>Ctrl+Shift+S</kbd> |
| Cancel capture or crop | <kbd>Esc</kbd> |
| Open an image | <kbd>Ctrl+O</kbd> |
| Paste an image for review | <kbd>Ctrl+V</kbd> |
| Sanitize the clipboard image in place | <kbd>Ctrl+Alt+Shift+V</kbd> |
| Actual pixels / fit to window | <kbd>Ctrl+1</kbd> / <kbd>Ctrl+0</kbd> |
| Undo / redo | <kbd>Ctrl+Z</kbd> / <kbd>Ctrl+Y</kbd> or <kbd>Ctrl+Shift+Z</kbd> |
| Copy and dismiss | <kbd>Ctrl+C</kbd> or <kbd>Enter</kbd> |
| Save PNG | <kbd>Ctrl+S</kbd> |

On macOS, use <kbd>Cmd</kbd> for Ctrl and <kbd>Option</kbd> for Alt. Change or disable either global shortcut in **Settings → General**. If the default capture shortcut is taken on first launch, Redan tries Ctrl+Alt+Shift+S, then Ctrl+Alt+Shift+R.

- **Capture** a region on one display, click a window, or press Enter for the focused display. Window capture can include obscured areas. Right-click or use the × button to cancel.
- **Select** an automatic mask to reveal or restore it. A dashed outline marks a revealed match. Select a manual mask and press Delete to remove it. Moving or shrinking a mask can expose text.
- **Zoom** with the scroll wheel and pan with the hand tool or middle mouse button. The preview scale has no effect on export resolution.
- **Frame** adds an optional backdrop, padding, rounded corners, and shadow. Redan remembers these settings separately from the Light, Gruvbox, Catppuccin Mocha, and Nord interface themes.
- **Close** discards the current image and leaves Redan in the tray. A new capture replaces the current session. Use **Quit** in the tray menu to exit.

</details>

## Privacy and detection

Redan runs OCR locally and keeps the original image in memory for undo. It has no upload service, analytics, or screenshot history. The clipboard shortcut runs only when you invoke it. Earlier copies can remain in your operating system’s clipboard history or sync services.

**What gets detected?** Provider keys, JWTs, authorization headers, database URLs, private keys, configuration values, email addresses, IP addresses, payment card numbers, and usernames in paths. Enable **Strict mode** to flag long, unpredictable strings. Add your own patterns in **Settings → Detection**.

<details>
<summary><strong>How masking, detection rules, and local storage work</strong></summary>

- **Export.** Redan overwrites enabled mask rectangles before compositing the frame. Pill uses an opaque base. Mosaic generates blocks independently of the covered pixels. Arrows, outlines, and disabled masks provide no protection. Saving re-encodes the flattened pixels as a PNG.
- **Recognition.** The OCR provider and Rust detector keep recognized text local. The editor receives categories and pixel rectangles. Character positions within a word are estimates. Increase redaction bleed if proportional fonts leave edges exposed.
- **Detection rules.** Plain-text matches ignore case. Regex rules use Rust syntax, one per line, for example `(?i)[a-z0-9.-]+\.corp\.local`. Changing rules rescans the capture and resets automatic mask positions and visibility. Manual edits and crops stay in place.
- **Strict mode.** Candidates need at least 20 characters and 3.5 bits of Shannon entropy per character. UUIDs and 40-character hex IDs are exempt by default. Card numbers must pass a Luhn check.
- **Storage.** Preferences, including blocklist entries and the destination folder, are stored in plaintext in `preferences.json` under the `app.redan.desktop` configuration directory. Avoid storing actual credentials there. Redan writes no temporary screenshots. OS swap, crash dumps, and third-party clipboard managers are outside its control.

</details>

## Downloads

| Platform | Download | Requirements |
| --- | --- | --- |
| Windows x64 | [Installer](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_x64-setup.exe) or [portable EXE](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan.exe) | WebView2 and a Windows OCR language pack. Both builds are unsigned. |
| Linux x86_64 | [Debian / Ubuntu .deb](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_amd64.deb) | Built on Ubuntu 24.04. Install Tesseract and English language data for OCR. |
| macOS 12+ · Apple Silicon | [Disk image .dmg](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.3.0/Redan_0.3.0_aarch64.dmg) | Drag Redan into Applications and allow Screen Recording for capture. Uses Apple Vision. This build is not notarized. |
| NixOS x86_64 | [Nix flake](#nixos) | Includes the Linux runtime dependencies and English OCR. |

**Linux capture requires an X11 session**, including on NixOS. On Wayland, paste or import an image. Redan disables Wayland screen capture because the portal can create temporary files. Global shortcuts and tray support depend on your desktop.

### Debian and Ubuntu

From the folder containing the downloaded package, run

```sh
sudo apt install ./Redan_0.3.0_amd64.deb tesseract-ocr tesseract-ocr-eng
```

### NixOS

With the Nix CLI and flakes enabled, try Redan without installing it.

```sh
nix run github:Gazyava-Technologies-LTD/redan
```

To install Redan for your user, run `nix profile add github:Gazyava-Technologies-LTD/redan`. Launch it with `redan` or from your desktop menu.

<details>
<summary><strong>Add Redan to a NixOS configuration</strong></summary>

Add the following input to your system flake.

```nix
inputs.redan.url = "github:Gazyava-Technologies-LTD/redan";
```

Include `redan` in your flake's `outputs` arguments. Add this module to the `modules` list in your `nixosSystem` configuration, then rebuild.

```nix
{
  environment.systemPackages = [ redan.packages.x86_64-linux.default ];
}
```

The [package definition](nix/package.nix) verifies the SHA-256 of the published AMD64 Debian package, patches its library paths for NixOS and includes Tesseract with English data. The flake lives on `main` and was added after the v0.3.0 tag.

</details>

## Build from source

Redan uses Tauri 2, Rust, React, TypeScript, and Tailwind.

Install a current stable Rust toolchain, Node 22.12+ and npm. Windows builds need MSVC C++ Build Tools and the Windows SDK. macOS needs Xcode and Swift. The Ubuntu dependencies are listed in [.github/workflows/desktop.yml](.github/workflows/desktop.yml).

```sh
npm ci
npm run tauri dev
```

For frontend work alone, `npm run dev` starts a loopback Vite preview with the sample and browser-based editing. Desktop scanning, the tray, persistence and global keys require the native build. Use synthetic inputs while developing.

<details>
<summary><strong>Run tests and package the desktop app</strong></summary>

```sh
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml -- --ignored
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npx playwright install chromium
npm test
```

The native OCR test uses the generated email fixture and needs local OCR. For a desktop integration check, set the build environment variable `REDAN_TEST_DISPLAY=1` before starting `npm run tauri dev`. Debug builds then substitute the same fixture for monitor capture and isolate preferences in `.temp/preferences.json`. Unset the variable and rebuild to use live monitors. Browser tests select Edge on Windows and Playwright Chromium elsewhere. Set `BROWSER_CHANNEL` to override the installed browser channel.

### Build and release

Run `npm run tauri build -- --bundles nsis` for Windows, or substitute `dmg` on macOS or `deb` on Linux. Packages appear under `src-tauri/target/release/bundle`. The Windows executable can also run directly from `src-tauri/target/release/redan.exe`. Building and fetching dependencies can require internet access.

The GitHub workflow runs editor checks and packages all three platforms. A pushed `v*` tag additionally generates SHA-256 checksums, signs build provenance through GitHub artifact attestations and creates a **draft** release. Review the draft before publishing. Platform certificate signing and Apple notarization require separate credentials and are not configured here.

</details>

## License and credits

The compact editor layout draws on the design guidance in [Unslop by Damir Sokolovsky](https://github.com/heydamir/unslop) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Redan is released under the [GNU AGPL-3.0 license](LICENSE).
