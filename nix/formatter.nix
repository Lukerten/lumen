{
  inputs,
  pkgs,
  ...
}:
(inputs.treefmt-nix.lib.evalModule pkgs (import ./treefmt.nix)).config.build.wrapper
