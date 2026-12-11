{
  inputs ? {},
  lib ? inputs.nixpkgs.lib,
  ...
}: {
  types = import ./types.nix {inherit lib;};
  discoverModules = import ./discover-modules.nix {inherit lib;};
  discoverMenus = import ./discover-modules.nix {
    inherit lib;
    directory = ../../src/menus;
  };
  pruneConfig = import ./prune-config.nix {inherit lib;};
}
