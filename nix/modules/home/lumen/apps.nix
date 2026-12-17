{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  lumenConfig = config.programs.lumen.config;
  discovered = lumenLib.discoverApps.modules;

  appOption = slug: spec:
    mkOption {
      type = types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "apps.${slug}.${name}" optionSpec)
        spec.config;
      };
      default = {};
    };
in {
  options.programs.lumen.config.apps = mkOption {
    type = types.submodule {
      options = mapAttrs appOption discovered;
    };
    default = {};
  };
}
