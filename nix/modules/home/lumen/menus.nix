{lib, ...}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};
  typeFor = lumenLib.types.byName;
  discovered = lumenLib.discoverMenus.modules;

  optionFor = key: spec:
    mkOption {
      type = let
        base = typeFor.${spec.type} or (throw "lumen menu option ${key}: unknown type ${spec.type}");
      in
        if spec.default == null
        then types.nullOr base
        else base;
      inherit (spec) default;
      description = spec.description or "Per-menu override for ${key}.";
    };

  menuOption = _: keys:
    mkOption {
      type = types.submodule {options = mapAttrs optionFor keys;};
      default = {};
    };

  globalOption = default:
    mkOption {
      type = lumenLib.types.base16Slot;
      inherit default;
    };
in {
  options.programs.lumen.config.menus = mkOption {
    type = types.submodule {
      options =
        {
          color = globalOption "base05";
          color-accent = globalOption "base0D";
          color-alt = globalOption "base04";
          background = globalOption "base00";
          background-accent = globalOption "base01";
          background-alt = globalOption "base02";
        }
        // mapAttrs menuOption (mapAttrs (_: menu: menu.config) discovered);
    };
    default = {};
  };
}
