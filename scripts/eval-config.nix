let
  root = builtins.getEnv "LUMEN_ROOT";
  flake = builtins.getFlake "path:${root}";
  pkgs = flake.inputs.nixpkgs.legacyPackages.${builtins.currentSystem};
  evaluated = pkgs.lib.evalModules {
    specialArgs = {inherit pkgs;};
    modules = [
      ({lib, ...}: {
        options = {
          assertions = lib.mkOption {
            type = lib.types.listOf lib.types.attrs;
            default = [];
          };
          home.packages = lib.mkOption {
            type = lib.types.listOf lib.types.package;
            default = [];
          };
          systemd.user.services = lib.mkOption {
            type = lib.types.attrsOf lib.types.attrs;
            default = {};
          };
          xdg.configFile = lib.mkOption {
            type = lib.types.attrsOf lib.types.attrs;
            default = {};
          };
        };
      })
      (import "${flake.outPath}/nix/modules")
      {programs.lumen.enable = true;}
    ];
  };
  failedAssertions = builtins.filter (entry: !entry.assertion) evaluated.config.assertions;
in {
  inherit pkgs;
  evaluated =
    if failedAssertions == []
    then evaluated
    else throw (pkgs.lib.concatMapStringsSep "\n" (entry: entry.message) failedAssertions);
}
