{
  inputs,
  flake,
  pkgs,
  perSystem,
  ...
}: let
  rust = pkgs.rustPackages_1_100;
  hooks = inputs.git-hooks.lib.${pkgs.stdenv.hostPlatform.system}.run {
    src = flake.outPath;
    hooks.treefmt = {
      enable = true;
      package = perSystem.self.formatter;
    };
  };
  calendarRuntimeLibraries = [
    pkgs.wayland
    pkgs.libxkbcommon
    pkgs.libxcb
    pkgs.libGL
    pkgs.vulkan-loader
    pkgs.fontconfig
  ];
in
  pkgs.mkShell {
    inherit (hooks) shellHook;
    packages =
      [
        pkgs.python3
        pkgs.quickshell
        pkgs.yq-go
        rust.cargo
        rust.rustc
        rust.rustfmt
        rust.clippy
        pkgs.pkg-config
        pkgs.dbus
        pkgs.changie
      ]
      ++ hooks.enabledPackages;
    buildInputs = [pkgs.dbus pkgs.fontconfig pkgs.freetype pkgs.libxkbcommon pkgs.libxcb];
    DBUS_SESSION_CONFIG = "${pkgs.dbus}/share/dbus-1/session.conf";
    LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath calendarRuntimeLibraries;
  }
