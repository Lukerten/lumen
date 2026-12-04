{lib}: {
  types = import ./types.nix {inherit lib;};
  discoverModules = import ./discover-modules.nix {inherit lib;};
  pruneConfig = import ./prune-config.nix {inherit lib;};
}
