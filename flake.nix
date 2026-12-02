{
  description = "Lumen: a Quickshell status bar";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";
  };

  outputs = {
    self,
    nixpkgs,
    systems,
  }: let
    eachSystem = nixpkgs.lib.genAttrs (import systems);
    pkgsFor = system: nixpkgs.legacyPackages.${system};
  in {
    packages = eachSystem (system: {
      default = (pkgsFor system).callPackage ./package.nix {};
    });

    devShells = eachSystem (system: {
      default = (pkgsFor system).callPackage ./devshell.nix {};
    });

    homeManagerModules.default = import ./modules.nix;
  };
}
