#!/usr/bin/env bash
# Build a native GPUI package without the webview bundler's WebKit dependency.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' src-tauri/Cargo.toml)
arch=$(dpkg --print-architecture)
out=src-tauri/target/release/bundle/deb
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
mkdir -p "$out" "$root/DEBIAN" "$root/usr/share/applications"
install -Dm755 src-tauri/target/release/redan "$root/usr/bin/redan"
for size in 32 64 128; do
  install -Dm644 "src-tauri/icons/${size}x$size.png" "$root/usr/share/icons/hicolor/${size}x$size/apps/redan.png"
done
cat > "$root/usr/share/applications/app.redan.desktop.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=Redan
Comment=Capture screenshots and mask sensitive text locally
Exec=redan
Icon=redan
Categories=Graphics;Utility;
Terminal=false
ENTRY
cat > "$root/DEBIAN/control" <<CONTROL
Package: redan
Version: $version
Architecture: $arch
Section: graphics
Priority: optional
Maintainer: Redan contributors <199970820+rumvid@users.noreply.github.com>
Homepage: https://github.com/Gazyava-Technologies-LTD/redan
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.39), libgcc-s1, libgtk-3-0, libayatana-appindicator3-1, libgbm1, libxcb1, libxkbcommon-x11-0, libvulkan1, libfontconfig1, libwayland-client0, libxdo3, libgstreamer-plugins-base1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-pipewire, xdg-desktop-portal, wl-clipboard, tesseract-ocr, tesseract-ocr-eng
Description: Capture screenshots and mask sensitive text locally
 Review detected secrets and export flattened PNGs on Wayland and X11.
CONTROL
deb="$out/Redan_${version}_${arch}.deb"
dpkg-deb --root-owner-group --build "$root" "$deb"
dpkg-deb --info "$deb"
