{
  lib,
  stdenvNoCC,
  makeWrapper,
  quickshell,
  runCommand,
  yq-go,
  base16-schemes,
  colorscheme ? "${base16-schemes}/share/themes/gruvbox-dark-hard.yaml",
}: let
  # Generates a QML singleton (theme/Colors.qml) from a base16 scheme.
  # Fails the build if the scheme is missing base00 or base0F.
  theme =
    runCommand "lumen-theme" {nativeBuildInputs = [yq-go];} ''
      yq -e '.palette.base00 != null and .palette.base0F != null' ${colorscheme} > /dev/null

      mkdir -p $out
      {
        echo 'pragma Singleton'
        echo 'import QtQuick'
        echo 'QtObject {'
        yq -r '.palette | to_entries[] | "    readonly property color \(.key): \"\(.value)\""' ${colorscheme}
        echo '}'
      } > $out/Colors.qml
      echo 'singleton Colors 1.0 Colors.qml' > $out/qmldir
    '';
in
  stdenvNoCC.mkDerivation {
    pname = "lumen";
    version = "0.1.0";

    src = lib.fileset.toSource {
      root = ./.;
      fileset = lib.fileset.unions [./shell.qml];
    };

    nativeBuildInputs = [makeWrapper];
    dontBuild = true;

    installPhase = ''
      runHook preInstall

      mkdir -p $out/share/lumen
      cp shell.qml $out/share/lumen/
      cp -r ${theme} $out/share/lumen/theme
      chmod -R u+w $out/share/lumen

      makeWrapper ${lib.getExe quickshell} $out/bin/lumen \
        --add-flags "-p $out/share/lumen"

      runHook postInstall
    '';

    meta = {
      description = "Lumen: a Quickshell status bar";
      mainProgram = "lumen";
      platforms = lib.platforms.linux;
    };
  }
