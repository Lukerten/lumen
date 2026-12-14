{
  inputs,
  flake,
  pkgs,
  perSystem,
  ...
}:
inputs.git-hooks.lib.${pkgs.stdenv.hostPlatform.system}.run {
  src = flake.outPath;
  hooks.treefmt = {
    enable = true;
    package = perSystem.self.formatter;
  };
}
