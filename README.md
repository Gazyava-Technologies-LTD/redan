<h1 align="center">
  <img src="redan.svg" width="40" height="40" align="middle" alt=""> Redan
</h1>

<p align="center">
  <strong>Hide API keys, passwords, and personal details in screenshots.</strong><br>
  Redan finds sensitive text on your device and lets you review each mask before sharing.
</p>

<p align="center">
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_x64-setup.exe"><img src="docs/images/installer.svg" width="173" alt="Download the Windows installer"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_x64-portable.exe"><img src="docs/images/portable.svg" width="144" alt="Download the portable EXE"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_amd64.deb"><img src="docs/images/linux.svg" width="144" alt="Download the Linux .deb for AMD64"></a>
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_aarch64.dmg"><img src="docs/images/macos.svg" width="144" alt="Download the macOS .dmg for Apple Silicon"></a>
</p>

<p align="center">
  <a href="https://github.com/Gazyava-Technologies-LTD/redan/releases/tag/v0.5.2">v0.5.2</a> · <a href="#downloads">System requirements</a> · <a href="#wayland">Wayland</a> · <a href="#nixos">NixOS</a> · <a href="#build-from-source">Build from source</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-dark.png">
  <img src="docs/images/editor-light.png" width="100%" alt="Redan showing a sample TypeScript file with masks covering an API key, an IP address, and an email address.">
</picture>

## New in 0.5

**Share a screenshot that still reads naturally.** The new **Replace** style swaps each detected value for a fictional one, and repeats the same stand-in wherever the value appears again.

| Before | After |
| :--- | :--- |
| [![A terminal with a GitHub token, email addresses, and IP addresses, all made up for this example.](docs/images/replace-before.png)](docs/images/replace-before.png) | [![The same terminal exported from Redan. The token, addresses, and IPs are now placeholders such as user@example.com and 192.0.2.1.](docs/images/replace-after.png)](docs/images/replace-after.png) |

This release also adds four other ways to catch what you meant to hide.

| QR codes | Find and redact |
| :--- | :--- |
| [![A guest Wi-Fi card in Redan with black masks over its QR code and an email address.](docs/images/qr-code.png)](docs/images/qr-code.png) | [![The find bar searching for the word orbit, with the unmasked match outlined in the image and a Mask all button.](docs/images/find.png)](docs/images/find.png) |
| Wi-Fi, login, and payment codes are masked automatically, like any other match. | Press **Ctrl+F**, type a word, and press **Enter** to mask every occurrence. |

