{
  description = "Lumen: a Quickshell status bar";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";

    blueprint.url = "github:numtide/blueprint";
    blueprint.inputs.nixpkgs.follows = "nixpkgs";
    blueprint.inputs.systems.follows = "systems";

    git-hooks.url = "github:cachix/git-hooks.nix";
    git-hooks.inputs.nixpkgs.follows = "nixpkgs";

    treefmt-nix.url = "github:numtide/treefmt-nix";
    treefmt-nix.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = inputs: let
    blueprint = inputs.blueprint {
      inherit inputs;
      prefix = "nix/";
    };
  in
    blueprint
    // {
      # Keep the existing consumer-facing output while Blueprint exposes homeModules.
      homeModules = blueprint.homeModules // {lumen = import ./nix/modules/home/lumen;};
      homeManagerModules.default = inputs.self.homeModules.lumen;
    };
}
