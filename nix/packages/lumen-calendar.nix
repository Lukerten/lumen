{pkgs, ...}: let
  # winit and FemtoVG load these with dlopen at runtime, so they must be on the rpath.
  runtimeLibraries = [
    pkgs.wayland
    pkgs.libxkbcommon
    pkgs.libGL
    pkgs.fontconfig
  ];
in
  pkgs.rustPlatform.buildRustPackage {
    pname = "lumen-calendar";
    version = "0.1.0";
    src = ../../tools;
    cargoLock.lockFile = ../../tools/Cargo.lock;
    buildAndTestSubdir = "apps/lumen-calendar";
    nativeBuildInputs = [pkgs.pkg-config pkgs.copyDesktopItems];
    buildInputs = [pkgs.fontconfig pkgs.freetype] ++ runtimeLibraries;
    # The headless UI tests query elements, which needs Slint debug info; build.rs only
    # emits it for the debug profile, so tests build in debug while the binary stays release.
    checkType = "debug";
    preCheck = ''
      export FONTCONFIG_FILE=${pkgs.makeFontsConf {fontDirectories = [];}}
      export HOME=$TMPDIR XDG_CACHE_HOME=$TMPDIR
    '';
    desktopItems = [
      (pkgs.makeDesktopItem {
        name = "lumen-calendar";
        desktopName = "Lumen Calendar";
        comment = "View and edit your calendars";
        exec = "lumen-calendar";
        icon = "x-office-calendar";
        categories = ["Office" "Calendar"];
        # Matches the Wayland app-id, so launchers group the window with this entry.
        startupWMClass = "lumen-calendar";
        singleMainWindow = true;
        actions.new-event = {
          name = "New event";
          exec = "lumen-calendar --new";
        };
      })
    ];
    postFixup = ''
      patchelf --add-rpath ${pkgs.lib.makeLibraryPath runtimeLibraries} $out/bin/lumen-calendar
    '';
    meta = {
      description = "Calendar app for Lumen";
      mainProgram = "lumen-calendar";
      platforms = pkgs.lib.platforms.linux;
    };
  }