| Redaction profiles | Export safety check |
| :--- | :--- |
| [![The profile menu open above the Personal button, listing Developer, Personal, Streaming, and a custom Support tickets profile.](docs/images/profiles.png)](docs/images/profiles.png) | [![A dialog titled Check redactions says that 1 detected item is not fully covered, EMAIL, and asks whether to export anyway.](docs/images/export-check.png)](docs/images/export-check.png) |
| Switch between **Developer**, **Personal**, **Streaming**, and [your own profiles](#redaction-profiles). | Redan asks before you copy or save if a detected item is revealed or its mask no longer covers it. |

## Your first screenshot

1. **Capture or paste.** Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> to capture a region, window, or screen. Already have an image? Paste it into Redan or drop in a PNG, JPEG, or WebP.
2. **Review the masks.** Click a category in **Redactions** to zoom to that match. Drag a mask to move it or pull a corner to resize it. Use **Redact** to cover anything the scan missed, or press <kbd>Ctrl</kbd> + <kbd>F</kbd> to mask every occurrence of a word.
3. **Copy or save.** Press <kbd>Enter</kbd> to copy the edited image and dismiss the editor, or <kbd>Ctrl</kbd> + <kbd>S</kbd> to save a flattened PNG. Redan asks first if a detected secret is revealed or no longer fully covered. Choose **Settings → Screenshot folder → Choose** to set a default destination.

| Review detected text | Crop before sharing |
| :--- | :--- |
| [![The Redactions panel lists three matches and offers Blackout, Pill, Mosaic, and Replace styles.](docs/images/redactions.png)](docs/images/redactions.png) | [![The Gruvbox editor with a crop selection around the database settings.](docs/images/crop.png)](docs/images/crop.png) |
| Choose **Blackout**, **Pill**, **Mosaic**, or **Replace**. Pill labels can show what kind of value was hidden. Replace writes a [placeholder](#placeholders) instead. | Drag over the area to keep. Press **Enter** to apply or **Esc** to cancel. |

> [!IMPORTANT]
> Check the whole image before sharing. OCR can miss small, low-contrast, or split text. Zoom in with **Ctrl+1** and check both ends of each mask.

## Placeholders

The **Replace** mask style swaps each detected value for a fictional one, so a terminal or config screenshot still reads naturally. The same value gets the same placeholder everywhere in the image.

| Detected | Placeholder |
| :--- | :--- |
| Email address | `user@example.com`, `user2@example.com` |
| IP address | `192.0.2.1`, `2001:db8::1` |
| API key | Same prefix and length, such as `ghp_…EXAMPLE` |
| Database URL | `postgres://user:password@db.example.com/app` |
| Login such as `email\|password` | `user@example.com\|password` |
| Card number | Published test numbers, such as `4242 4242 4242 4242` |
| Username in a path | `user` |

Masks you draw yourself or add with **Find** stay black in this style, and so do QR codes. Placeholder text shrinks when the original value was shorter.

## Paste-to-sanitize

Copy an image anywhere, then press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> while Redan is running. Wait until Redan reports the number of masked areas before pasting. Redan replaces the clipboard image with a copy at its original resolution, with opaque black rectangles over detected text and QR codes.

This shortcut uses your detection rules and strict mode. It skips the editor and frame settings. If OCR fails or nothing is found, **the original stays on the clipboard**. To review the masks first, use **Ctrl+V** inside Redan.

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
| Find a word, then mask every match | <kbd>Ctrl+F</kbd>, then <kbd>Enter</kbd> |

On macOS, use <kbd>Cmd</kbd> for Ctrl and <kbd>Option</kbd> for Alt. Change or disable either global shortcut in **Settings**. If your desktop reserves a shortcut, choose a different combination.

- **Capture** a region on one display, click a window, or press Enter for the focused display. Window capture can include obscured areas. Right-click or use the × button to cancel.
- **Select** an automatic mask to reveal or restore it. A red outline marks a revealed match. Select a manual mask and press Delete to remove it. Moving or shrinking a mask can expose text, so Redan checks that every detected area is still covered before you copy or save.
- **Find** outlines matches in the recognized text as you type, ignoring case and including parts of longer words. Press Enter or **Mask all** to cover them in one undo step. It can only find text that OCR read correctly, and a phrase that wraps onto a second line is not matched.
- **Zoom** with the scroll wheel and pan with the hand tool or middle mouse button. The preview scale has no effect on export resolution.
- **Theme** cycles through **Carbon**, **Graphite**, **Gruvbox**, **Catppuccin**, **Nord**, and **Light** with the sun and moon icon. The panel icon next to it hides the inspector.
- **Frame** adds an optional backdrop, padding, rounded corners, and shadow. Redan remembers these settings separately from the interface theme.
- **Close** discards the current image and leaves Redan in the tray. A new capture replaces the current session. Use **Quit** in the tray menu to exit.

</details>

## Privacy and detection

Redan runs OCR locally and keeps the original image in memory for undo. It has no upload service, analytics, or screenshot history. The only time it goes online is to look for [updates](#updates), and only after you ask it to. The clipboard shortcut runs only when you invoke it. Earlier copies can remain in your operating system’s clipboard history or sync services.

**What gets detected?** QR codes, provider keys, JWTs, authorization headers, database URLs, private keys, configuration values, logins such as `email|password|2FA key`, 2FA keys, email addresses, IP addresses, payment card numbers, and usernames in paths. Enable **Strict mode** to flag long, unpredictable strings. Add your own patterns in **Settings → Regex patterns**.

### Redaction profiles

Switch profiles from the shield button next to **Capture**. The clipboard shortcut uses the same profile. Every profile masks credentials, private terms, and regex patterns.

| Profile | Also masks |
| --- | --- |
| **Developer** | QR codes, email addresses, IP addresses, and usernames in paths. Skips card numbers, because long IDs in logs can look like them. |
| **Personal** (default) | Everything in Developer, plus payment card numbers. |
| **Streaming** | Everything in Personal, plus strict mode, UUIDs, and 40-character hex IDs. |

To make your own, open **Settings** and choose **New**, or change a detector on a preset to start a custom copy. You can keep up to eight. Custom profiles also remember strict mode. On a preset, turning strict mode on or off lasts until you switch profiles.

<details>
<summary><strong>How masking, detection rules, and local storage work</strong></summary>

- **Export.** Redan overwrites enabled mask rectangles before compositing the frame. Pill uses an opaque base. Mosaic generates blocks independently of the covered pixels. Replace fills the mask with the color around it before writing the placeholder, and never reads the covered pixels. Arrows, outlines, and disabled masks provide no protection. Saving re-encodes the flattened pixels as a PNG.
- **Recognition.** The OCR provider and Rust detector keep recognized text local. The editor receives categories, pixel rectangles, placeholders, and the recognized text of the current image, which it keeps in memory for **Find** and discards with the image. Placeholders carry over only a value’s length, separators, and public prefix. Character positions within a word are estimates. Increase redaction bleed if proportional fonts leave edges exposed.
- **Detection rules.** Plain-text matches ignore case. Regex rules use Rust syntax, one per line, for example `(?i)[a-z0-9.-]+\.corp\.local`. Changing rules or switching to a profile with different rules rescans the capture and resets automatic mask positions and visibility. Manual edits, masks added with **Find**, and crops stay in place. If the rescan fails, existing masks and undo history are kept.
- **QR codes.** Redan looks for the three corner squares and masks the whole code, including Wi-Fi, login, and payment codes. It does not read the contents, so codes that are damaged or have a logo in the middle are covered too. Very small or faint codes can be missed. Other barcodes are not detected. Turn this off with **Settings → QR codes**.
- **Strict mode.** Candidates need at least 20 characters and 3.5 bits of Shannon entropy per character. UUIDs and 40-character hex IDs are exempt by default. Card numbers must pass a Luhn check.
- **Storage.** Preferences, including blocklist entries and the destination folder, are stored in plaintext in `preferences.json` under the `app.redan.desktop` configuration directory. Avoid storing actual credentials there. Redan writes no temporary screenshots. OS swap, crash dumps, and third-party clipboard managers are outside its control.

</details>

## Downloads

| Platform | Download | Requirements |
| --- | --- | --- |
| Windows x64 | [Installer](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_x64-setup.exe) or [portable EXE](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_x64-portable.exe) | Windows OCR with a language pack. Both builds are unsigned. |
| Linux x86_64 | [Debian / Ubuntu .deb](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_amd64.deb) | Ubuntu 24.04+ or Debian 13+, X11 or [Wayland](#wayland), a Vulkan driver, and Tesseract. |
| macOS 12+ · Apple Silicon | [Disk image .dmg](https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v0.5.2/Redan_0.5.2_aarch64.dmg) | Drag Redan into Applications and allow Screen Recording for capture. Uses Apple Vision. This build is not notarized. |
| NixOS x86_64 | [Nix flake](#nixos) | Includes the Linux runtime dependencies and English OCR. |

### Updates

Open **Settings** and choose **Check for updates**, or use the tray menu. If there is a newer version, choose **Download**, then **Restart to update**. Turn on **Check daily** to have Redan look by itself once a day. It is off by default.

| Installed from | What **Restart to update** does |
| --- | --- |
| Windows installer | Runs the new installer and opens Redan again. |
| Portable EXE | Replaces the file in place, so its name keeps the old version number. |
| macOS app | Replaces Redan in the folder it is in. macOS may ask for Screen Recording permission again. |
| Debian or Ubuntu package | Asks for an administrator password and installs the new `.deb`. |
| Nix or source build | Shows the new version and links to it. Update it the way you installed it. |

- **What is sent.** A check asks GitHub's public API for the latest release. A download fetches the package and its build record from GitHub. As with any web request, GitHub sees your IP address. Redan sends no images, recognized text, settings, or identifiers.
- **What is verified.** Before installing, Redan checks the package's [signed build record](https://docs.github.com/en/actions/concepts/security/artifact-attestations). It must show that this repository's release workflow built that exact file for that version. Otherwise nothing is installed.

Version 0.5.2 and older cannot update themselves, so install the next version by hand once.

### Wayland

The Linux package supports native Wayland and X11. Redan uses the desktop’s sharing picker on Wayland.

1. Use **Capture → Region** and select a monitor in your desktop's sharing picker. Redan takes one frame and closes the stream. Drag over the area to keep, press Enter for the whole monitor, or press Esc to cancel.
2. For a complete display or window, choose **Screen** or **Window** directly. Window selection requires a portal backend that offers windows. On monitor-only desktops, use a region.
3. Review and export as usual. Redan uses `wl-clipboard` for PNG transfers. Some compositors only allow clipboard access while the app has focus. If the clipboard shortcut is unavailable, open Redan and paste with Ctrl+V.

Use a running PipeWire session with a session manager, `xdg-desktop-portal`, and the [ScreenCast portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html) backend for your desktop (GNOME, KDE, Hyprland, or wlroots). The picker may say **Share screen**. Redan requests a single source, does not save a permission token, and uses no temporary screenshot file. X11 sessions keep the existing capture toolbar.

On desktops with the [GlobalShortcuts portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html), the desktop approves the final key combinations. If the portal is unavailable or permission is declined, use the Capture menu or tray.

### Debian and Ubuntu

From the folder containing the downloaded package, run

```sh
sudo apt install ./Redan_0.5.2_amd64.deb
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

The [default package](nix/source.nix) builds the current sources with PipeWire, GStreamer, and English OCR. Your desktop session supplies the portals. To run the [older v0.3.0 package](nix/package.nix) with X11 capture, use `nix run github:Gazyava-Technologies-LTD/redan#stable`.

</details>

## Build from source

Use Rust 1.100 or newer. Windows builds need MSVC C++ Build Tools and the Windows SDK. macOS builds need Xcode and Swift. See [the desktop workflow](.github/workflows/desktop.yml) for Ubuntu packages.

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml
```

<details>
<summary><strong>Test and package Redan</strong></summary>

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml native_ocr -- --ignored
cargo test --locked --manifest-path src-tauri/Cargo.toml real_ocr_in_memory -- --ignored
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

The two OCR checks need a local OCR provider and English language support. The Wayland integration tests use a private headless compositor in CI. To render sample editor views as PNGs on Windows, run the following in an empty output directory, adjusting the path to the manifest.

```sh
cargo run --manifest-path ../src-tauri/Cargo.toml --features preview -- --preview
```

Windows and macOS packaging uses the Tauri CLI through Node 22 and npm. Substitute `dmg` on macOS. On Ubuntu, use `cargo build --release --locked --manifest-path src-tauri/Cargo.toml` followed by `bash scripts/deb.sh` instead.

```sh
npm ci
npm run build
npm run tauri bundle -- --bundles nsis
```

Find installers under `src-tauri/target/release/bundle`. The portable Windows executable is `src-tauri/target/release/redan.exe`. The tag workflow collects the packages, calculates SHA-256 checksums, and creates a draft release. Platform certificate signing and Apple notarization require separate credentials.

</details>

## License and credits

Icons are from [Lucide](https://lucide.dev/) under the [Lucide license](src-tauri/src/editor/LUCIDE-LICENSE). Placeholders use [JetBrains Mono](https://www.jetbrains.com/lp/mono/) under the [SIL Open Font License](src-tauri/src/editor/fonts/OFL.txt). The editor is built with Rust and GPUI. Its layout takes inspiration from [GazChess](https://github.com/Gazyava-Technologies-LTD/gazchess) and draws on the design guidance in [Unslop by Damir Sokolovsky](https://github.com/heydamir/unslop) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Redan is released under the [GNU AGPL-3.0 license](LICENSE).
