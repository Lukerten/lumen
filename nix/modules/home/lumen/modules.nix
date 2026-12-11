{lib, ...}:
with lib; let
  lumenLib = import ../../../lib {inherit lib;};

  discovered = lumenLib.discoverModules;

  typeFor = lumenLib.types.byName;

  optionFor = key: spec:
    mkOption {
      type = let
        base = typeFor.${spec.type} or (throw "lumen module option ${key}: unknown type ${spec.type}");
      in
        if spec.default == null
        then types.nullOr base
        else base;
      inherit (spec) default;
      description = spec.description or null;
    };

  moduleOption = _: keys:
    mkOption {
      type = types.submodule {options = mapAttrs optionFor keys;};
      default = {};
    };

  # The custom folder describes the option set shared by every custom-<name> module.
  customKeys = discovered.modules.custom.config;
  fixedModules = filterAttrs (slug: _: slug != "custom") discovered.modules;
in {
  options.programs.lumen.config.modules = mkOption {
    type = types.submodule {
      options = mapAttrs moduleOption (mapAttrs (_: module: module.config) fixedModules);
      # Any slug starting with custom- is a custom block; the freeform type takes those.
      freeformType = types.attrsOf (types.submodule {options = mapAttrs optionFor customKeys;});
    };
    default = {};
  };
}
