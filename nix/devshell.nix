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
        pkgs.changie
      ]
      ++ hooks.enabledPackages;
  }
