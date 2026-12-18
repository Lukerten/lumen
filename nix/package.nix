{
  pkgs,
  perSystem,
  ...
}: let
  inherit (pkgs) lib makeWrapper symlinkJoin;
  inherit (perSystem.self) calendard calendarctl calendar lumen;
  tools = [calendard calendarctl calendar];
in
  symlinkJoin {
    pname = "lumen-wrapped";
    version = "0.1.0";

    paths = [lumen] ++ tools;
    nativeBuildInputs = [makeWrapper];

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
