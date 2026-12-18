{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  lumenConfig = config.programs.lumen.config;

  discovered = lumenLib.discoverModules;

  moduleOption = slug: spec:
    mkOption {
      type = types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "modules.${slug}.${name}" optionSpec)
        spec.config;
      };
      default = {};
    };

  customKeys = discovered.modules.custom.config;
  fixedModules = filterAttrs (slug: _: slug != "custom") discovered.modules;
in {
  options.programs.lumen.config.modules = mkOption {
    type = types.submodule {
      options = mapAttrs moduleOption fixedModules;
      freeformType = types.attrsOf (types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "modules.custom.${name}" optionSpec)
        customKeys;
      });
    };
    default = {};
  };
}
