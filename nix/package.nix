{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  wrapGAppsHook3,
  cairo,
  dbus,
  gdk-pixbuf,
  glib,
  gst_all_1,
  gtk3,
  libayatana-appindicator,
  libgbm,
  libsoup_3,
  libx11,
  libxcb,
  libxi,
  ocr,
  wayland,
  webkitgtk_4_1,
}:

stdenv.mkDerivation rec {
  pname = "redan";
  version = "0.3.0";

  src = fetchurl {
    url = "https://github.com/Gazyava-Technologies-LTD/redan/releases/download/v${version}/Redan_${version}_amd64.deb";
    hash = "sha256-9FXZwi1aemJ9lm/wt95SpxjPhJyfUtOZGhzkdIhli3w=";
  };

  nativeBuildInputs = [ dpkg autoPatchelfHook wrapGAppsHook3 ];
  buildInputs = [
    cairo
    dbus
    gdk-pixbuf
    glib
    gst_all_1.gstreamer
    gtk3
    libgbm
    libsoup_3
    libxcb
    stdenv.cc.cc.lib
    wayland
    webkitgtk_4_1
  ];

  dontUnpack = true;
  dontBuild = true;
  installPhase = ''
    runHook preInstall
    dpkg-deb -x "$src" package
    mkdir -p "$out"
    cp -r package/usr/. "$out/"
    substituteInPlace "$out/share/applications/Redan.desktop" \
      --replace-fail "Exec=redan" "Exec=$out/bin/redan"
    runHook postInstall
  '';

  # Tray and hotkey libraries are loaded dynamically, outside the ELF dependency list.
  preFixup = ''
    gappsWrapperArgs+=(
      --prefix PATH : "${lib.makeBinPath [ ocr ]}"
      --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath [ libayatana-appindicator libx11 libxi ]}"
      --prefix GST_PLUGIN_PATH_1_0 : "$out/lib/Redan/gstreamer-1.0"
    )
  '';

  meta = {
    description = "Capture screenshots and redact sensitive text locally";
    homepage = "https://github.com/Gazyava-Technologies-LTD/redan";
    license = lib.licenses.mit;
    mainProgram = "redan";
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
