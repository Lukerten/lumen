{lib}: let
  isEmptyAttrs = value: lib.isAttrs value && value == {};

  prune = value:
    if lib.isAttrs value
    then lib.filterAttrs (_: child: child != null && !isEmptyAttrs child) (lib.mapAttrs (_: prune) value)
    else if lib.isList value
    then map prune value
    else value;
in
  prune
