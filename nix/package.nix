{
  pkgs,
  perSystem,
  ...
}: let
  inherit (pkgs) lib makeWrapper symlinkJoin;
  inherit (perSystem.self) calendard calendarctl calendar notifyctl notifyd lumen;

  deamons = [calendard notifyd];
  cliTools = [calendarctl notifyctl];
  apps = [calendar];
  tools = deamons ++ cliTools ++ apps;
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
      description = "Lumen: a Quickshell status bar and user services";
      mainProgram = "lumen";
      platforms = lib.platforms.linux;
    };
  }
