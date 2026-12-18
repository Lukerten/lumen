{
  flake ? builtins.getFlake "path:${builtins.getEnv "LUMEN_ROOT"}",
  pkgs ? flake.inputs.nixpkgs.legacyPackages.${builtins.currentSystem},
  settings ? {},
}: let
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
          wayland.windowManager.hyprland = {
            enable = lib.mkEnableOption "Hyprland";
            configType = lib.mkOption {
              type = lib.types.enum ["hyprlang" "lua"];
              default = "hyprlang";
            };
            settings = lib.mkOption {
              type = lib.types.attrs;
              default = {};
            };
          };
        };
      })
      flake.homeManagerModules.default
      {programs.lumen = {enable = true;} // settings;}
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
