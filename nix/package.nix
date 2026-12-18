{
  pkgs,
  perSystem,
  ...
}: let
  inherit (pkgs) lib makeWrapper symlinkJoin;
  inherit (perSystem.self) calendard calendarctl lumen-calendar lumen;
  # The services the shell and its user units call. Each is a separate derivation, so
  # rebuilding one only rebuilds that tool and this thin wrapper.
  tools = [calendard calendarctl lumen-calendar];
in
  symlinkJoin {
    pname = "lumen-wrapped";
    version = "0.1.0";

    paths = [lumen] ++ tools;
    nativeBuildInputs = [makeWrapper];

    # Replace the linked launcher with one that also finds the calendar tools on PATH.
    postBuild = ''
      rm $out/bin/lumen
      makeWrapper ${lib.getExe lumen} $out/bin/lumen \
        --prefix PATH : ${lib.makeBinPath tools}
    '';

    meta = {
      description = "Lumen: a Quickshell status bar with its calendar services";
      mainProgram = "lumen";
      platforms = lib.platforms.linux;
    };
  }
