{
  inputs,
  flake,
  pkgs,
  perSystem,
  ...
}:
inputs.git-hooks.lib.${pkgs.system}.run {
  src = flake.outPath;
  hooks.treefmt = {
    enable = true;
    package = perSystem.self.formatter;
  };
}
