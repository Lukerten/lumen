{lib}:
with lib; let
  names = builtins.fromJSON (builtins.readFile ./config-types.json);

  base16Slot = types.enum (map (digit: "base0${digit}") (stringToCharacters "0123456789ABCDEF"));

  actionType = types.coercedTo types.path toString types.str;

  byName = {
    string = types.str;
    inherit (types) int bool;
    positiveInt = types.ints.positive;
    unsignedInt = types.ints.unsigned;
    base16 = base16Slot;
    path = actionType;
    action = actionType;
  };

  optionFromSpec = config: key: spec: let
    base =
      if spec.type == "enum"
      then types.enum spec.values
      else byName.${spec.type} or (throw "lumen config option ${key}: unknown type ${spec.type}");
    default =
      if spec ? defaultFrom
      then attrByPath (splitString "." spec.defaultFrom) (throw "lumen config option ${key}: invalid defaultFrom ${spec.defaultFrom}") config
      else spec.default;
  in
    mkOption {
      type =
        if default == null
        then types.nullOr base
        else base;
      inherit default;
      description = spec.description or null;
    };

  optionsFromSpec = config: prefix: spec:
    mapAttrs (name: value: let
      key =
        if prefix == ""
        then name
        else "${prefix}.${name}";
    in
      if value ? type
      then optionFromSpec config key value
      else
        mkOption {
          type = types.submodule {options = optionsFromSpec config key value;};
          default = {};
        })
    spec;
in
  assert assertMsg (sort lessThan (attrNames byName) == sort lessThan names) "nix/lib/types.nix and nix/lib/config-types.json disagree on the type names"; {
    inherit base16Slot actionType byName names optionFromSpec optionsFromSpec;
  }
