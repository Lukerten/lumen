{lib}: let
  isEmptyAttrs = value: lib.isAttrs value && value == {};

  # Unset options are omitted from the generated YAML instead of being written
  # as null or {}. The QML readers treat an absent key the same as null.
  # Lists are kept as-is: an empty layout list is still a required key.
  prune = value:
    if lib.isAttrs value
    then lib.filterAttrs (_: child: child != null && !isEmptyAttrs child) (lib.mapAttrs (_: prune) value)
    else if lib.isList value
    then map prune value
    else value;
in
  prune
