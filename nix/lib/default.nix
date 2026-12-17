{
  inputs ? {},
  lib ? inputs.nixpkgs.lib,
  ...
}: let
  readJson = path: builtins.fromJSON (builtins.readFile path);
in {
  types = import ./types.nix {inherit lib;};
  configOptions = readJson ../../src/lumen.json;
  barOptions = readJson ../../src/bar.json;
  discoverModules = import ./discover-modules.nix {inherit lib;};
  discoverMenus = import ./discover-modules.nix {
    inherit lib;
    directory = ../../src/menus;
    manifest = "menu.json";
  };
  discoverServices = import ./discover-modules.nix {
    inherit lib;
    directory = ../../src/services;
    manifest = "service.json";
  };
  discoverApps = import ./discover-modules.nix {
    inherit lib;
    directory = ../../src/app;
    manifest = "app.json";
  };
  pruneConfig = import ./prune-config.nix {inherit lib;};
}
