{lib}:
with lib; let
  names = builtins.fromJSON (builtins.readFile ./config-types.json);

  base16Slot = types.enum (map (digit: "base0${digit}") (stringToCharacters "0123456789ABCDEF"));

  actionType = types.coercedTo types.path toString types.str;

  byName = {
    string = types.str;
    inherit (types) int;
    inherit (types) bool;
    base16 = base16Slot;
    path = actionType;
    action = actionType;
  };
in
  assert assertMsg (sort lessThan (attrNames byName) == sort lessThan names) "nix/lib/types.nix and nix/lib/config-types.json disagree on the type names"; {
    inherit base16Slot actionType byName names;
  }
