{
  lib,
  rustPlatform,
  wl-clipboard,
  fontconfig,
  vulkan-loader,
  libxkbcommon,
  openssl,
  xdotool,
  pkg-config,
  wrapGAppsHook3,
  gtk3,
  dbus,
  libayatana-appindicator,
  libgbm,
  libx11,
  libxcb,
  libxi,
  libxrandr,
  wayland,
  libglvnd,
  pipewire,
  gst_all_1,
  ocr,
  makeDesktopItem,
}:
let
  desktop = makeDesktopItem {
    name = "Redan";
    desktopName = "Redan";
    exec = "redan";
    icon = "redan";
    categories = [ "Graphics" "Utility" ];
  };
in
rustPlatform.buildRustPackage {
  pname = "redan";
  version = (lib.importJSON ../package.json).version;
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../tests/email.png ../tests/split.png ../tests/provenance.json
      ../src-tauri/src ../src-tauri/build.rs ../src-tauri/icons
      ../src-tauri/tauri.conf.json
      ../src-tauri/Cargo.toml ../src-tauri/Cargo.lock
    ];
  };
  cargoLock.lockFile = ../src-tauri/Cargo.lock;
  cargoRoot = "src-tauri";
  buildAndTestSubdir = "src-tauri";
  nativeBuildInputs = [
    pkg-config wrapGAppsHook3
    rustPlatform.bindgenHook
  ];
  buildInputs = [
    gtk3 libxkbcommon openssl fontconfig vulkan-loader xdotool dbus libgbm libxcb libxrandr libglvnd wayland
    pipewire gst_all_1.gstreamer gst_all_1.gst-plugins-base
  ];

  # nixpkgs asks for a system AWS-LC. Build the version that Cargo.lock pins instead.
  preBuild = ''
    export AWS_LC_SYS_USE_SYSTEM=0
  '';

  postInstall = ''
    mkdir -p "$out/share/applications"
    cp ${desktop}/share/applications/Redan.desktop "$out/share/applications/"
    for size in 32 128; do
      icon="''${size}x$size"
      install -Dm644 "src-tauri/icons/$icon.png" "$out/share/icons/hicolor/$icon/apps/redan.png"
    done
  '';
  preFixup = ''
    gappsWrapperArgs+=(
      --prefix PATH : "${lib.makeBinPath [ ocr wl-clipboard ]}"
      --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath [ libayatana-appindicator libx11 libxi libxkbcommon vulkan-loader wayland libxcb ]}"
      --prefix GST_PLUGIN_PATH_1_0 : "${pipewire}/lib/gstreamer-1.0:${gst_all_1.gst-plugins-base}/lib/gstreamer-1.0"
    )
  '';
  meta = {
    description = "Screenshot and redact text locally on Wayland and X11";
    homepage = "https://github.com/Gazyava-Technologies-LTD/redan";
    license = lib.licenses.agpl3Only;
    mainProgram = "redan";
    platforms = [ "x86_64-linux" ];
  };
}
