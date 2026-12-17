{
  inputs,
  flake,
  pkgs,
  perSystem,
  ...
}: let
  hooks = inputs.git-hooks.lib.${pkgs.stdenv.hostPlatform.system}.run {
    src = flake.outPath;
    hooks.treefmt = {
      enable = true;
      package = perSystem.self.formatter;
    };
  };
  # lumen-calendar (Slint): winit and FemtoVG dlopen these at runtime.
  calendarRuntimeLibraries = [
    pkgs.wayland
    pkgs.libxkbcommon
    pkgs.libGL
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
        pkgs.cargo
        pkgs.rustc
        pkgs.rustfmt
        pkgs.clippy
        pkgs.pkg-config
        pkgs.changie
      ]
      ++ hooks.enabledPackages;
    buildInputs = [pkgs.fontconfig pkgs.freetype];
    LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath calendarRuntimeLibraries;
  }
