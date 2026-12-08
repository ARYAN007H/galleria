# Galleria Expressive — nixpkgs-style package definition.
#
# The published Linux build is a self-contained Tauri AppImage, so this
# repackages that binary rather than rebuilding the Rust/WebKit stack (the
# LightCraft develop engine is consumed as a sibling path dependency and is not
# vendored into the repository).
{
  appimageTools,
  fetchurl,
  lib,
}:

let
  pname = "galleria";
  version = "0.27.9";

  src = fetchurl {
    url = "https://github.com/ARYAN007H/galleria/releases/download/v${version}/Galleria.Expressive_${version}_amd64.AppImage";
    hash = "sha256-LiIYCuiJNYU9ZVTZ5I1bTzCLKTFp541EyMk3RZkxyQM=";
  };

  appimageContents = appimageTools.extract {
    inherit pname version src;
  };
in
appimageTools.wrapType2 {
  inherit pname version src;

  extraPkgs =
    pkgs: with pkgs; [
      alsa-lib
      libGL
      libxkbcommon
      webkitgtk_4_1
    ];

  extraInstallCommands = ''
    # Older nixpkgs names the launcher after pname-version; current ones use
    # pname. Normalise to the plain command name in both cases.
    if [ -e $out/bin/galleria-${version} ]; then
      mv $out/bin/galleria-${version} $out/bin/galleria
    fi

    install -m 444 -D ${appimageContents}/usr/share/applications/"Galleria Expressive.desktop" \
      $out/share/applications/galleria.desktop
    substituteInPlace $out/share/applications/galleria.desktop \
      --replace-fail "Exec=galleria_expressive" "Exec=galleria"

    cp -r ${appimageContents}/usr/share/icons $out/share
    install -m 444 -D ${appimageContents}/"Galleria Expressive.png" \
      $out/share/pixmaps/galleria_expressive.png
  '';

  meta = {
    description = "Offline-first photo library and RAW developer with a Material 3 Liquid Glass interface";
    homepage = "https://github.com/ARYAN007H/galleria";
    license = lib.licenses.asl20;
    mainProgram = "galleria";
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
