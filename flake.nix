{
  description = "Lumen: a Quickshell status bar";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    systems.url = "github:nix-systems/default";

    flake-parts.url = "github:hercules-ci/flake-parts";
    flake-parts.inputs.nixpkgs-lib.follows = "nixpkgs";

    git-hooks.url = "github:cachix/git-hooks.nix";
    git-hooks.inputs.nixpkgs.follows = "nixpkgs";

    treefmt-nix.url = "github:numtide/treefmt-nix";
    treefmt-nix.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = inputs:
    inputs.flake-parts.lib.mkFlake {inherit inputs;} {
      systems = import inputs.systems;

      imports = [
        inputs.git-hooks.flakeModule
        inputs.treefmt-nix.flakeModule

        ./nix/formatter.nix
      ];

      flake.homeManagerModules.default = import ./nix/modules;

      perSystem = {
        config,
        pkgs,
        ...
      }: {
        packages.default = pkgs.callPackage ./nix/package.nix {};

        pre-commit.settings.hooks.treefmt.enable = true;

        devShells.default = pkgs.mkShell {
          inherit (config.pre-commit) shellHook;

          packages =
            [
              pkgs.quickshell
              pkgs.yq-go
              config.packages.default.calendarEvents
            ]
            ++ config.pre-commit.settings.enabledPackages;
        };
      };
    };
}
