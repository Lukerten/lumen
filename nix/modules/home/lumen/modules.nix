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

  # The custom folder describes the option set shared by every custom-<name> module.
  customKeys = discovered.modules.custom.config;
  fixedModules = filterAttrs (slug: _: slug != "custom") discovered.modules;
in {
  options.programs.lumen.config.modules = mkOption {
    type = types.submodule {
      options = mapAttrs moduleOption fixedModules;
      # Any slug starting with custom- is a custom block; the freeform type takes those.
      freeformType = types.attrsOf (types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "modules.custom.${name}" optionSpec)
        customKeys;
      });
    };
    default = {};
  };
}
