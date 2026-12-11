{
  inputs,
  flake,
  pkgs,
  perSystem,
  ...
}: let
  hooks = inputs.git-hooks.lib.${pkgs.system}.run {
    src = flake.outPath;
    hooks.treefmt = {
      enable = true;
      package = perSystem.self.formatter;
    };
  };
in
  pkgs.mkShell {
    inherit (hooks) shellHook;
    packages =
      [
        pkgs.quickshell
        pkgs.yq-go
        perSystem.self.default.calendarEvents
      ]
      ++ hooks.enabledPackages;
  }
