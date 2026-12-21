{
  config,
  lib,
  ...
}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  lumenConfig = config.programs.lumen.config;
  menuSpecs = lumenLib.configOptions.menus;
  discovered = lumenLib.discoverMenus.modules;

  paletteOptions = mapAttrs (name: spec:
    lumenLib.types.optionFromSpec lumenConfig "menus.${name}" spec)
  menuSpecs;

  menuOption = slug: spec:
    mkOption {
      type = types.submodule {
        options = mapAttrs (name: optionSpec:
          lumenLib.types.optionFromSpec lumenConfig "menus.${slug}.${name}" optionSpec)
        spec.config;
      };
      default = {};
    };

  menuOptions = mapAttrs menuOption discovered;
in {
  options.programs.lumen.config.menus = mkOption {
    type = types.submodule {
      imports = [(mkRenamedOptionModule ["calendar-overview"] ["calendar"])];
      options = paletteOptions // menuOptions;
    };
    default = {};
  };
}
