{pkgs, ...}: let
  rust = pkgs.rustPackages_1_100;
  runtimeLibraries = [
    pkgs.wayland
    pkgs.libxkbcommon
    pkgs.libxcb
    pkgs.libGL
    pkgs.vulkan-loader
    pkgs.fontconfig
  ];
in
  rust.rustPlatform.buildRustPackage {
    pname = "calendar";
    version = "0.1.0";
    src = ../../tools;
    cargoLock.lockFile = ../../tools/Cargo.lock;
    buildAndTestSubdir = "apps/calendar";
    nativeBuildInputs = [pkgs.pkg-config pkgs.copyDesktopItems];
    buildInputs = [pkgs.fontconfig pkgs.freetype] ++ runtimeLibraries;
    checkType = "debug";
    preCheck = ''
      export FONTCONFIG_FILE=${pkgs.makeFontsConf {fontDirectories = [];}}
      export HOME=$TMPDIR XDG_CACHE_HOME=$TMPDIR
    '';
    desktopItems = [
      (pkgs.makeDesktopItem {
        name = "calendar";
        desktopName = "Calendar";
        comment = "View and edit your calendars";
        exec = "calendar";
        icon = "calendar";
        categories = ["Office" "Calendar"];
        startupWMClass = "calendar";
        singleMainWindow = true;
        actions.new-event = {
          name = "New event";
          exec = "calendar --new";
        };
      })
    ];
    postInstall = ''
      mkdir -p "$out/share/icons"
      cp -r "$src/apps/calendar/assets/icons/hicolor" "$out/share/icons/"
    '';
    postFixup = ''
      patchelf --add-rpath ${pkgs.lib.makeLibraryPath runtimeLibraries} $out/bin/calendar
    '';
    meta = {
      description = "Calendar app for Lumen";
      mainProgram = "calendar";
      platforms = pkgs.lib.platforms.linux;
    };
  }
